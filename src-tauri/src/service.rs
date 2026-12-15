//! Application services: orchestrate DB, timeline engine, analysis and render.

use crate::analysis::edge;
use crate::db::{self, AssetRow, ProjectSummary, Suggestion};
use crate::error::{AppError, AppResult};
use crate::media::{probe, thumbs};
use crate::ordering;
use crate::policy::{self, Protection};
use crate::render::{compile, export};
use crate::state::{self, AppState, JobCtx};
use crate::timeline::{self, Join, JoinKind, Layout, Op, Part, SpeechBounds, Timeline};
use crate::tools::{self, Tools};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub project_id: String,
    pub seq: i64,
    pub label: String,
    pub timeline: Timeline,
    pub layout: Layout,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OrderInfo {
    pub ambiguous: bool,
    pub reasons: Vec<String>,
    pub confirmed: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProjectBundle {
    pub project: ProjectSummary,
    pub assets: Vec<AssetRow>,
    pub suggestions: Vec<Suggestion>,
    pub snapshot: Snapshot,
    pub order: OrderInfo,
    /// Active protected source ranges (policy.rs).
    pub protections: Vec<Protection>,
}

pub fn tools_for(state: &AppState) -> AppResult<Tools> {
    let s = db::get_settings(&*state.conn()?)?;
    tools::resolve(s.tools.ffmpeg_path.as_deref(), s.tools.ffprobe_path.as_deref())
}

fn speech_map(assets: &[AssetRow]) -> HashMap<String, SpeechBounds> {
    assets
        .iter()
        .filter_map(|a| {
            let an = a.analysis.as_ref()?;
            Some((
                a.id.clone(),
                SpeechBounds {
                    start_us: an.speech_start_us?,
                    end_us: an.speech_end_us?,
                },
            ))
        })
        .collect()
}

pub fn snapshot(state: &AppState, project_id: &str) -> AppResult<Snapshot> {
    let c = state.conn()?;
    let h = db::head(&c, project_id)?;
    let assets = db::list_assets(&c, project_id)?;
    let layout = timeline::compute_layout(&h.timeline, &speech_map(&assets));
    Ok(Snapshot {
        project_id: project_id.into(),
        seq: h.seq,
        label: h.label,
        can_undo: db::undo_target(&c, project_id)?.is_some(),
        can_redo: db::redo_target(&c, project_id)?.is_some(),
        timeline: h.timeline,
        layout,
    })
}

fn order_info(state: &AppState, project_id: &str, assets: &[AssetRow]) -> AppResult<OrderInfo> {
    let stems: Vec<String> = assets.iter().map(|a| stem_of(&a.display_name)).collect();
    let r = ordering::propose(&stems);
    let confirmed = db::project_summary(&*state.conn()?, project_id)?.order_confirmed;
    Ok(OrderInfo {
        ambiguous: r.ambiguous,
        reasons: r.reasons,
        confirmed,
    })
}

pub fn bundle(app: &AppHandle, state: &AppState, project_id: &str) -> AppResult<ProjectBundle> {
    let (project, assets, suggestions, protections) = {
        let c = state.conn()?;
        (
            db::project_summary(&c, project_id)?,
            db::list_assets(&c, project_id)?,
            db::list_suggestions(&c, project_id)?,
            db::list_protections(&c, project_id)?,
        )
    };
    allow_assets(app, &assets);
    let order = order_info(state, project_id, &assets)?;
    Ok(ProjectBundle {
        project,
        snapshot: snapshot(state, project_id)?,
        assets,
        suggestions,
        order,
        protections,
    })
}

fn allow_assets(app: &AppHandle, assets: &[AssetRow]) {
    let scope = app.asset_protocol_scope();
    for a in assets {
        let _ = scope.allow_file(&a.path);
        if let Some(p) = &a.preview_path {
            let _ = scope.allow_file(p);
        }
    }
}

fn stem_of(name: &str) -> String {
    Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string())
}

pub fn create_project(state: &AppState, name: &str) -> AppResult<ProjectSummary> {
    let name = name.trim();
    if name.is_empty() || name.len() > 200 {
        return Err(AppError::Invalid("Project name must be 1–200 characters".into()));
    }
    let settings = db::get_settings(&*state.conn()?)?;
    let t = Timeline {
        fade_in_us: settings.editing.fade_in_ms as i64 * 1000,
        fade_out_us: settings.editing.fade_out_ms as i64 * 1000,
        join_pause_us: (settings.editing.join_pause_ms as i64 * 1000).clamp(0, crate::timeline::model::MAX_JOIN_PAUSE_US),
        ..Default::default()
    };
    let id = uuid::Uuid::new_v4().to_string();
    let c = state.conn()?;
    db::create_project(&c, &id, name, &t)?;
    db::project_summary(&c, &id)
}

fn join_from_settings(state: &AppState) -> AppResult<Join> {
    let s = db::get_settings(&*state.conn()?)?;
    let kind = match s.editing.join_kind.as_str() {
        "dip" => JoinKind::Dip,
        "cut" => JoinKind::Cut,
        _ => JoinKind::Crossfade,
    };
    Ok(Join {
        kind,
        duration_us: s.editing.join_ms as i64 * 1000,
    })
}

