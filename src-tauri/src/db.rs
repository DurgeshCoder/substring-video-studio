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
    // v2: v1's CHECK rejected 'silent_gap', so analysis failed on any part with
    // a mid-part pause. SQLite cannot alter a CHECK: rebuild the table, keep rows.
    r#"
    CREATE TABLE suggestions_v2 (
      id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      asset_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE CASCADE,
      kind TEXT NOT NULL CHECK(kind IN ('trim_start','trim_end','silent_gap')),
      start_us INTEGER NOT NULL CHECK(start_us>=0), end_us INTEGER NOT NULL CHECK(end_us>start_us),
      reason TEXT NOT NULL, evidence_json TEXT NOT NULL, needs_review INTEGER NOT NULL,
      status TEXT NOT NULL CHECK(status IN ('pending','approved','rejected','stale')),
      analysis_version TEXT NOT NULL, created_at TEXT NOT NULL, resolved_at TEXT
    );
    INSERT INTO suggestions_v2 SELECT id,project_id,asset_id,kind,start_us,end_us,reason,evidence_json,needs_review,status,analysis_version,created_at,resolved_at FROM suggestions;
    DROP TABLE suggestions;
    ALTER TABLE suggestions_v2 RENAME TO suggestions;
    CREATE INDEX suggestions_project ON suggestions(project_id, status, start_us);
    "#,
    // v3: protected source ranges (DATABASE_DESIGN). Independent of undo history:
    // undoing an edit never removes a protection.
    r#"
    CREATE TABLE protected_ranges (
      id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      asset_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE CASCADE,
      start_us INTEGER NOT NULL CHECK(start_us>=0), end_us INTEGER NOT NULL CHECK(end_us>start_us),
      reason TEXT NOT NULL, origin TEXT NOT NULL CHECK(origin IN ('user','analysis')),
      created_at TEXT NOT NULL, revoked_at TEXT
    );
    CREATE INDEX protected_project ON protected_ranges(project_id, asset_id, start_us);
    "#,
    // v4: transcripts (one per asset, JSON with stable segment/word ids), speech
    // suggestion kinds, AI usage and generated content.
    r#"
    CREATE TABLE transcripts (
      asset_id TEXT PRIMARY KEY REFERENCES media_assets(id) ON DELETE CASCADE,
      project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      engine TEXT NOT NULL, model TEXT NOT NULL, language TEXT NOT NULL,
      config_key TEXT NOT NULL, json TEXT NOT NULL,
      created_at TEXT NOT NULL, updated_at TEXT NOT NULL
    );
    CREATE TABLE suggestions_v4 (
      id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      asset_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE CASCADE,
      kind TEXT NOT NULL CHECK(kind IN ('trim_start','trim_end','silent_gap','filler','repeat','retake')),
      start_us INTEGER NOT NULL CHECK(start_us>=0), end_us INTEGER NOT NULL CHECK(end_us>start_us),
      reason TEXT NOT NULL, evidence_json TEXT NOT NULL, needs_review INTEGER NOT NULL,
      status TEXT NOT NULL CHECK(status IN ('pending','approved','rejected','stale')),
      analysis_version TEXT NOT NULL, created_at TEXT NOT NULL, resolved_at TEXT
    );
    INSERT INTO suggestions_v4 SELECT * FROM suggestions;
    DROP TABLE suggestions;
    ALTER TABLE suggestions_v4 RENAME TO suggestions;
    CREATE INDEX suggestions_project ON suggestions(project_id, status, start_us);
    CREATE TABLE ai_usage (
      id TEXT PRIMARY KEY, project_id TEXT, provider TEXT NOT NULL, model TEXT NOT NULL,
      purpose TEXT NOT NULL, input_tokens INTEGER NOT NULL, output_tokens INTEGER NOT NULL,
      est_cost_usd REAL, ok INTEGER NOT NULL, error TEXT, created_at TEXT NOT NULL
    );
    CREATE TABLE ai_content (
      project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
      json TEXT NOT NULL, provider TEXT NOT NULL, model TEXT NOT NULL, updated_at TEXT NOT NULL
    );
    "#,
    // v5: AI-proposed cuts get their own kind so re-running the rule-based
    // detectors never discards (or duplicates) them.
    r#"
    CREATE TABLE suggestions_v5 (
      id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      asset_id TEXT NOT NULL REFERENCES media_assets(id) ON DELETE CASCADE,
      kind TEXT NOT NULL CHECK(kind IN ('trim_start','trim_end','silent_gap','filler','repeat','retake','ai_cut')),
      start_us INTEGER NOT NULL CHECK(start_us>=0), end_us INTEGER NOT NULL CHECK(end_us>start_us),
      reason TEXT NOT NULL, evidence_json TEXT NOT NULL, needs_review INTEGER NOT NULL,
      status TEXT NOT NULL CHECK(status IN ('pending','approved','rejected','stale')),
      analysis_version TEXT NOT NULL, created_at TEXT NOT NULL, resolved_at TEXT
    );
    INSERT INTO suggestions_v5 SELECT * FROM suggestions;
    DROP TABLE suggestions;
    ALTER TABLE suggestions_v5 RENAME TO suggestions;
    CREATE INDEX suggestions_project ON suggestions(project_id, status, start_us);
    "#,
];

