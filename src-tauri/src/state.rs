//! Shared application state and the bounded job manager.

use crate::db::{self, JobRow};
use crate::error::{AppError, AppResult};
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub cancels: Mutex<HashMap<String, watch::Sender<bool>>>,
    /// One analysis worker and one render worker at a time (bounded concurrency).
    pub analysis_lock: Arc<tokio::sync::Mutex<()>>,
    pub render_lock: Arc<tokio::sync::Mutex<()>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> AppResult<Self> {
        let cache_dir = data_dir.join("cache");
        for d in ["thumbs", "waveforms", "proxies", "overlays", "renders"] {
            std::fs::create_dir_all(cache_dir.join(d))?;
        }
        let conn = db::open(&data_dir.join("lcwd-studio.sqlite3"))?;
        db::reconcile_jobs(&conn)?;
        db::reset_running_analysis(&conn)?;
        Ok(Self {
            db: Mutex::new(conn),
            data_dir,
            cache_dir,
            cancels: Mutex::new(HashMap::new()),
            analysis_lock: Arc::new(tokio::sync::Mutex::new(())),
            render_lock: Arc::new(tokio::sync::Mutex::new(())),
        })
    }

    pub fn conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.db.lock().map_err(|_| AppError::Db("Database lock poisoned".into()))
    }
}

/// Handle used by a running job to report progress and observe cancellation.
#[derive(Clone)]
pub struct JobCtx {
    pub app: AppHandle,
    pub row: Arc<Mutex<JobRow>>,
    pub cancel: watch::Receiver<bool>,
}

impl JobCtx {
    pub fn id(&self) -> String {
        self.row.lock().map(|r| r.id.clone()).unwrap_or_default()
    }

    pub fn cancelled(&self) -> bool {
        *self.cancel.borrow()
    }

    pub fn update(&self, state: &AppState, f: impl FnOnce(&mut JobRow)) {
        let snapshot = {
            let Ok(mut r) = self.row.lock() else { return };
            f(&mut r);
            r.updated_at = db::now();
            r.clone()
        };
        if let Ok(c) = state.conn() {
            let _ = db::upsert_job(&c, &snapshot);
        }
        let _ = self.app.emit("job_progress", &snapshot);
    }

    pub fn progress(&self, state: &AppState, stage: &str, p: Option<f64>) {
        self.update(state, |r| {
            r.status = if stage == "validating" {
                "validating".into()
            } else {
                "running".into()
            };
            r.stage = Some(stage.into());
            r.progress = p;
        });
    }
}

pub fn start_job(app: &AppHandle, state: &AppState, project_id: Option<&str>, kind: &str) -> AppResult<JobCtx> {
    let (tx, rx) = watch::channel(false);
    let row = JobRow {
        id: uuid::Uuid::new_v4().to_string(),
        project_id: project_id.map(String::from),
        kind: kind.into(),
        status: "queued".into(),
        stage: Some("Queued".into()),
        progress: None,
        error: None,
        output_path: None,
        created_at: db::now(),
        updated_at: db::now(),
    };
    db::upsert_job(&*state.conn()?, &row)?;
    state
        .cancels
        .lock()
        .map_err(|_| AppError::Db("lock".into()))?
        .insert(row.id.clone(), tx);
    let _ = app.emit("job_progress", &row);
    Ok(JobCtx {
        app: app.clone(),
        row: Arc::new(Mutex::new(row)),
        cancel: rx,
    })
}

pub fn finish_job(state: &AppState, ctx: &JobCtx, result: &AppResult<Option<String>>) {
    ctx.update(state, |r| match result {
        Ok(out) => {
            r.status = "succeeded".into();
            r.stage = Some("Done".into());
            r.progress = Some(1.0);
            r.output_path = out.clone();
        }
        Err(AppError::Cancelled) => {
            r.status = "cancelled".into();
            r.stage = Some("Cancelled".into());
        }
        Err(e) => {
            r.status = "failed".into();
            r.stage = Some("Failed".into());
            r.error = Some(e.to_string());
        }
    });
    if let Ok(mut m) = state.cancels.lock() {
        m.remove(&ctx.id());
    }
}

pub fn cancel_job(state: &AppState, id: &str) -> AppResult<bool> {
    let m = state.cancels.lock().map_err(|_| AppError::Db("lock".into()))?;
    Ok(m.get(id).map(|tx| tx.send(true).is_ok()).unwrap_or(false))
}