pub fn import_media(app: &AppHandle, state: &AppState, project_id: &str, paths: Vec<String>) -> AppResult<(ProjectBundle, Vec<String>)> {
    let tools = tools_for(state)?;
    let existing = db::list_assets(&*state.conn()?, project_id)?;
    let mut new_assets = Vec::new();
    let mut errors = Vec::new();
    for p in paths {
        let pb = PathBuf::from(&p);
        let canon = match pb.canonicalize() {
            Ok(c) if c.is_file() => c,
            _ => {
                errors.push(format!("{p}: not a readable file"));
                continue;
            }
        };
        let ext = canon.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !["mp4", "mov", "mkv", "m4v"].contains(&ext.as_str()) {
            errors.push(format!("{}: unsupported file type (use MP4, MOV or MKV)", canon.display()));
            continue;
        }
        let path_s = canon.display().to_string();
        if existing.iter().chain(new_assets.iter()).any(|a: &AssetRow| a.path == path_s) {
            errors.push(format!("{}: already in this project", canon.display()));
            continue;
        }
        match probe::probe(&tools, &canon) {
            Ok(info) => {
                let display = canon.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let meta = std::fs::metadata(&canon)?;
                let mtime = meta
                    .modified()
                    .ok()
                    .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339())
                    .unwrap_or_default();
                let row = AssetRow {
                    id: uuid::Uuid::new_v4().to_string(),
                    project_id: project_id.into(),
                    preview_path: info.preview_native.then(|| path_s.clone()),
                    path: path_s,
                    display_name: display,
                    size_bytes: meta.len() as i64,
                    duration_us: info.duration_us,
                    info,
                    part_order: 0,
                    order_source: "filename_numeric".into(),
                    analysis: None,
                    analysis_status: "pending".into(),
                    filmstrip: None,
                    waveform_path: None,
                    missing: false,
                };
                db::insert_asset(&*state.conn()?, &row, &mtime)?;
                new_assets.push(row);
            }
            Err(e) => errors.push(format!("{}: {e}", canon.display())),
        }
    }
    if new_assets.is_empty() {
        if errors.is_empty() {
            errors.push("No files to import".into());
        }
        return Ok((bundle(app, state, project_id)?, errors));
    }
    // Order all assets numerically by file name.
    let mut all: Vec<AssetRow> = existing.into_iter().chain(new_assets.iter().cloned()).collect();
    let stems: Vec<String> = all.iter().map(|a| stem_of(&a.display_name)).collect();
    let ord = ordering::propose(&stems);
    {
        let c = state.conn()?;
        for (pos, &i) in ord.order.iter().enumerate() {
            db::set_asset_order(&c, &all[i].id, pos as i64, "filename_numeric")?;
            all[i].part_order = pos as i64;
        }
        db::set_order_confirmed(&c, project_id, !ord.ambiguous)?;
    }
    // Add parts for new assets, then order parts by asset order.
    let h = db::head(&*state.conn()?, project_id)?;
    let parts: Vec<Part> = new_assets
        .iter()
        .map(|a| Part {
            id: uuid::Uuid::new_v4().to_string(),
            asset_id: a.id.clone(),
            source_in_us: 0,
            source_out_us: a.duration_us,
            asset_duration_us: a.duration_us,
            speed: 1.0,
            volume: 1.0,
        })
        .collect();
    let added = timeline::apply(
        &h.timeline,
        &Op::AddParts {
            parts,
            join: join_from_settings(state)?,
        },
    )?;
    let order_of: HashMap<&str, i64> = all.iter().map(|a| (a.id.as_str(), a.part_order)).collect();
    let mut ids: Vec<(i64, i64, String)> = added
        .parts
        .iter()
        .map(|p| {
            (
                order_of.get(p.asset_id.as_str()).copied().unwrap_or(i64::MAX),
                p.source_in_us,
                p.id.clone(),
            )
        })
        .collect();
    ids.sort();
    let op = Op::Batch {
        ops: vec![
            Op::AddParts {
                parts: added.parts[h.timeline.parts.len()..].to_vec(),
                join: join_from_settings(state)?,
            },
            Op::ReorderParts {
                part_ids: ids.into_iter().map(|x| x.2).collect(),
            },
        ],
        label: format!("Import {} part(s)", new_assets.len()),
    };
    let next = timeline::apply(&h.timeline, &op)?;
    db::commit(&*state.conn()?, project_id, h.seq, &next, &op, "user")?;
    start_analysis(app, state, project_id, new_assets.iter().map(|a| a.id.clone()).collect())?;
    Ok((bundle(app, state, project_id)?, errors))
}

pub fn confirm_order(app: &AppHandle, state: &AppState, project_id: &str, asset_ids: Vec<String>) -> AppResult<ProjectBundle> {
    let assets = db::list_assets(&*state.conn()?, project_id)?;
    if asset_ids.len() != assets.len() || !assets.iter().all(|a| asset_ids.contains(&a.id)) {
        return Err(AppError::Invalid("Order must list every part exactly once".into()));
    }
    {
        let c = state.conn()?;
        for (i, id) in asset_ids.iter().enumerate() {
            db::set_asset_order(&c, id, i as i64, "user")?;
        }
        db::set_order_confirmed(&c, project_id, true)?;
    }
    let h = db::head(&*state.conn()?, project_id)?;
    let pos: HashMap<&str, usize> = asset_ids.iter().enumerate().map(|(i, a)| (a.as_str(), i)).collect();
    let mut parts: Vec<(usize, i64, String)> = h
        .timeline
        .parts
        .iter()
        .map(|p| {
            (
                pos.get(p.asset_id.as_str()).copied().unwrap_or(usize::MAX),
                p.source_in_us,
                p.id.clone(),
            )
        })
        .collect();
    parts.sort();
    let op = Op::ReorderParts {
        part_ids: parts.into_iter().map(|p| p.2).collect(),
    };
    let next = timeline::apply(&h.timeline, &op)?;
    if next != h.timeline {
        db::commit(&*state.conn()?, project_id, h.seq, &next, &op, "user")?;
    }
    bundle(app, state, project_id)
}

fn validate_op_paths(state: &AppState, op: &Op) -> AppResult<()> {
    let overlays_dir = state.cache_dir.join("overlays");
    let check = |o: &timeline::Overlay| -> AppResult<()> {
        if let Some(r) = o.raster_path.as_deref().filter(|r| !r.is_empty()) {
            let p = Path::new(r)
                .canonicalize()
                .map_err(|_| AppError::Invalid("Overlay image missing; re-render it".into()))?;
            if !p.starts_with(overlays_dir.canonicalize()?) {
                return Err(AppError::Invalid("Overlay raster must be created by the app".into()));
            }
        }
        if let Some(i) = o.image_path.as_deref().filter(|r| !r.is_empty())
            && !Path::new(i).is_file()
        {
            return Err(AppError::Invalid(format!("Image not found: {i}")));
        }
        Ok(())
    };
    match op {
        Op::AddOverlay { overlay } | Op::UpdateOverlay { overlay } => check(overlay),
        Op::Batch { ops, .. } => ops.iter().try_for_each(|o| validate_op_paths(state, o)),
        _ => Ok(()),
    }
}

pub fn apply_edit(state: &AppState, project_id: &str, expected_seq: i64, op: Op) -> AppResult<Snapshot> {
    validate_op_paths(state, &op)?;
    {
        let c = state.conn()?;
        let h = db::head(&c, project_id)?;
        if h.seq != expected_seq {
            return Err(AppError::StaleRevision);
        }
        let next = timeline::apply(&h.timeline, &op)?;
        db::commit(&c, project_id, expected_seq, &next, &op, "user")?;
    }
    snapshot(state, project_id)
}

pub fn undo(state: &AppState, project_id: &str) -> AppResult<Snapshot> {
    {
        let c = state.conn()?;
        if let Some(t) = db::undo_target(&c, project_id)? {
            db::move_head(&c, project_id, t)?;
        }
    }
    snapshot(state, project_id)
}

