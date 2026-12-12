//! SQLite persistence (DATABASE_DESIGN.md). Build 1 stores each edit revision as
//! an immutable timeline snapshot plus the operation that produced it.

use crate::analysis::edge::EdgeAnalysis;
use crate::error::{AppError, AppResult};
use crate::media::probe::MediaInfo;
use crate::media::thumbs::Filmstrip;
use crate::settings::Settings;
use crate::timeline::{Op, Timeline};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;

const MIGRATIONS: &[&str] = &[
    // v1
    r#"
    CREATE TABLE projects (
      id TEXT PRIMARY KEY, name TEXT NOT NULL,
      head_seq INTEGER, order_confirmed INTEGER NOT NULL DEFAULT 0,
      created_at TEXT NOT NULL, updated_at TEXT NOT NULL
    );
    CREATE TABLE media_assets (
      id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      path TEXT NOT NULL, display_name TEXT NOT NULL, size_bytes INTEGER NOT NULL CHECK(size_bytes>=0),
      mtime TEXT NOT NULL, duration_us INTEGER NOT NULL CHECK(duration_us>0),
      info_json TEXT NOT NULL, part_order INTEGER NOT NULL, order_source TEXT NOT NULL,
      analysis_json TEXT, analysis_status TEXT NOT NULL DEFAULT 'pending',
      filmstrip_json TEXT, waveform_path TEXT, preview_path TEXT,
      created_at TEXT NOT NULL, UNIQUE(project_id,id)
    );
    CREATE INDEX assets_project ON media_assets(project_id, part_order);
    CREATE TABLE revisions (
      project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      seq INTEGER NOT NULL CHECK(seq>=0), parent_seq INTEGER,
      snapshot_json TEXT NOT NULL, op_json TEXT, label TEXT NOT NULL, actor TEXT NOT NULL,
      created_at TEXT NOT NULL, PRIMARY KEY(project_id, seq)
    );
    CREATE TABLE suggestions (
      id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      asset_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE CASCADE,
      kind TEXT NOT NULL CHECK(kind IN ('trim_start','trim_end')),
      start_us INTEGER NOT NULL CHECK(start_us>=0), end_us INTEGER NOT NULL CHECK(end_us>start_us),
      reason TEXT NOT NULL, evidence_json TEXT NOT NULL, needs_review INTEGER NOT NULL,
      status TEXT NOT NULL CHECK(status IN ('pending','approved','rejected','stale')),
      analysis_version TEXT NOT NULL, created_at TEXT NOT NULL, resolved_at TEXT
    );
    CREATE INDEX suggestions_project ON suggestions(project_id, status, start_us);
    CREATE TABLE jobs (
      id TEXT PRIMARY KEY, project_id TEXT, kind TEXT NOT NULL, status TEXT NOT NULL,
      stage TEXT, progress REAL, error TEXT, output_path TEXT,
      created_at TEXT NOT NULL, updated_at TEXT NOT NULL
    );
    CREATE INDEX jobs_status ON jobs(status, created_at);
    CREATE TABLE export_presets (
      id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, config_json TEXT NOT NULL,
      builtin INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL
    );
    CREATE TABLE export_artifacts (
      id TEXT PRIMARY KEY, job_id TEXT NOT NULL, project_id TEXT NOT NULL,
      seq INTEGER NOT NULL, path TEXT NOT NULL, duration_us INTEGER NOT NULL,
      validation_json TEXT NOT NULL, report_path TEXT, created_at TEXT NOT NULL
    );
    CREATE TABLE app_settings (key TEXT PRIMARY KEY, value_json TEXT NOT NULL, updated_at TEXT NOT NULL);
    "#,
];

pub fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

pub fn open(path: &Path) -> AppResult<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000;")?;
    migrate(&conn)?;
    Ok(conn)
}

pub fn open_memory() -> AppResult<Connection> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")?;
    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> AppResult<()> {
    let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(v as usize) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.execute_batch(&format!("PRAGMA user_version={}", i + 1))?;
        tx.commit()?;
    }
    seed_presets(conn)?;
    Ok(())
}

