//! One-click Auto Edit: runs every analysis step for a lecture in order and
//! leaves the results as review items. Nothing is applied to the timeline
//! here; the creator approves in Review (Safe Review, AGENTS.md rule 3).
//!
//! Steps: edge/pause analysis → local transcription (+ filler/repeat/retake
//! detection) → AI publishing pack (titles, description, tags, topic
//! chapters) → optional AI fumble review. A step that cannot run is skipped
//! with its reason; a failed step does not stop the later ones.

use crate::db;
use crate::error::{AppError, AppResult};
use crate::state::{self, AppState, JobCtx};
use crate::{ai_service, service, speech};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Deserialize, Clone, Copy, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoOptions {
    /// Also ask the AI to look for fumbled takes (review-only cuts).
    pub ai_fumbles: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StepResult {
    /// analysis | transcription | content | fumbles
    pub step: String,
    /// done | skipped | failed | cancelled
    pub status: String,
    pub message: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AutoReady {
    pub project_id: String,
    pub steps: Vec<StepResult>,
}

fn step(step: &str, status: &str, message: impl Into<String>) -> StepResult {
    StepResult {
        step: step.into(),
        status: status.into(),
        message: message.into(),
    }
}

pub fn start(app: &AppHandle, state: &AppState, project_id: &str, opts: AutoOptions) -> AppResult<String> {
    let assets = db::list_assets(&*state.conn()?, project_id)?;
    if assets.is_empty() {
        return Err(AppError::Invalid("Import the lecture parts first".into()));
    }
    let ctx = state::start_job(app, state, Some(project_id), "auto_edit")?;
    let id = ctx.id();
    let (app2, pid) = (app.clone(), project_id.to_string());
    tauri::async_runtime::spawn(async move {
        let st = app2.state::<AppState>();
        let steps = run(&app2, &st, &pid, opts, &ctx).await;
        let result: AppResult<Option<String>> = if steps.iter().any(|s| s.status == "cancelled") {
            Err(AppError::Cancelled)
        } else {
            Ok(None)
        };
        let _ = app2.emit(
            "auto_edit_ready",
            AutoReady {
                project_id: pid.clone(),
                steps,
            },
        );
        state::finish_job(&st, &ctx, &result);
    });
    Ok(id)
}

async fn run(app: &AppHandle, st: &AppState, pid: &str, opts: AutoOptions, ctx: &JobCtx) -> Vec<StepResult> {
    let mut out = Vec::new();
    {
        let _g = st.analysis_lock.lock().await;
        out.push(analysis(app, st, pid, ctx).await);
        if out.last().is_some_and(|s| s.status == "cancelled") {
            return out;
        }
        out.push(transcription(app, st, pid, ctx).await);
        if out.last().is_some_and(|s| s.status == "cancelled") {
            return out;
        }
    }
    let ai_ok = match ai_service::status(st) {
        Ok(s) if s.ready => Ok(()),
        Ok(s) => Err(s.message),
        Err(e) => Err(e.to_string()),
    };
    let has_text = db::list_transcripts(
        &*match st.conn() {
            Ok(c) => c,
            Err(e) => {
                out.push(step("content", "failed", e.to_string()));
                return out;
            }
        },
        pid,
    )
    .map(|t| !t.is_empty())
    .unwrap_or(false);
    let mut ai_tasks = vec!["content"];
    if opts.ai_fumbles {
        ai_tasks.push("fumbles");
    }
    for task in ai_tasks {
        let r = match (&ai_ok, has_text) {
            (Err(why), _) => step(task, "skipped", format!("AI: {why}")),
            (_, false) => step(task, "skipped", "No transcript, so AI has nothing to read"),
            _ => {
                let _g = ai_service::ai_lock().lock().await;
                let res = if task == "content" {
                    ai_service::run_content(st, pid, ctx).await
                } else {
                    ai_service::run_fumbles(st, pid, ctx).await
                };
                let msg = match &res {
                    Ok(m) => m.clone(),
                    Err(e) => e.to_string(),
                };
                let _ = app.emit("ai_ready", json!({ "projectId": pid, "task": task, "message": msg }));
                match res {
                    Ok(m) => step(task, "done", m),
                    Err(AppError::Cancelled) => step(task, "cancelled", "Cancelled"),
                    Err(e) => step(task, "failed", e.to_string()),
                }
            }
        };
        let stop = r.status == "cancelled";
        out.push(r);
        if stop {
            break;
        }
    }
    out
}

/// Runs a blocking per-part step on the blocking pool.
async fn blocking<F>(app: &AppHandle, f: F) -> AppResult<()>
where
    F: FnOnce(&AppState) -> AppResult<()> + Send + 'static,
{
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<AppState>()))
        .await
        .unwrap_or_else(|e| Err(AppError::ToolFailed(e.to_string())))
}