pub fn redo(state: &AppState, project_id: &str) -> AppResult<Snapshot> {
    {
        let c = state.conn()?;
        if let Some(t) = db::redo_target(&c, project_id)? {
            db::move_head(&c, project_id, t)?;
        }
    }
    snapshot(state, project_id)
}

/// Protected ranges win over any suggestion that would remove or speed up content.
fn refuse_if_protected(prots: &[Protection], s: &Suggestion) -> AppResult<()> {
    match policy::overlapping(prots, &s.asset_id, s.start_us, s.end_us) {
        Some(p) => Err(AppError::Invalid(format!(
            "Kept: this range overlaps a protected range ({}, {:.1}–{:.1} s). Remove the protection first if you really want to change it.",
            p.reason,
            p.start_us as f64 / 1e6,
            p.end_us as f64 / 1e6
        ))),
        None => Ok(()),
    }
}

/// Protects the source content shown in output range [start, end) (one row per
/// source span; crossfades protect both sides).
pub fn protect_output_range(state: &AppState, project_id: &str, start_us: i64, end_us: i64, reason: &str) -> AppResult<Vec<Protection>> {
    let reason = reason.trim();
    if reason.is_empty() || reason.chars().count() > 200 {
        return Err(AppError::Invalid("Give the protection a short reason (1–200 characters)".into()));
    }
    if end_us - start_us < 100_000 {
        return Err(AppError::InvalidRange("Mark an In → Out range of at least 0.1 s".into()));
    }
    let snap = snapshot(state, project_id)?;
    let spans = policy::output_range_to_source(&snap.layout, start_us, end_us);
    if spans.is_empty() {
        return Err(AppError::InvalidRange("That range is outside the lecture".into()));
    }
    let c = state.conn()?;
    let tx = c.unchecked_transaction()?;
    for (asset_id, s, e) in spans {
        db::insert_protection(
            &tx,
            project_id,
            &Protection {
                id: uuid::Uuid::new_v4().to_string(),
                asset_id,
                start_us: s,
                end_us: e,
                reason: reason.to_string(),
                origin: "user".into(),
                created_at: db::now(),
            },
        )?;
    }
    tx.commit()?;
    db::list_protections(&c, project_id)
}

pub fn remove_protection(state: &AppState, project_id: &str, id: &str) -> AppResult<Vec<Protection>> {
    let c = state.conn()?;
    db::revoke_protection(&c, project_id, id)?;
    db::list_protections(&c, project_id)
}

/// Builds the SetTrim op that applies (or reverts) a trim suggestion.
/// Op for an approved silent gap: cut it or speed it up (creator's setting).
fn gap_op(t: &Timeline, s: &Suggestion, g: &crate::settings::GapSettings) -> AppResult<Op> {
    let part = t
        .parts
        .iter()
        .filter(|p| p.asset_id == s.asset_id && (p.speed - 1.0).abs() < f64::EPSILON)
        .max_by_key(|p| s.end_us.min(p.source_out_us) - s.start_us.max(p.source_in_us))
        .filter(|p| s.end_us.min(p.source_out_us) - s.start_us.max(p.source_in_us) >= timeline::MIN_PART_US)
        .ok_or_else(|| AppError::NotFound("This gap is no longer on the timeline".into()))?;
    let id = || uuid::Uuid::new_v4().to_string();
    Ok(match g.action.as_str() {
        "speed" => Op::SpeedRange {
            part_id: part.id.clone(),
            start_us: s.start_us,
            end_us: s.end_us,
            speed: g.speed,
            mid_part_id: id(),
            right_part_id: id(),
        },
        "cut" => Op::RemoveRange {
            part_id: part.id.clone(),
            start_us: s.start_us,
            end_us: s.end_us,
            new_part_id: id(),
        },
        _ => {
            return Err(AppError::Invalid(
                "Auto cut is not available until qualification; choose cut or speed-up".into(),
            ));
        }
    })
}

fn trim_op(t: &Timeline, s: &Suggestion, revert: bool) -> AppResult<Option<Op>> {
    if s.kind != "trim_start" && s.kind != "trim_end" {
        return Ok(None);
    }
    let parts: Vec<&Part> = t.parts.iter().filter(|p| p.asset_id == s.asset_id).collect();
    if parts.is_empty() {
        return Err(AppError::NotFound("This part is no longer on the timeline".into()));
    }
    let op = if s.kind == "trim_start" {
        let p = parts.iter().min_by_key(|p| p.source_in_us).unwrap();
        let new_in = if revert {
            if p.source_in_us != s.end_us {
                return Ok(None); // user adjusted it since; leave their edit alone
            }
            0
        } else {
            if p.source_in_us >= s.end_us {
                return Ok(None);
            }
            s.end_us
        };
        Op::SetTrim {
            part_id: p.id.clone(),
            source_in_us: new_in,
            source_out_us: p.source_out_us,
        }
    } else {
        let p = parts.iter().max_by_key(|p| p.source_out_us).unwrap();
        let new_out = if revert {
            if p.source_out_us != s.start_us {
                return Ok(None);
            }
            p.asset_duration_us
        } else {
            if p.source_out_us <= s.start_us {
                return Ok(None);
            }
            s.start_us
        };
        Op::SetTrim {
            part_id: p.id.clone(),
            source_in_us: p.source_in_us,
            source_out_us: new_out,
        }
    };
    Ok(Some(op))
}