fn seed_presets(conn: &Connection) -> AppResult<()> {
    let presets = [
        (
            "builtin-youtube-1080",
            "YouTube 1080p",
            r#"{"resolution":"1080p","fps":"source","codec":"h264","quality":"high","encoder":"hardware","audioBitrateKbps":192}"#,
        ),
        (
            "builtin-original-hq",
            "Original size · High quality",
            r#"{"resolution":"original","fps":"source","codec":"h264","quality":"high","encoder":"software","audioBitrateKbps":256}"#,
        ),
        (
            "builtin-small-720",
            "Small file 720p",
            r#"{"resolution":"720p","fps":"source","codec":"h264","quality":"small","encoder":"hardware","audioBitrateKbps":128}"#,
        ),
    ];
    for (id, name, cfg) in presets {
        conn.execute(
            "INSERT OR IGNORE INTO export_presets(id,name,config_json,builtin,created_at) VALUES(?1,?2,?3,1,?4)",
            params![id, name, cfg, now()],
        )?;
    }
    Ok(())
}

// ---------- views ----------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
    pub part_count: i64,
    pub source_duration_us: i64,
    pub order_confirmed: bool,
    pub thumb_path: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AssetRow {
    pub id: String,
    pub project_id: String,
    pub path: String,
    pub display_name: String,
    pub size_bytes: i64,
    pub duration_us: i64,
    pub info: MediaInfo,
    pub part_order: i64,
    pub order_source: String,
    pub analysis: Option<EdgeAnalysis>,
    pub analysis_status: String,
    pub filmstrip: Option<Filmstrip>,
    pub waveform_path: Option<String>,
    pub preview_path: Option<String>,
    pub missing: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: String,
    pub asset_id: String,
    pub kind: String,
    pub start_us: i64,
    pub end_us: i64,
    pub reason: String,
    pub evidence: serde_json::Value,
    pub needs_review: bool,
    pub status: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExportPreset {
    pub id: String,
    pub name: String,
    pub config: serde_json::Value,
    pub builtin: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct JobRow {
    pub id: String,
    pub project_id: Option<String>,
    pub kind: String,
    pub status: String,
    pub stage: Option<String>,
    pub progress: Option<f64>,
    pub error: Option<String>,
    pub output_path: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

// ---------- projects ----------

pub fn create_project(c: &Connection, id: &str, name: &str, initial: &Timeline) -> AppResult<()> {
    let tx = c.unchecked_transaction()?;
    let t = now();
    tx.execute(
        "INSERT INTO projects(id,name,head_seq,created_at,updated_at) VALUES(?1,?2,0,?3,?3)",
        params![id, name, t],
    )?;
    tx.execute(
        "INSERT INTO revisions(project_id,seq,parent_seq,snapshot_json,op_json,label,actor,created_at) VALUES(?1,0,NULL,?2,NULL,'New project','system',?3)",
        params![id, serde_json::to_string(initial)?, t],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn list_projects(c: &Connection) -> AppResult<Vec<ProjectSummary>> {
    let mut st = c.prepare(
        "SELECT p.id,p.name,p.created_at,p.updated_at,p.order_confirmed,
           (SELECT COUNT(*) FROM media_assets a WHERE a.project_id=p.id),
           (SELECT COALESCE(SUM(duration_us),0) FROM media_assets a WHERE a.project_id=p.id),
           (SELECT filmstrip_json FROM media_assets a WHERE a.project_id=p.id ORDER BY part_order LIMIT 1)
         FROM projects p ORDER BY p.updated_at DESC",
    )?;
    let rows = st.query_map([], |r| {
        let fs: Option<String> = r.get(7)?;
        Ok(ProjectSummary {
            id: r.get(0)?,
            name: r.get(1)?,
            created_at: r.get(2)?,
            updated_at: r.get(3)?,
            order_confirmed: r.get::<_, i64>(4)? != 0,
            part_count: r.get(5)?,
            source_duration_us: r.get(6)?,
            thumb_path: fs.and_then(|j| serde_json::from_str::<Filmstrip>(&j).ok()).map(|f| f.path),
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn project_summary(c: &Connection, id: &str) -> AppResult<ProjectSummary> {
    list_projects(c)?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| AppError::NotFound("Project not found".into()))
}

pub fn rename_project(c: &Connection, id: &str, name: &str) -> AppResult<()> {
    let n = c.execute("UPDATE projects SET name=?2, updated_at=?3 WHERE id=?1", params![id, name, now()])?;
    if n == 0 {
        return Err(AppError::NotFound("Project not found".into()));
    }
    Ok(())
}

/// Deletes project metadata only. Source recordings are never touched.
pub fn delete_project(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("DELETE FROM projects WHERE id=?1", params![id])?;
    Ok(())
}

pub fn set_order_confirmed(c: &Connection, id: &str, v: bool) -> AppResult<()> {
    c.execute("UPDATE projects SET order_confirmed=?2 WHERE id=?1", params![id, v as i64])?;
    Ok(())
}

pub fn touch(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("UPDATE projects SET updated_at=?2 WHERE id=?1", params![id, now()])?;
    Ok(())
}

// ---------- revisions ----------

pub struct Head {
    pub seq: i64,
    pub timeline: Timeline,
    pub label: String,
}

pub fn head(c: &Connection, project_id: &str) -> AppResult<Head> {
    let seq: i64 = c
        .query_row("SELECT head_seq FROM projects WHERE id=?1", params![project_id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::NotFound("Project not found".into()))?;
    let (json, label): (String, String) = c.query_row(
        "SELECT snapshot_json,label FROM revisions WHERE project_id=?1 AND seq=?2",
        params![project_id, seq],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(Head {
        seq,
        timeline: serde_json::from_str(&json)?,
        label,
    })
}

/// Commits a new revision as a child of the expected head (branches are kept).
pub fn commit(c: &Connection, project_id: &str, expected_seq: i64, t: &Timeline, op: &Op, actor: &str) -> AppResult<i64> {
    let tx = c.unchecked_transaction()?;
    let cur: i64 = tx.query_row("SELECT head_seq FROM projects WHERE id=?1", params![project_id], |r| r.get(0))?;
    if cur != expected_seq {
        return Err(AppError::StaleRevision);
    }
    let next: i64 = tx.query_row(
        "SELECT COALESCE(MAX(seq),-1)+1 FROM revisions WHERE project_id=?1",
        params![project_id],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO revisions(project_id,seq,parent_seq,snapshot_json,op_json,label,actor,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![
            project_id,
            next,
            cur,
            serde_json::to_string(t)?,
            serde_json::to_string(op)?,
            op.label(),
            actor,
            now()
        ],
    )?;
    tx.execute(
        "UPDATE projects SET head_seq=?2, updated_at=?3 WHERE id=?1",
        params![project_id, next, now()],
    )?;
    tx.commit()?;
    Ok(next)
}

pub fn undo_target(c: &Connection, project_id: &str) -> AppResult<Option<i64>> {
    let h = head(c, project_id)?;
    let parent: Option<i64> = c.query_row(
        "SELECT parent_seq FROM revisions WHERE project_id=?1 AND seq=?2",
        params![project_id, h.seq],
        |r| r.get(0),
    )?;
    Ok(parent)
}

pub fn redo_target(c: &Connection, project_id: &str) -> AppResult<Option<i64>> {
    let h = head(c, project_id)?;
    Ok(c.query_row(
        "SELECT MAX(seq) FROM revisions WHERE project_id=?1 AND parent_seq=?2",
        params![project_id, h.seq],
        |r| r.get::<_, Option<i64>>(0),
    )?)
}

pub fn move_head(c: &Connection, project_id: &str, seq: i64) -> AppResult<()> {
    c.execute(
        "UPDATE projects SET head_seq=?2, updated_at=?3 WHERE id=?1",
        params![project_id, seq, now()],
    )?;
    Ok(())
}

// ---------- assets ----------

fn asset_from_row(r: &rusqlite::Row) -> rusqlite::Result<AssetRow> {
    let info: String = r.get(6)?;
    let analysis: Option<String> = r.get(9)?;
    let fs: Option<String> = r.get(11)?;
    let path: String = r.get(2)?;
    let missing = !Path::new(&path).is_file();
    Ok(AssetRow {
        id: r.get(0)?,
        project_id: r.get(1)?,
        path,
        display_name: r.get(3)?,
        size_bytes: r.get(4)?,
        duration_us: r.get(5)?,
        info: serde_json::from_str(&info)
            .map_err(|e| rusqlite::Error::FromSqlConversionFailure(6, rusqlite::types::Type::Text, Box::new(e)))?,
        part_order: r.get(7)?,
        order_source: r.get(8)?,
        analysis: analysis.and_then(|j| serde_json::from_str(&j).ok()),
        analysis_status: r.get(10)?,
        filmstrip: fs.and_then(|j| serde_json::from_str(&j).ok()),
        waveform_path: r.get(12)?,
        preview_path: r.get(13)?,
        missing,
    })
}

const ASSET_COLS: &str = "id,project_id,path,display_name,size_bytes,duration_us,info_json,part_order,order_source,analysis_json,analysis_status,filmstrip_json,waveform_path,preview_path";

pub fn insert_asset(c: &Connection, a: &AssetRow, mtime: &str) -> AppResult<()> {
    c.execute(
        "INSERT INTO media_assets(id,project_id,path,display_name,size_bytes,mtime,duration_us,info_json,part_order,order_source,analysis_status,preview_path,created_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,'pending',?11,?12)",
        params![a.id, a.project_id, a.path, a.display_name, a.size_bytes, mtime, a.duration_us, serde_json::to_string(&a.info)?, a.part_order, a.order_source, a.preview_path, now()],
    )?;
    Ok(())
}

pub fn list_assets(c: &Connection, project_id: &str) -> AppResult<Vec<AssetRow>> {
    let mut st = c.prepare(&format!(
        "SELECT {ASSET_COLS} FROM media_assets WHERE project_id=?1 ORDER BY part_order"
    ))?;
    let rows = st.query_map(params![project_id], asset_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get_asset(c: &Connection, id: &str) -> AppResult<AssetRow> {
    c.query_row(
        &format!("SELECT {ASSET_COLS} FROM media_assets WHERE id=?1"),
        params![id],
        asset_from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Media not found".into()))
}

pub fn set_asset_order(c: &Connection, id: &str, order: i64, source: &str) -> AppResult<()> {
    c.execute(
        "UPDATE media_assets SET part_order=?2, order_source=?3 WHERE id=?1",
        params![id, order, source],
    )?;
    Ok(())
}

pub fn set_analysis_status(c: &Connection, id: &str, status: &str) -> AppResult<()> {
    c.execute("UPDATE media_assets SET analysis_status=?2 WHERE id=?1", params![id, status])?;
    Ok(())
}

pub fn save_analysis(c: &Connection, id: &str, a: &EdgeAnalysis, fs: Option<&Filmstrip>, waveform_path: Option<&str>) -> AppResult<()> {
    c.execute(
        "UPDATE media_assets SET analysis_json=?2, analysis_status='done', filmstrip_json=COALESCE(?3,filmstrip_json), waveform_path=COALESCE(?4,waveform_path) WHERE id=?1",
        params![id, serde_json::to_string(a)?, fs.map(serde_json::to_string).transpose()?, waveform_path],
    )?;
    Ok(())
}

pub fn set_filmstrip(c: &Connection, id: &str, fs: &Filmstrip) -> AppResult<()> {
    c.execute(
        "UPDATE media_assets SET filmstrip_json=?2 WHERE id=?1",
        params![id, serde_json::to_string(fs)?],
    )?;
    Ok(())
}

// ---------- suggestions ----------

pub fn replace_suggestions(c: &Connection, project_id: &str, asset_id: &str, items: &[Suggestion], version: &str) -> AppResult<()> {
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "UPDATE suggestions SET status='stale', resolved_at=?3 WHERE project_id=?1 AND asset_id=?2 AND status='pending'",
        params![project_id, asset_id, now()],
    )?;
    for s in items {
        tx.execute(
            "INSERT INTO suggestions(id,project_id,asset_id,kind,start_us,end_us,reason,evidence_json,needs_review,status,analysis_version,created_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,'pending',?10,?11)",
            params![s.id, project_id, asset_id, s.kind, s.start_us, s.end_us, s.reason, serde_json::to_string(&s.evidence)?, s.needs_review as i64, version, now()],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn list_suggestions(c: &Connection, project_id: &str) -> AppResult<Vec<Suggestion>> {
    let mut st = c.prepare(
        "SELECT s.id,s.asset_id,s.kind,s.start_us,s.end_us,s.reason,s.evidence_json,s.needs_review,s.status,s.created_at
         FROM suggestions s JOIN media_assets a ON a.id=s.asset_id
         WHERE s.project_id=?1 AND s.status!='stale' ORDER BY a.part_order, s.kind DESC",
    )?;
    let rows = st.query_map(params![project_id], |r| {
        let ev: String = r.get(6)?;
        Ok(Suggestion {
            id: r.get(0)?,
            asset_id: r.get(1)?,
            kind: r.get(2)?,
            start_us: r.get(3)?,
            end_us: r.get(4)?,
            reason: r.get(5)?,
            evidence: serde_json::from_str(&ev).unwrap_or_default(),
            needs_review: r.get::<_, i64>(7)? != 0,
            status: r.get(8)?,
            created_at: r.get(9)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get_suggestion(c: &Connection, id: &str) -> AppResult<Suggestion> {
    list_suggestions_by_id(c, id)?.ok_or_else(|| AppError::NotFound("Suggestion not found".into()))
}

fn list_suggestions_by_id(c: &Connection, id: &str) -> AppResult<Option<Suggestion>> {
    Ok(c.query_row(
        "SELECT id,asset_id,kind,start_us,end_us,reason,evidence_json,needs_review,status,created_at FROM suggestions WHERE id=?1",
        params![id],
        |r| {
            let ev: String = r.get(6)?;
            Ok(Suggestion {
                id: r.get(0)?,
                asset_id: r.get(1)?,
                kind: r.get(2)?,
                start_us: r.get(3)?,
                end_us: r.get(4)?,
                reason: r.get(5)?,
                evidence: serde_json::from_str(&ev).unwrap_or_default(),
                needs_review: r.get::<_, i64>(7)? != 0,
                status: r.get(8)?,
                created_at: r.get(9)?,
            })
        },
    )
    .optional()?)
}

pub fn set_suggestion_status(c: &Connection, id: &str, status: &str) -> AppResult<()> {
    c.execute(
        "UPDATE suggestions SET status=?2, resolved_at=?3 WHERE id=?1",
        params![id, status, now()],
    )?;
    Ok(())
}

// ---------- settings & presets ----------

pub fn get_settings(c: &Connection) -> AppResult<Settings> {
    let v: Option<String> = c
        .query_row("SELECT value_json FROM app_settings WHERE key='app'", [], |r| r.get(0))
        .optional()?;
    Ok(v.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default())
}

pub fn put_settings(c: &Connection, s: &Settings) -> AppResult<()> {
    s.validate()?;
    c.execute(
        "INSERT INTO app_settings(key,value_json,updated_at) VALUES('app',?1,?2) ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json, updated_at=excluded.updated_at",
        params![serde_json::to_string(s)?, now()],
    )?;
    Ok(())
}

pub fn list_presets(c: &Connection) -> AppResult<Vec<ExportPreset>> {
    let mut st = c.prepare("SELECT id,name,config_json,builtin FROM export_presets ORDER BY builtin DESC, name")?;
    let rows = st.query_map([], |r| {
        let cfg: String = r.get(2)?;
        Ok(ExportPreset {
            id: r.get(0)?,
            name: r.get(1)?,
            config: serde_json::from_str(&cfg).unwrap_or_default(),
            builtin: r.get::<_, i64>(3)? != 0,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn save_preset(c: &Connection, id: &str, name: &str, cfg: &serde_json::Value) -> AppResult<()> {
    c.execute(
        "INSERT INTO export_presets(id,name,config_json,builtin,created_at) VALUES(?1,?2,?3,0,?4)
         ON CONFLICT(name) DO UPDATE SET config_json=excluded.config_json",
        params![id, name, serde_json::to_string(cfg)?, now()],
    )?;
    Ok(())
}

pub fn delete_preset(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("DELETE FROM export_presets WHERE id=?1 AND builtin=0", params![id])?;
    Ok(())
}

// ---------- jobs ----------

pub fn upsert_job(c: &Connection, j: &JobRow) -> AppResult<()> {
    c.execute(
        "INSERT INTO jobs(id,project_id,kind,status,stage,progress,error,output_path,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
         ON CONFLICT(id) DO UPDATE SET status=excluded.status, stage=excluded.stage, progress=excluded.progress, error=excluded.error, output_path=excluded.output_path, updated_at=excluded.updated_at",
        params![j.id, j.project_id, j.kind, j.status, j.stage, j.progress, j.error, j.output_path, j.created_at, j.updated_at],
    )?;
    Ok(())
}

pub fn list_jobs(c: &Connection, limit: i64) -> AppResult<Vec<JobRow>> {
    let mut st = c.prepare("SELECT id,project_id,kind,status,stage,progress,error,output_path,created_at,updated_at FROM jobs ORDER BY created_at DESC LIMIT ?1")?;
    let rows = st.query_map(params![limit], |r| {
        Ok(JobRow {
            id: r.get(0)?,
            project_id: r.get(1)?,
            kind: r.get(2)?,
            status: r.get(3)?,
            stage: r.get(4)?,
            progress: r.get(5)?,
            error: r.get(6)?,
            output_path: r.get(7)?,
            created_at: r.get(8)?,
            updated_at: r.get(9)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Jobs left running by a crash/quit are marked interrupted (never "succeeded").
pub fn reconcile_jobs(c: &Connection) -> AppResult<usize> {
    Ok(c.execute(
        "UPDATE jobs SET status='interrupted', error='The app closed while this job was running.', updated_at=?1 WHERE status IN ('queued','running','validating')",
        params![now()],
    )?)
}

pub fn reset_running_analysis(c: &Connection) -> AppResult<()> {
    c.execute(
        "UPDATE media_assets SET analysis_status='pending' WHERE analysis_status='running'",
        [],
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn insert_artifact(
    c: &Connection,
    job_id: &str,
    project_id: &str,
    seq: i64,
    path: &str,
    duration_us: i64,
    validation: &serde_json::Value,
    report: Option<&str>,
) -> AppResult<()> {
    c.execute(
        "INSERT INTO export_artifacts(id,job_id,project_id,seq,path,duration_us,validation_json,report_path,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![uuid::Uuid::new_v4().to_string(), job_id, project_id, seq, path, duration_us, serde_json::to_string(validation)?, report, now()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::*;

    #[test]
    fn revisions_undo_redo_and_stale_detection() {
        let c = open_memory().unwrap();
        create_project(&c, "p", "Lecture", &Timeline::default()).unwrap();
        let t1 = Timeline {
            fade_in_us: 1,
            ..Default::default()
        };
        let op = Op::SetFades {
            fade_in_us: 1,
            fade_out_us: 0,
        };
        let s1 = commit(&c, "p", 0, &t1, &op, "user").unwrap();
        assert_eq!(s1, 1);
        assert!(matches!(commit(&c, "p", 0, &t1, &op, "user"), Err(AppError::StaleRevision)));
        assert_eq!(undo_target(&c, "p").unwrap(), Some(0));
        move_head(&c, "p", 0).unwrap();
        assert_eq!(redo_target(&c, "p").unwrap(), Some(1));
        // New edit from 0 branches; redo now prefers the newest child.
        let s2 = commit(&c, "p", 0, &t1, &op, "user").unwrap();
        assert_eq!(s2, 2);
        move_head(&c, "p", 0).unwrap();
        assert_eq!(redo_target(&c, "p").unwrap(), Some(2));
    }

    #[test]
    fn settings_round_trip_and_presets_seeded() {
        let c = open_memory().unwrap();
        let mut s = get_settings(&c).unwrap();
        s.editing.join_ms = 300;
        put_settings(&c, &s).unwrap();
        assert_eq!(get_settings(&c).unwrap().editing.join_ms, 300);
        assert_eq!(list_presets(&c).unwrap().len(), 3);
    }

    #[test]
    fn interrupted_jobs_never_succeed() {
        let c = open_memory().unwrap();
        let j = JobRow {
            id: "j".into(),
            project_id: None,
            kind: "export".into(),
            status: "running".into(),
            stage: None,
            progress: Some(0.5),
            error: None,
            output_path: None,
            created_at: now(),
            updated_at: now(),
        };
        upsert_job(&c, &j).unwrap();
        assert_eq!(reconcile_jobs(&c).unwrap(), 1);
        assert_eq!(list_jobs(&c, 10).unwrap()[0].status, "interrupted");
    }
}