pub fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

pub fn open(path: &Path) -> AppResult<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000;")?;
    backup_before_migration(&conn, path)?;
    migrate(&conn)?;
    Ok(conn)
}

/// DATABASE_DESIGN §1: copy an existing database before upgrading its schema.
/// `VACUUM INTO` writes a consistent single-file copy (WAL included).
fn backup_before_migration(conn: &Connection, path: &Path) -> AppResult<()> {
    let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if v == 0 || v as usize >= MIGRATIONS.len() {
        return Ok(());
    }
    let bak = path.with_extension(format!("pre-v{}.bak", MIGRATIONS.len()));
    if !bak.exists() {
        conn.execute("VACUUM INTO ?1", params![bak.to_string_lossy()])?;
    }
    Ok(())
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

/// Suggestion kinds produced by audio/edge analysis.
pub const EDGE_KINDS: &[&str] = &["trim_start", "trim_end", "silent_gap"];
/// Suggestion kinds produced from the transcript (local rules or AI review).
pub const SPEECH_KINDS: &[&str] = &["filler", "repeat", "retake"];
/// Cuts proposed by an AI provider (review-only, replaced only by another AI run).
pub const AI_KINDS: &[&str] = &["ai_cut"];

/// Replaces the pending edge-analysis suggestions of an asset.
pub fn replace_suggestions(c: &Connection, project_id: &str, asset_id: &str, items: &[Suggestion], version: &str) -> AppResult<()> {
    replace_suggestions_of(c, project_id, asset_id, EDGE_KINDS, items, version)
}

/// Marks pending suggestions of `kinds` stale and inserts `items`, in one transaction.
/// Suggestions of other kinds (another analysis) are left alone.
pub fn replace_suggestions_of(
    c: &Connection,
    project_id: &str,
    asset_id: &str,
    kinds: &[&str],
    items: &[Suggestion],
    version: &str,
) -> AppResult<()> {
    let tx = c.unchecked_transaction()?;
    for k in kinds {
        tx.execute(
            "UPDATE suggestions SET status='stale', resolved_at=?3 WHERE project_id=?1 AND asset_id=?2 AND status='pending' AND kind=?4",
            params![project_id, asset_id, now(), k],
        )?;
    }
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

/// A suggestion of this project (a suggestion id from another project is not found).
pub fn get_suggestion(c: &Connection, project_id: &str, id: &str) -> AppResult<Suggestion> {
    list_suggestions_by_id(c, project_id, id)?.ok_or_else(|| AppError::NotFound("Suggestion not found".into()))
}

fn list_suggestions_by_id(c: &Connection, project_id: &str, id: &str) -> AppResult<Option<Suggestion>> {
    Ok(c.query_row(
        "SELECT id,asset_id,kind,start_us,end_us,reason,evidence_json,needs_review,status,created_at FROM suggestions WHERE id=?1 AND project_id=?2",
        params![id, project_id],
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

// ---------- transcripts & AI ----------

pub fn save_transcript(c: &Connection, project_id: &str, t: &crate::transcribe::Transcript) -> AppResult<()> {
    c.execute(
        "INSERT INTO transcripts(asset_id,project_id,engine,model,language,config_key,json,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?8)
         ON CONFLICT(asset_id) DO UPDATE SET engine=excluded.engine, model=excluded.model, language=excluded.language,
           config_key=excluded.config_key, json=excluded.json, updated_at=excluded.updated_at",
        params![t.asset_id, project_id, t.engine, t.model, t.language, t.config_key, serde_json::to_string(t)?, now()],
    )?;
    Ok(())
}

pub fn get_transcript(c: &Connection, asset_id: &str) -> AppResult<Option<crate::transcribe::Transcript>> {
    let j: Option<String> = c
        .query_row("SELECT json FROM transcripts WHERE asset_id=?1", params![asset_id], |r| r.get(0))
        .optional()?;
    Ok(match j {
        Some(j) => Some(serde_json::from_str(&j)?),
        None => None,
    })
}

pub fn list_transcripts(c: &Connection, project_id: &str) -> AppResult<Vec<crate::transcribe::Transcript>> {
    let mut st =
        c.prepare("SELECT t.json FROM transcripts t JOIN media_assets a ON a.id=t.asset_id WHERE t.project_id=?1 ORDER BY a.part_order")?;
    let rows = st.query_map(params![project_id], |r| r.get::<_, String>(0))?;
    let mut out = Vec::new();
    for j in rows {
        out.push(serde_json::from_str(&j?)?);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub fn insert_ai_usage(
    c: &Connection,
    project_id: Option<&str>,
    provider: &str,
    model: &str,
    purpose: &str,
    input_tokens: i64,
    output_tokens: i64,
    est_cost_usd: Option<f64>,
    error: Option<&str>,
) -> AppResult<()> {
    c.execute(
        "INSERT INTO ai_usage(id,project_id,provider,model,purpose,input_tokens,output_tokens,est_cost_usd,ok,error,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![uuid::Uuid::new_v4().to_string(), project_id, provider, model, purpose, input_tokens, output_tokens, est_cost_usd, error.is_none() as i64, error, now()],
    )?;
    Ok(())
}

/// (input tokens, output tokens, estimated USD) across all recorded AI calls.
pub fn ai_usage_totals(c: &Connection) -> AppResult<(i64, i64, f64)> {
    Ok(c.query_row(
        "SELECT COALESCE(SUM(input_tokens),0), COALESCE(SUM(output_tokens),0), COALESCE(SUM(est_cost_usd),0.0) FROM ai_usage",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?)
}

pub fn save_ai_content(c: &Connection, project_id: &str, json: &serde_json::Value, provider: &str, model: &str) -> AppResult<()> {
    c.execute(
        "INSERT INTO ai_content(project_id,json,provider,model,updated_at) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(project_id) DO UPDATE SET json=excluded.json, provider=excluded.provider, model=excluded.model, updated_at=excluded.updated_at",
        params![project_id, serde_json::to_string(json)?, provider, model, now()],
    )?;
    Ok(())
}

pub fn get_ai_content(c: &Connection, project_id: &str) -> AppResult<Option<serde_json::Value>> {
    let j: Option<String> = c
        .query_row("SELECT json FROM ai_content WHERE project_id=?1", params![project_id], |r| r.get(0))
        .optional()?;
    Ok(j.and_then(|j| serde_json::from_str(&j).ok()))
}

// ---------- protected ranges ----------

pub fn insert_protection(c: &Connection, project_id: &str, p: &crate::policy::Protection) -> AppResult<()> {
    c.execute(
        "INSERT INTO protected_ranges(id,project_id,asset_id,start_us,end_us,reason,origin,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![p.id, project_id, p.asset_id, p.start_us, p.end_us, p.reason, p.origin, p.created_at],
    )?;
    Ok(())
}

/// Active (not revoked) protections of a project.
pub fn list_protections(c: &Connection, project_id: &str) -> AppResult<Vec<crate::policy::Protection>> {
    let mut st = c.prepare(
        "SELECT id,asset_id,start_us,end_us,reason,origin,created_at FROM protected_ranges
         WHERE project_id=?1 AND revoked_at IS NULL ORDER BY asset_id, start_us",
    )?;
    let rows = st.query_map(params![project_id], |r| {
        Ok(crate::policy::Protection {
            id: r.get(0)?,
            asset_id: r.get(1)?,
            start_us: r.get(2)?,
            end_us: r.get(3)?,
            reason: r.get(4)?,
            origin: r.get(5)?,
            created_at: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Revokes (keeps the row for the audit trail).
pub fn revoke_protection(c: &Connection, project_id: &str, id: &str) -> AppResult<()> {
    let n = c.execute(
        "UPDATE protected_ranges SET revoked_at=?3 WHERE project_id=?1 AND id=?2 AND revoked_at IS NULL",
        params![project_id, id, now()],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("Protected range not found".into()));
    }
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

    fn asset(c: &Connection, project: &str, id: &str) {
        c.execute(
            "INSERT INTO media_assets(id,project_id,path,display_name,size_bytes,mtime,duration_us,info_json,part_order,order_source,created_at)
             VALUES(?1,?2,'/nonexistent.mp4','x',1,'t',1000000,'{}',0,'user','t')",
            params![id, project],
        )
        .unwrap();
    }

    fn sugg(id: &str, kind: &str) -> Suggestion {
        Suggestion {
            id: id.into(),
            asset_id: "a".into(),
            kind: kind.into(),
            start_us: 0,
            end_us: 10,
            reason: "r".into(),
            evidence: serde_json::json!({}),
            needs_review: true,
            status: "pending".into(),
            created_at: now(),
        }
    }

    #[test]
    fn all_analysis_suggestion_kinds_can_be_stored() {
        // Regression: v1 CHECK only allowed trim_start/trim_end, so any part with
        // a mid-part silent gap failed analysis with a constraint error.
        let c = open_memory().unwrap();
        create_project(&c, "p", "L", &Timeline::default()).unwrap();
        asset(&c, "p", "a");
        let items = [
            sugg("s1", "trim_start"),
            sugg("s2", "trim_end"),
            sugg("s3", "silent_gap"),
            sugg("s5", "filler"),
            sugg("s6", "repeat"),
            sugg("s7", "retake"),
            sugg("s8", "ai_cut"),
        ];
        replace_suggestions(&c, "p", "a", &items, "v").unwrap();
        let kinds: Vec<String> = list_suggestions(&c, "p").unwrap().into_iter().map(|s| s.kind).collect();
        assert_eq!(kinds.len(), 7);
        assert!(kinds.contains(&"silent_gap".to_string()));
        // Unknown kinds are still refused.
        assert!(replace_suggestions(&c, "p", "a", &[sugg("s4", "rm -rf")], "v").is_err());
        assert!(get_suggestion(&c, "p", "s3").is_ok());
        assert!(get_suggestion(&c, "other-project", "s3").is_err(), "suggestions are project-scoped");
    }

    #[test]
    fn migration_keeps_existing_suggestions() {
        // A v1 database with data upgrades in place without losing rows.
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        c.execute_batch(MIGRATIONS[0]).unwrap();
        c.execute_batch("PRAGMA user_version=1").unwrap();
        create_project(&c, "p", "L", &Timeline::default()).unwrap();
        asset(&c, "p", "a");
        replace_suggestions(&c, "p", "a", &[sugg("s1", "trim_start")], "v").unwrap();
        migrate(&c).unwrap();
        let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v as usize, MIGRATIONS.len());
        assert_eq!(list_suggestions(&c, "p").unwrap().len(), 1);
        let fk: i64 = c
            .query_row("PRAGMA foreign_key_check", [], |r| r.get(0))
            .optional()
            .unwrap()
            .map_or(0, |_: i64| 1);
        assert_eq!(fk, 0);
    }

    #[test]
    fn file_database_is_backed_up_before_upgrade() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.db");
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch(MIGRATIONS[0]).unwrap();
            c.execute_batch("PRAGMA user_version=1").unwrap();
            create_project(&c, "p", "Kept", &Timeline::default()).unwrap();
        }
        let c = open(&path).unwrap();
        assert_eq!(list_projects(&c).unwrap()[0].name, "Kept");
        let bak = path.with_extension(format!("pre-v{}.bak", MIGRATIONS.len()));
        let b = Connection::open(&bak).unwrap();
        let v: i64 = b.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, 1, "backup holds the pre-upgrade schema");
        // Fresh databases need no backup.
        let fresh = dir.path().join("new.db");
        open(&fresh).unwrap();
        assert!(!fresh.with_extension(format!("pre-v{}.bak", MIGRATIONS.len())).exists());
    }

    #[test]
    fn protections_are_listed_until_revoked() {
        let c = open_memory().unwrap();
        create_project(&c, "p", "L", &Timeline::default()).unwrap();
        asset(&c, "p", "a");
        let pr = crate::policy::Protection {
            id: "x".into(),
            asset_id: "a".into(),
            start_us: 5,
            end_us: 9,
            reason: "silent coding".into(),
            origin: "user".into(),
            created_at: now(),
        };
        insert_protection(&c, "p", &pr).unwrap();
        assert_eq!(list_protections(&c, "p").unwrap(), vec![pr.clone()]);
        let bad = crate::policy::Protection {
            id: "y".into(),
            start_us: 9,
            end_us: 9,
            ..pr.clone()
        };
        assert!(insert_protection(&c, "p", &bad).is_err(), "empty range refused");
        assert!(revoke_protection(&c, "other", "x").is_err(), "project-scoped");
        revoke_protection(&c, "p", "x").unwrap();
        assert!(list_protections(&c, "p").unwrap().is_empty());
        assert!(revoke_protection(&c, "p", "x").is_err());
    }

    /// Upgrades a *copy* of a real database: `LCWD_DB_COPY=/path/copy.db cargo test --lib real_db_copy -- --ignored`.
    /// Never point this at the live database.
    #[test]
    #[ignore]
    fn real_db_copy_upgrades_without_losing_data() {
        let path = std::path::PathBuf::from(std::env::var("LCWD_DB_COPY").expect("LCWD_DB_COPY"));
        let count = |c: &Connection, t: &str| -> i64 { c.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0)).unwrap() };
        let before = {
            let c = Connection::open(&path).unwrap();
            ["projects", "revisions", "media_assets", "suggestions", "jobs"].map(|t| count(&c, t))
        };
        let c = open(&path).unwrap();
        let after = ["projects", "revisions", "media_assets", "suggestions", "jobs"].map(|t| count(&c, t));
        assert_eq!(before, after);
        let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v as usize, MIGRATIONS.len());
        for p in list_projects(&c).unwrap() {
            head(&c, &p.id).unwrap();
            list_suggestions(&c, &p.id).unwrap();
            list_assets(&c, &p.id).unwrap();
            assert!(list_protections(&c, &p.id).unwrap().is_empty());
        }
        let ok: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
        assert_eq!(ok, "ok");
        eprintln!("upgraded copy: counts {after:?}, schema v{v}");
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