pub fn resolve_suggestion(
    state: &AppState,
    project_id: &str,
    id: &str,
    approve: bool,
    expected_seq: i64,
) -> AppResult<(Snapshot, Vec<Suggestion>)> {
    {
        let c = state.conn()?;
        let s = db::get_suggestion(&c, project_id, id)?;
        let h = db::head(&c, project_id)?;
        if h.seq != expected_seq {
            return Err(AppError::StaleRevision);
        }
        let wanted = if approve { "approved" } else { "rejected" };
        if approve && s.status != "approved" {
            refuse_if_protected(&db::list_protections(&c, project_id)?, &s)?;
        }
        let cuts_range = s.kind == "silent_gap" || db::SPEECH_KINDS.contains(&s.kind.as_str()) || db::AI_KINDS.contains(&s.kind.as_str());
        if cuts_range && s.status != wanted {
            if s.status == "approved" {
                return Err(AppError::Invalid(
                    "This cut is already applied — use Undo (⌘Z) to bring it back".into(),
                ));
            }
            if approve {
                let op = if s.kind == "silent_gap" {
                    gap_op(&h.timeline, &s, &db::get_settings(&c)?.gaps)?
                } else {
                    crate::speech::suggestion_op(&c, &h.timeline, &s)?
                };
                let next = timeline::apply(&h.timeline, &op)?;
                db::commit(&c, project_id, h.seq, &next, &op, "user")?;
            }
            db::set_suggestion_status(&c, id, wanted)?;
        } else if s.status != wanted {
            let revert = !approve && s.status == "approved";
            if (approve || revert)
                && let Some(op) = trim_op(&h.timeline, &s, revert)?
            {
                {
                    let label = if approve { "Approve trim" } else { "Revert trim" };
                    let op = Op::Batch {
                        ops: vec![op],
                        label: label.into(),
                    };
                    let next = timeline::apply(&h.timeline, &op)?;
                    db::commit(&c, project_id, h.seq, &next, &op, "user")?;
                }
            }
            db::set_suggestion_status(&c, id, wanted)?;
        }
    }
    Ok((snapshot(state, project_id)?, db::list_suggestions(&*state.conn()?, project_id)?))
}

pub fn approve_all_safe(state: &AppState, project_id: &str, expected_seq: i64) -> AppResult<(Snapshot, Vec<Suggestion>)> {
    {
        let c = state.conn()?;
        let h = db::head(&c, project_id)?;
        if h.seq != expected_seq {
            return Err(AppError::StaleRevision);
        }
        let prots = db::list_protections(&c, project_id)?;
        // Suggestions touching a protected range stay pending (policy.rs).
        let pending: Vec<Suggestion> = db::list_suggestions(&c, project_id)?
            .into_iter()
            .filter(|s| s.status == "pending" && !s.needs_review && matches!(s.kind.as_str(), "trim_start" | "trim_end"))
            .filter(|s| policy::overlapping(&prots, &s.asset_id, s.start_us, s.end_us).is_none())
            .collect();
        let mut t = h.timeline.clone();
        let mut ops = Vec::new();
        for s in &pending {
            if let Some(op) = trim_op(&t, s, false)? {
                t = timeline::apply(&t, &op)?;
                ops.push(op);
            }
        }
        if !ops.is_empty() {
            let op = Op::Batch {
                ops,
                label: format!("Approve {} safe trim(s)", pending.len()),
            };
            let next = timeline::apply(&h.timeline, &op)?;
            db::commit(&c, project_id, h.seq, &next, &op, "user")?;
        }
        for s in &pending {
            db::set_suggestion_status(&c, &s.id, "approved")?;
        }
    }
    Ok((snapshot(state, project_id)?, db::list_suggestions(&*state.conn()?, project_id)?))
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BulkApproval {
    pub snapshot: Snapshot,
    pub suggestions: Vec<Suggestion>,
    pub applied: usize,
    /// Why each skipped suggestion stayed pending.
    pub skipped: Vec<String>,
}

/// The creator approves a listed set of pending suggestions at once. Applied
/// as one undoable revision; any that touch a protected range or no longer fit
/// the timeline stay pending and are reported.
pub fn approve_many(state: &AppState, project_id: &str, ids: &[String], expected_seq: i64) -> AppResult<BulkApproval> {
    if ids.len() > 2000 {
        return Err(AppError::Invalid("Too many suggestions in one approval".into()));
    }
    let (applied, skipped) = {
        let c = state.conn()?;
        let h = db::head(&c, project_id)?;
        if h.seq != expected_seq {
            return Err(AppError::StaleRevision);
        }
        let prots = db::list_protections(&c, project_id)?;
        let gaps = db::get_settings(&c)?.gaps;
        let mut list: Vec<Suggestion> = Vec::new();
        for id in ids {
            let s = db::get_suggestion(&c, project_id, id)?;
            if s.status == "pending" {
                list.push(s);
            }
        }
        // Edge trims first, then cuts in source order.
        list.sort_by_key(|s| (!s.kind.starts_with("trim_"), s.asset_id.clone(), s.start_us));
        let mut t = h.timeline.clone();
        let mut ops = Vec::new();
        let mut done: Vec<String> = Vec::new();
        let mut skipped = Vec::new();
        for s in &list {
            if let Err(e) = refuse_if_protected(&prots, s) {
                skipped.push(format!("{}: {e}", s.reason));
                continue;
            }
            let op = if s.kind.starts_with("trim_") {
                trim_op(&t, s, false)
            } else if s.kind == "silent_gap" {
                gap_op(&t, s, &gaps).map(Some)
            } else {
                crate::speech::suggestion_op(&c, &t, s).map(Some)
            };
            match op.and_then(|o| match o {
                Some(o) => timeline::apply(&t, &o).map(|n| Some((o, n))),
                None => Ok(None),
            }) {
                Ok(Some((o, n))) => {
                    t = n;
                    ops.push(o);
                    done.push(s.id.clone());
                }
                Ok(None) => done.push(s.id.clone()),
                Err(e) => skipped.push(format!("{}: {e}", s.reason)),
            }
        }
        if !ops.is_empty() {
            let op = Op::Batch {
                label: format!("Approve {} suggestion(s)", done.len()),
                ops,
            };
            let next = timeline::apply(&h.timeline, &op)?;
            db::commit(&c, project_id, h.seq, &next, &op, "user")?;
        }
        for id in &done {
            db::set_suggestion_status(&c, id, "approved")?;
        }
        (done.len(), skipped)
    };
    Ok(BulkApproval {
        snapshot: snapshot(state, project_id)?,
        suggestions: db::list_suggestions(&*state.conn()?, project_id)?,
        applied,
        skipped,
    })
}

// ---------------- chapters ----------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChapterView {
    #[serde(flatten)]
    pub set: timeline::chapters::ChapterSet,
    pub youtube_text: String,
    pub total_us: i64,
}

fn chapter_set(snap: &Snapshot, assets: &[AssetRow]) -> timeline::chapters::ChapterSet {
    let sources: Vec<timeline::chapters::ChapterSource> = assets
        .iter()
        .map(|a| timeline::chapters::ChapterSource {
            asset_id: &a.id,
            display_name: &a.display_name,
            container: &a.info.chapters,
        })
        .collect();
    timeline::chapters::generate(&snap.timeline, &snap.layout, &sources)
}