async fn analysis(app: &AppHandle, st: &AppState, pid: &str, ctx: &JobCtx) -> StepResult {
    let assets = match db::list_assets(
        &*match st.conn() {
            Ok(c) => c,
            Err(e) => return step("analysis", "failed", e.to_string()),
        },
        pid,
    ) {
        Ok(a) => a,
        Err(e) => return step("analysis", "failed", e.to_string()),
    };
    let todo: Vec<_> = assets.iter().filter(|a| a.analysis_status != "done" && !a.missing).collect();
    if todo.is_empty() {
        return step("analysis", "done", "All parts were already analyzed");
    }
    let mut failed = Vec::new();
    for (i, a) in todo.iter().enumerate() {
        if ctx.cancelled() {
            return step("analysis", "cancelled", "Cancelled");
        }
        ctx.progress(
            st,
            &format!("Step 1/3 · Analyzing {}", a.display_name),
            Some(i as f64 / todo.len() as f64),
        );
        let (p, aid, c2) = (pid.to_string(), a.id.clone(), ctx.clone());
        let r = blocking(app, move |s| service::analyze_asset(s, &p, &aid, &c2)).await;
        let status = match &r {
            Ok(()) => "done",
            Err(AppError::Cancelled) => "pending",
            Err(_) => "failed",
        };
        if let Ok(c) = st.conn()
            && status != "done"
        {
            let _ = db::set_analysis_status(&c, &a.id, status);
        }
        let _ = app.emit("analysis_ready", json!({ "projectId": pid, "assetId": a.id }));
        match r {
            Ok(()) => {}
            Err(AppError::Cancelled) => return step("analysis", "cancelled", "Cancelled"),
            Err(e) => failed.push(format!("{}: {e}", a.display_name)),
        }
    }
    if failed.is_empty() {
        step("analysis", "done", format!("Analyzed {} part(s)", todo.len()))
    } else {
        step("analysis", "failed", failed.join("; "))
    }
}

async fn transcription(app: &AppHandle, st: &AppState, pid: &str, ctx: &JobCtx) -> StepResult {
    match speech::engine_status(st) {
        Ok(e) if e.ok => {}
        Ok(e) => return step("transcription", "skipped", e.message),
        Err(e) => return step("transcription", "skipped", e.to_string()),
    }
    let assets = match st.conn().and_then(|c| db::list_assets(&c, pid)) {
        Ok(a) => a,
        Err(e) => return step("transcription", "failed", e.to_string()),
    };
    let assets: Vec<_> = assets.into_iter().filter(|a| !a.missing).collect();
    let n = assets.len();
    let mut failed = Vec::new();
    for (i, a) in assets.iter().enumerate() {
        if ctx.cancelled() {
            return step("transcription", "cancelled", "Cancelled");
        }
        ctx.progress(
            st,
            &format!("Step 2/3 · Transcribing {}", a.display_name),
            Some(i as f64 / n.max(1) as f64),
        );
        let (p, aid, c2) = (pid.to_string(), a.id.clone(), ctx.clone());
        // Cached transcripts are reused (same media, model and settings).
        let r = blocking(app, move |s| speech::transcribe_asset(s, &p, &aid, false, &c2, i, n)).await;
        match r {
            Ok(()) => {
                let _ = app.emit("transcript_ready", json!({ "projectId": pid, "assetId": a.id }));
            }
            Err(AppError::Cancelled) => return step("transcription", "cancelled", "Cancelled"),
            Err(e) => failed.push(format!("{}: {e}", a.display_name)),
        }
    }
    if failed.is_empty() {
        step(
            "transcription",
            "done",
            format!("Transcribed {n} part(s); speech edits are in Review"),
        )
    } else {
        step("transcription", "failed", failed.join("; "))
    }
}