/// Chapters of the current edited timeline (recomputed from the head revision).
pub fn chapters(state: &AppState, project_id: &str) -> AppResult<ChapterView> {
    let snap = snapshot(state, project_id)?;
    let assets = db::list_assets(&*state.conn()?, project_id)?;
    let set = chapter_set(&snap, &assets);
    Ok(ChapterView {
        youtube_text: timeline::chapters::youtube_text(&set, snap.layout.total_us),
        total_us: snap.layout.total_us,
        set,
    })
}

// ---------------- analysis job ----------------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AnalysisReady {
    project_id: String,
    asset_id: String,
}

pub fn start_analysis(app: &AppHandle, state: &AppState, project_id: &str, asset_ids: Vec<String>) -> AppResult<String> {
    let ctx = state::start_job(app, state, Some(project_id), "analysis")?;
    let id = ctx.id();
    let app2 = app.clone();
    let pid = project_id.to_string();
    let lock = state.analysis_lock.clone();
    tauri::async_runtime::spawn(async move {
        let _guard = lock.lock().await;
        let st = app2.state::<AppState>();
        let n = asset_ids.len().max(1);
        let mut result: AppResult<Option<String>> = Ok(None);
        for (i, aid) in asset_ids.iter().enumerate() {
            if ctx.cancelled() {
                result = Err(AppError::Cancelled);
                break;
            }
            let name = db::get_asset(&st.conn().unwrap(), aid).map(|a| a.display_name).unwrap_or_default();
            ctx.progress(&st, &format!("Analyzing {name}"), Some(i as f64 / n as f64));
            let app3 = app2.clone();
            let ctx2 = ctx.clone();
            let (pid2, aid2) = (pid.clone(), aid.clone());
            let r = tauri::async_runtime::spawn_blocking(move || {
                let st = app3.state::<AppState>();
                analyze_asset(&st, &pid2, &aid2, &ctx2)
            })
            .await
            .unwrap_or_else(|e| Err(AppError::ToolFailed(e.to_string())));
            match r {
                Ok(()) => {
                    let _ = app2.emit(
                        "analysis_ready",
                        AnalysisReady {
                            project_id: pid.clone(),
                            asset_id: aid.clone(),
                        },
                    );
                }
                Err(AppError::Cancelled) => {
                    let _ = db::set_analysis_status(&st.conn().unwrap(), aid, "pending");
                    result = Err(AppError::Cancelled);
                    break;
                }
                Err(e) => {
                    let _ = db::set_analysis_status(&st.conn().unwrap(), aid, "failed");
                    let _ = app2.emit(
                        "analysis_ready",
                        AnalysisReady {
                            project_id: pid.clone(),
                            asset_id: aid.clone(),
                        },
                    );
                    result = Err(AppError::ToolFailed(format!("{name}: {e}")));
                }
            }
        }
        state::finish_job(&st, &ctx, &result);
    });
    Ok(id)
}

pub(crate) fn analyze_asset(state: &AppState, project_id: &str, asset_id: &str, ctx: &JobCtx) -> AppResult<()> {
    let (asset, settings) = {
        let c = state.conn()?;
        db::set_analysis_status(&c, asset_id, "running")?;
        (db::get_asset(&c, asset_id)?, db::get_settings(&c)?)
    };
    if asset.missing {
        return Err(AppError::NotFound(format!("Media missing: {}", asset.path)));
    }
    let tools = tools_for(state)?;
    let src = PathBuf::from(&asset.path);
    // Filmstrip first so the UI fills in quickly.
    let fs_path = state.cache_dir.join("thumbs").join(format!("{asset_id}.jpg"));
    let fs = thumbs::make_filmstrip(&tools, &src, &asset.info, &fs_path).ok();
    if let Some(f) = &fs {
        db::set_filmstrip(&*state.conn()?, asset_id, f)?;
        let _ = ctx.app.asset_protocol_scope().allow_file(&fs_path);
    }
    if asset.preview_path.is_none() {
        let proxy = state.cache_dir.join("proxies").join(format!("{asset_id}.mp4"));
        thumbs::make_preview_proxy(&tools, &src, &proxy)?;
        state.conn()?.execute(
            "UPDATE media_assets SET preview_path=?2 WHERE id=?1",
            rusqlite::params![asset_id, proxy.display().to_string()],
        )?;
        let _ = ctx.app.asset_protocol_scope().allow_file(&proxy);
    }
    let cancel = || ctx.cancelled();
    let (analysis, peaks) = edge::analyze(
        &tools,
        &src,
        &asset.info,
        &settings.trim,
        &settings.gaps,
        &settings.trim.webcam_masks,
        &cancel,
    )?;
    let wf_path = state.cache_dir.join("waveforms").join(format!("{asset_id}.bin"));
    std::fs::write(&wf_path, &peaks)?;
    let suggestions: Vec<Suggestion> = analysis
        .proposals
        .iter()
        .map(|p| Suggestion {
            id: uuid::Uuid::new_v4().to_string(),
            asset_id: asset_id.into(),
            kind: p.kind.clone(),
            start_us: p.start_us,
            end_us: p.end_us,
            reason: p.reason.clone(),
            evidence: serde_json::json!({ "levels": analysis.levels, "screen": p.screen, "speechStartUs": analysis.speech_start_us, "speechEndUs": analysis.speech_end_us, "version": analysis.analysis_version }),
            needs_review: p.needs_review,
            status: "pending".into(),
            created_at: db::now(),
        })
        .collect();
    let c = state.conn()?;
    db::replace_suggestions(&c, project_id, asset_id, &suggestions, &analysis.analysis_version)?;
    db::save_analysis(&c, asset_id, &analysis, fs.as_ref(), Some(&wf_path.display().to_string()))?;
    Ok(())
}

pub fn waveform(state: &AppState, asset_id: &str) -> AppResult<String> {
    let a = db::get_asset(&*state.conn()?, asset_id)?;
    let p = a.waveform_path.ok_or_else(|| AppError::NotFound("Waveform not ready".into()))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(std::fs::read(p)?))
}

pub fn save_overlay_raster(app: &AppHandle, state: &AppState, project_id: &str, overlay_id: &str, png_b64: &str) -> AppResult<String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(png_b64.trim_start_matches("data:image/png;base64,"))
        .map_err(|_| AppError::Invalid("Overlay image is not valid base64".into()))?;
    if bytes.len() > 40 * 1024 * 1024 || !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err(AppError::Invalid("Overlay image must be a PNG under 40 MB".into()));
    }
    let safe = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !safe(project_id) || !safe(overlay_id) {
        return Err(AppError::Invalid("Bad id".into()));
    }
    use sha2::Digest;
    let hash = format!("{:x}", sha2::Sha256::digest(&bytes));
    let dir = state.cache_dir.join("overlays").join(project_id);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{overlay_id}-{}.png", &hash[..12]));
    if !path.exists() {
        std::fs::write(&path, &bytes)?;
    }
    let _ = app.asset_protocol_scope().allow_file(&path);
    Ok(path.display().to_string())
}

// ---------------- export ----------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExportEstimate {
    pub duration_us: i64,
    pub width: i64,
    pub height: i64,
    pub estimated_bytes: u64,
    pub free_bytes: Option<u64>,
    pub dest_exists: bool,
    pub encoder_note: Option<String>,
}

type ExportInputs = (Snapshot, Vec<AssetRow>, HashMap<String, compile::AssetRef>, usize);

fn export_inputs(state: &AppState, project_id: &str) -> AppResult<ExportInputs> {
    let snap = snapshot(state, project_id)?;
    let (assets, settings) = {
        let c = state.conn()?;
        (db::list_assets(&c, project_id)?, db::get_settings(&c)?)
    };
    let mut map = HashMap::new();
    for a in &assets {
        if snap.timeline.parts.iter().any(|p| p.asset_id == a.id) {
            if a.missing {
                return Err(AppError::NotFound(format!("Media missing: {}", a.path)));
            }
            map.insert(
                a.id.clone(),
                compile::AssetRef {
                    path: PathBuf::from(&a.path),
                    info: a.info.clone(),
                },
            );
        }
    }
    Ok((snap, assets, map, settings.trim.teaching_audio_index))
}

pub fn estimate(state: &AppState, project_id: &str, es: &compile::ExportSettings) -> AppResult<ExportEstimate> {
    let (snap, _, map, audio_idx) = export_inputs(state, project_id)?;
    let st = {
        let s = db::get_settings(&*state.conn()?)?;
        tools::status(s.tools.ffmpeg_path.as_deref(), s.tools.ffprobe_path.as_deref())
    };
    let mut est_settings = es.clone();
    // Estimation tolerates missing rasters.
    let mut t = snap.timeline.clone();
    for o in t.overlays.iter_mut() {
        if o.raster_path.is_none() {
            o.raster_path = Some("pending.png".into());
        }
    }
    est_settings.dest_path = String::new();
    let c = compile::compile(
        &t,
        &snap.layout,
        &map,
        audio_idx,
        &est_settings,
        st.has_videotoolbox,
        st.has_hevc_videotoolbox,
    )?;
    let kbps =
        compile::video_bitrate_kbps(es, c.width, c.height, c.fps_num as f64 / c.fps_den as f64) as u64 + es.audio_bitrate_kbps as u64;
    let crf_factor = if es.encoder == "software" && es.quality != "custom" {
        0.6
    } else {
        1.0
    };
    let bytes = (kbps as f64 * 1000.0 / 8.0 * c.expected_us as f64 / 1e6 * crf_factor) as u64;
    let dest = PathBuf::from(&es.dest_path);
    let free = dest.parent().filter(|p| p.is_dir()).and_then(|p| fs4::available_space(p).ok());
    Ok(ExportEstimate {
        duration_us: c.expected_us,
        width: c.width,
        height: c.height,
        estimated_bytes: bytes,
        free_bytes: free,
        dest_exists: !es.dest_path.is_empty() && dest.exists(),
        encoder_note: c.notes.first().cloned(),
    })
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct CutReportPart {
    order: usize,
    file: String,
    source_duration_us: i64,
    kept_from_us: i64,
    kept_to_us: i64,
    trimmed_start_us: i64,
    trimmed_end_us: i64,
    output_start_us: i64,
    output_end_us: i64,
}

pub fn start_export(app: &AppHandle, state: &AppState, project_id: &str, es: compile::ExportSettings) -> AppResult<String> {
    let (snap, assets, map, audio_idx) = export_inputs(state, project_id)?;
    let st = {
        let s = db::get_settings(&*state.conn()?)?;
        (
            tools::status(s.tools.ffmpeg_path.as_deref(), s.tools.ffprobe_path.as_deref()),
            s.export.validate_full_decode,
        )
    };
    let (status, full_decode) = st;
    let tools = tools_for(state)?;
    let dest = PathBuf::from(&es.dest_path);
    // Recordings, music and video clip files are inputs: the output may never alias one.
    let mut sources: Vec<PathBuf> = assets.iter().map(|a| PathBuf::from(&a.path)).collect();
    sources.extend(snap.timeline.music.iter().map(|m| PathBuf::from(&m.path)));
    sources.extend(
        snap.timeline
            .overlays
            .iter()
            .filter_map(|o| o.clip.as_ref())
            .map(|c| PathBuf::from(&c.path)),
    );
    export::check_destination(&dest, &sources, es.overwrite)?;
    let compiled = compile::compile(
        &snap.timeline,
        &snap.layout,
        &map,
        audio_idx,
        &es,
        status.has_videotoolbox,
        status.has_hevc_videotoolbox,
    )?;
    // Disk space preflight (estimate × 1.2).
    if let Some(parent) = dest.parent()
        && let Ok(free) = fs4::available_space(parent)
    {
        let est = estimate(state, project_id, &es).map(|e| e.estimated_bytes).unwrap_or(0);
        if free < est + est / 5 {
            return Err(AppError::DiskFull(format!(
                "Not enough free space: about {:.1} GB needed, {:.1} GB free",
                est as f64 * 1.2 / 1e9,
                free as f64 / 1e9
            )));
        }
    }
    let ctx = state::start_job(app, state, Some(project_id), "export")?;
    let job_id = ctx.id();
    let filter_path = state.cache_dir.join("renders").join(format!("{job_id}.filtergraph"));
    let measure_path = state.cache_dir.join("renders").join(format!("{job_id}.loudness.filtergraph"));
    std::fs::write(&filter_path, &compiled.filter)?;
    // Chapters are timed on the whole edited lecture; an In→Out export would shift them.
    let chapters_path = state.cache_dir.join("renders").join(format!("{job_id}.chapters.txt"));
    let chapter_list = if es.embed_chapters && es.range == "all" {
        let set = chapter_set(&snap, &assets);
        if set.chapters.is_empty() {
            None
        } else {
            std::fs::write(&chapters_path, timeline::chapters::ffmetadata(&set))?;
            Some(set.chapters)
        }
    } else {
        None
    };
    let embed = chapter_list.is_some();
    // Soft captions follow the edited timeline; like chapters they need the whole lecture.
    let captions_path = state.cache_dir.join("renders").join(format!("{job_id}.captions.srt"));
    let caption_lang = if es.embed_captions && es.range == "all" {
        let srt = crate::speech::caption_text(state, project_id, "srt", &Default::default())?;
        std::fs::write(&captions_path, srt)?;
        let langs: Vec<String> = db::list_transcripts(&*state.conn()?, project_id)?
            .into_iter()
            .map(|t| t.language)
            .collect();
        Some(match langs.first().map(String::as_str) {
            Some("en") if langs.iter().all(|l| l == "en") => "eng",
            Some("hi") if langs.iter().all(|l| l == "hi") => "hin",
            _ => "und",
        })
    } else {
        None
    };
    let app2 = app.clone();
    let pid = project_id.to_string();
    let lock = state.render_lock.clone();
    tauri::async_runtime::spawn(async move {
        let _g = lock.lock().await;
        let st = app2.state::<AppState>();
        let mut cancel = ctx.cancel.clone();
        let tmp = export::temp_path_for(&dest);
        let fps = compiled.fps_num as f64 / compiled.fps_den.max(1) as f64;
        let result: AppResult<Option<String>> = async {
            // Progress bands: [loudness measure] → render → validate → [loudness check].
            let (m_band, r_end, v_end) = if compiled.loudness.is_some() {
                (0.10, 0.85, 0.96)
            } else {
                (0.0, 0.85, 1.0)
            };
            let mut source_loudness = None;
            if let Some(l) = &compiled.loudness {
                ctx.progress(&st, "Measuring loudness", Some(0.0));
                let pm = |p: f64| ctx.progress(&st, "Measuring loudness", Some(p * m_band));
                let m = export::measure_loudness(&tools, l, &measure_path, compiled.expected_us, &pm, &mut cancel).await?;
                std::fs::write(&filter_path, compiled.filter_with(m.as_ref()))?;
                source_loudness = Some(m);
            }
            ctx.progress(&st, "Rendering", Some(m_band));
            let p1 = |p: f64| ctx.progress(&st, "Rendering", Some(m_band + p * (r_end - m_band)));
            let embeds = export::Embeds {
                chapters: embed.then_some(chapters_path.as_path()),
                captions: caption_lang.map(|l| (captions_path.as_path(), l)),
            };
            export::render_with(&tools, &compiled, &filter_path, embeds, &tmp, &p1, &mut cancel).await?;
            ctx.progress(&st, "validating", Some(r_end));
            let p2 = |p: f64| ctx.progress(&st, "validating", Some(r_end + p * (v_end - r_end)));
            let mut val = match export::validate(&tools, &tmp, compiled.expected_us, fps, full_decode, &p2, &mut cancel).await {
                Ok(v) => v,
                Err(e) => {
                    let _ = tokio::fs::remove_file(&tmp).await;
                    return Err(e);
                }
            };
            if let (Some(l), Some(src), true) = (&compiled.loudness, source_loudness, val.ok) {
                ctx.progress(&st, "Checking loudness", Some(v_end));
                let p3 = |p: f64| ctx.progress(&st, "Checking loudness", Some(v_end + p * (1.0 - v_end)));
                let out = match export::measure_file_loudness(&tools, &tmp, &l.target, compiled.expected_us, &p3, &mut cancel).await {
                    Ok(o) => o,
                    Err(e) => {
                        let _ = tokio::fs::remove_file(&tmp).await;
                        return Err(e);
                    }
                };
                let rep = crate::render::loudness::report(l.target, src, out);
                if let Some(tp) = rep.output_tp.filter(|tp| *tp > 0.0) {
                    val.problems.push(format!("Output audio clips (true peak {tp:+.1} dBTP)"));
                    val.ok = false;
                }
                val.loudness = Some(rep);
            }
            if !val.ok {
                let _ = tokio::fs::remove_file(&tmp).await;
                return Err(AppError::ToolFailed(format!(
                    "Export failed validation: {}",
                    val.problems.join("; ")
                )));
            }
            if dest.exists() && !es.overwrite {
                let _ = tokio::fs::remove_file(&tmp).await;
                return Err(AppError::Invalid("Destination appeared during export; not overwritten".into()));
            }
            tokio::fs::rename(&tmp, &dest).await?;
            let report_path = if es.write_report {
                let parts: Vec<CutReportPart> = snap
                    .timeline
                    .parts
                    .iter()
                    .zip(&snap.layout.parts)
                    .enumerate()
                    .map(|(i, (p, l))| CutReportPart {
                        order: i + 1,
                        file: map.get(&p.asset_id).map(|a| a.path.display().to_string()).unwrap_or_default(),
                        source_duration_us: p.asset_duration_us,
                        kept_from_us: p.source_in_us,
                        kept_to_us: p.source_out_us,
                        trimmed_start_us: p.source_in_us,
                        trimmed_end_us: p.asset_duration_us - p.source_out_us,
                        output_start_us: l.out_start_us,
                        output_end_us: l.out_end_us,
                    })
                    .collect();
                let report = serde_json::json!({
                    "app": "AI Video Studio", "build": env!("CARGO_PKG_VERSION"),
                    "exportedAt": db::now(), "output": dest.display().to_string(),
                    "projectRevision": snap.seq,
                    "sourceDurationUs": snap.timeline.parts.iter().map(|p| p.asset_duration_us).sum::<i64>(),
                    "outputDurationUs": compiled.expected_us,
                    "parts": parts, "joins": snap.layout.joins, "fadeIn": snap.layout.fade_in, "fadeOut": snap.layout.fade_out,
                    "overlays": snap.timeline.overlays.len(), "settings": es, "validation": val, "notes": compiled.notes,
                    "chapters": chapter_list,
                });
                let rp = dest.with_extension("cutreport.json");
                tokio::fs::write(&rp, serde_json::to_vec_pretty(&report)?).await?;
                Some(rp.display().to_string())
            } else {
                None
            };
            let c = st.conn()?;
            db::insert_artifact(
                &c,
                &ctx.id(),
                &pid,
                snap.seq,
                &dest.display().to_string(),
                compiled.expected_us,
                &serde_json::to_value(&val)?,
                report_path.as_deref(),
            )?;
            Ok(Some(dest.display().to_string()))
        }
        .await;
        let _ = std::fs::remove_file(&filter_path);
        let _ = std::fs::remove_file(&measure_path);
        let _ = std::fs::remove_file(&chapters_path);
        let _ = std::fs::remove_file(&captions_path);
        state::finish_job(&st, &ctx, &result);
    });
    Ok(job_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::probe::MediaInfo;

    const D: i64 = 60_000_000;

    fn setup() -> (tempfile::TempDir, AppState, String) {
        let dir = tempfile::tempdir().unwrap();
        let st = AppState::new(dir.path().to_path_buf()).unwrap();
        let p = create_project(&st, "Lecture").unwrap().id;
        let info = MediaInfo {
            container: "mov".into(),
            duration_us: D,
            video_codec: "h264".into(),
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            variable_frame_rate: false,
            pix_fmt: None,
            keyframe_interval_us: None,
            audio: vec![],
            chapters: vec![],
            size_bytes: 1,
            preview_native: true,
        };
        let asset = AssetRow {
            id: "A".into(),
            project_id: p.clone(),
            path: "/nonexistent/12.1.mp4".into(),
            display_name: "12.1.mp4".into(),
            size_bytes: 1,
            duration_us: D,
            info,
            part_order: 0,
            order_source: "user".into(),
            analysis: None,
            analysis_status: "done".into(),
            filmstrip: None,
            waveform_path: None,
            preview_path: None,
            missing: true,
        };
        db::insert_asset(&st.conn().unwrap(), &asset, "t").unwrap();
        let part = Part {
            id: "pa".into(),
            asset_id: "A".into(),
            source_in_us: 0,
            source_out_us: D,
            asset_duration_us: D,
            speed: 1.0,
            volume: 1.0,
        };
        let join = Join {
            kind: JoinKind::Cut,
            duration_us: 0,
        };
        apply_edit(&st, &p, 0, Op::AddParts { parts: vec![part], join }).unwrap();
        (dir, st, p)
    }

    fn sugg(id: &str, kind: &str, s: i64, e: i64) -> Suggestion {
        Suggestion {
            id: id.into(),
            asset_id: "A".into(),
            kind: kind.into(),
            start_us: s,
            end_us: e,
            reason: "test".into(),
            evidence: serde_json::json!({}),
            needs_review: kind == "silent_gap",
            status: "pending".into(),
            created_at: db::now(),
        }
    }

    #[test]
    fn protected_ranges_win_over_suggestions() {
        let (_d, st, p) = setup();
        let items = [
            sugg("start", "trim_start", 0, 2_000_000),
            sugg("end", "trim_end", 58_000_000, D),
            sugg("gap", "silent_gap", 20_000_000, 25_000_000),
        ];
        db::replace_suggestions(&st.conn().unwrap(), &p, "A", &items, "v").unwrap();
        // Protect output 21–22 s (inside the gap) and 1–1.5 s (inside the start trim).
        protect_output_range(&st, &p, 21_000_000, 22_000_000, "silent coding").unwrap();
        let prots = protect_output_range(&st, &p, 1_000_000, 1_500_000, "intro slide").unwrap();
        assert_eq!(prots.len(), 2);

        let seq = snapshot(&st, &p).unwrap().seq;
        let e = resolve_suggestion(&st, &p, "gap", true, seq).unwrap_err();
        assert!(e.to_string().contains("protected"), "{e}");
        // Bulk approval skips the protected start trim but applies the end trim.
        let (snap, list) = approve_all_safe(&st, &p, seq).unwrap();
        let status = |id: &str| list.iter().find(|s| s.id == id).unwrap().status.clone();
        assert_eq!(status("start"), "pending");
        assert_eq!(status("end"), "approved");
        assert_eq!(snap.timeline.parts[0].source_in_us, 0, "protected start kept");
        assert_eq!(snap.timeline.parts[0].source_out_us, 58_000_000);
        // Keeping (rejecting) is always allowed.
        resolve_suggestion(&st, &p, "gap", false, snap.seq).unwrap();
        // Removing the protection makes the start trim approvable again; undo does not bring protections back.
        let id = prots.iter().find(|x| x.reason == "intro slide").unwrap().id.clone();
        assert_eq!(remove_protection(&st, &p, &id).unwrap().len(), 1);
        let seq = snapshot(&st, &p).unwrap().seq;
        let (snap, _) = resolve_suggestion(&st, &p, "start", true, seq).unwrap();
        assert_eq!(snap.timeline.parts[0].source_in_us, 2_000_000);
        undo(&st, &p).unwrap();
        assert_eq!(db::list_protections(&st.conn().unwrap(), &p).unwrap().len(), 1);
        // Suggestions of another project are not reachable.
        let other = create_project(&st, "Other").unwrap().id;
        assert!(resolve_suggestion(&st, &other, "end", false, 0).is_err());
        // Validation of inputs.
        assert!(protect_output_range(&st, &p, 0, 50_000, "x").is_err());
        assert!(protect_output_range(&st, &p, 0, 1_000_000, "  ").is_err());
        assert!(protect_output_range(&st, &p, 10 * D, 11 * D, "x").is_err());
    }

    #[test]
    fn approve_many_is_one_undoable_revision_and_skips_protected() {
        let (_d, st, p) = setup();
        let items = [
            sugg("start", "trim_start", 0, 2_000_000),
            sugg("end", "trim_end", 58_000_000, D),
            sugg("gap1", "silent_gap", 20_000_000, 25_000_000),
            sugg("gap2", "silent_gap", 40_000_000, 45_000_000),
        ];
        db::replace_suggestions(&st.conn().unwrap(), &p, "A", &items, "v").unwrap();
        // Output 41 s = source 41 s (nothing applied yet): protects gap2.
        protect_output_range(&st, &p, 41_000_000, 42_000_000, "whiteboard").unwrap();
        let before = snapshot(&st, &p).unwrap();
        let ids: Vec<String> = ["start", "end", "gap1", "gap2"].iter().map(|s| s.to_string()).collect();
        assert!(matches!(approve_many(&st, &p, &ids, before.seq + 7), Err(AppError::StaleRevision)));
        let r = approve_many(&st, &p, &ids, before.seq).unwrap();
        assert_eq!(r.applied, 3, "{:?}", r.skipped);
        assert_eq!(r.skipped.len(), 1);
        assert!(r.skipped[0].contains("protected"));
        assert_eq!(r.snapshot.seq, before.seq + 1, "one revision");
        let status = |id: &str| r.suggestions.iter().find(|s| s.id == id).unwrap().status.clone();
        assert_eq!((status("gap1").as_str(), status("gap2").as_str()), ("approved", "pending"));
        // Edited lecture: 2 s trimmed at the start, the tail trimmed, gap1 cut or sped up.
        assert!(r.snapshot.layout.total_us < 56_000_000 - 1_000_000);
        // One undo restores the whole timeline.
        let u = undo(&st, &p).unwrap();
        assert_eq!(u.timeline, before.timeline);
    }
}
