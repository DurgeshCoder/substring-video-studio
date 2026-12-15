//! Speech services: local transcription jobs, review-only speech-edit suggestions
//! (fillers, repeats, retakes), word-level cuts and caption files.
//!
//! Transcripts are untrusted data: they are displayed and matched against, never
//! executed or sent anywhere by this module.

use crate::db::{self, Suggestion};
use crate::error::{AppError, AppResult};
use crate::policy;
use crate::render::export;
use crate::service::{self, Snapshot, tools_for};
use crate::state::{self, AppState, JobCtx};
use crate::timeline::{self, MIN_PART_US, Op, Timeline, Us};
use crate::transcribe::captions::{self, CueStyle};
use crate::transcribe::whisper::{self, EngineStatus};
use crate::transcribe::{Transcript, detect};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

/// Bump when the speech-edit detectors change.
pub const DETECT_VERSION: &str = "speech-1.0";
const MAX_CORRECTION_CHARS: usize = 64;

pub fn models_dir(state: &AppState) -> PathBuf {
    state.data_dir.join("models")
}

pub fn engine_status(state: &AppState) -> AppResult<EngineStatus> {
    let s = db::get_settings(&*state.conn()?)?;
    let dir = models_dir(state);
    let _ = std::fs::create_dir_all(&dir);
    Ok(whisper::status(&s.transcription, &dir))
}

// ---------------- transcription job ----------------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct TranscriptReady {
    project_id: String,
    asset_id: String,
}

/// Transcribes the given parts one after another (one heavy worker at a time,
/// shared with analysis). Cached transcripts are reused unless `force`.
pub fn start_transcription(app: &AppHandle, state: &AppState, project_id: &str, asset_ids: Vec<String>, force: bool) -> AppResult<String> {
    let st = engine_status(state)?;
    if !st.ok {
        return Err(AppError::ToolMissing(st.message));
    }
    {
        let c = state.conn()?;
        for a in &asset_ids {
            if db::get_asset(&c, a)?.project_id != project_id {
                return Err(AppError::NotFound("Part not in this project".into()));
            }
        }
    }
    let ctx = state::start_job(app, state, Some(project_id), "transcription")?;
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
            let app3 = app2.clone();
            let ctx2 = ctx.clone();
            let (pid2, aid2) = (pid.clone(), aid.clone());
            let r = tauri::async_runtime::spawn_blocking(move || {
                let st = app3.state::<AppState>();
                transcribe_asset(&st, &pid2, &aid2, force, &ctx2, i, n)
            })
            .await
            .unwrap_or_else(|e| Err(AppError::ToolFailed(e.to_string())));
            match r {
                Ok(()) => {
                    let _ = app2.emit(
                        "transcript_ready",
                        TranscriptReady {
                            project_id: pid.clone(),
                            asset_id: aid.clone(),
                        },
                    );
                }
                Err(e) => {
                    result = Err(e);
                    break;
                }
            }
        }
        state::finish_job(&st, &ctx, &result);
    });
    Ok(id)
}

pub(crate) fn transcribe_asset(
    state: &AppState,
    project_id: &str,
    asset_id: &str,
    force: bool,
    ctx: &JobCtx,
    i: usize,
    n: usize,
) -> AppResult<()> {
    let (asset, settings, existing) = {
        let c = state.conn()?;
        (
            db::get_asset(&c, asset_id)?,
            db::get_settings(&c)?,
            db::get_transcript(&c, asset_id)?,
        )
    };
    if asset.missing {
        return Err(AppError::NotFound(format!("Media missing: {}", asset.path)));
    }
    let track = asset
        .info
        .audio
        .get(settings.trim.teaching_audio_index.min(asset.info.audio.len().saturating_sub(1)))
        .ok_or_else(|| AppError::UnsupportedMedia(format!("{} has no audio track to transcribe", asset.display_name)))?;
    let ts = &settings.transcription;
    let dir = models_dir(state);
    let engine =
        whisper::resolve_engine(ts.whisper_path.as_deref()).ok_or_else(|| AppError::ToolMissing("whisper-cli not found".into()))?;
    let model = whisper::choose_model(ts, &dir).ok_or_else(|| AppError::ToolMissing("No speech model found".into()))?;
    let key = whisper::config_key(asset_id, asset.size_bytes, track.audio_index, &model, ts);
    if !force && existing.as_ref().is_some_and(|t| t.config_key == key) {
        return Ok(());
    }
    let tools = tools_for(state)?;
    let threshold = asset
        .analysis
        .as_ref()
        .and_then(|a| a.levels.as_ref())
        .filter(|l| l.reliable)
        .map(|l| l.threshold_db);
    let job = whisper::Job {
        tools: &tools,
        engine: &engine,
        model: &model,
        settings: ts,
        source: Path::new(&asset.path),
        audio_index: track.audio_index,
        asset_id,
        size_bytes: asset.size_bytes,
        work_dir: &state.cache_dir.join("stt"),
        threshold_db: threshold,
    };
    let name = asset.display_name.clone();
    let progress = |stage: &str, f: f64| ctx.progress(state, &format!("{name}: {stage}"), Some((i as f64 + f.clamp(0.0, 1.0)) / n as f64));
    let cancel = || ctx.cancelled();
    let t = whisper::run(&job, &progress, &cancel)?;
    let c = state.conn()?;
    db::save_transcript(&c, project_id, &t)?;
    detect_and_store(&c, project_id, &t, &ts.filler_words)
}

// ---------------- speech-edit suggestions ----------------

pub fn evidence_ids(s: &Suggestion) -> Vec<String> {
    s.evidence
        .get("wordIds")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

/// Runs the detectors and replaces the pending speech suggestions of this part.
/// Cuts the creator already approved or rejected are not proposed again.
pub fn detect_and_store(c: &rusqlite::Connection, project_id: &str, t: &Transcript, filler_words: &[String]) -> AppResult<()> {
    let resolved: HashSet<(String, Vec<String>)> = db::list_suggestions(c, project_id)?
        .into_iter()
        .filter(|s| s.asset_id == t.asset_id && db::SPEECH_KINDS.contains(&s.kind.as_str()) && s.status != "pending")
        .map(|s| (s.kind.clone(), evidence_ids(&s)))
        .collect();
    let mut cuts = detect::fillers(t, filler_words);
    cuts.extend(detect::repeats(t, filler_words));
    cuts.extend(detect::retakes(t));
    let items: Vec<Suggestion> = cuts
        .into_iter()
        .filter(|cut| !resolved.contains(&(cut.kind.to_string(), cut.word_ids.clone())))
        .map(|cut| Suggestion {
            id: uuid::Uuid::new_v4().to_string(),
            asset_id: t.asset_id.clone(),
            kind: cut.kind.into(),
            start_us: cut.start_us,
            end_us: cut.end_us,
            reason: cut.reason,
            evidence: serde_json::json!({
                "wordIds": cut.word_ids,
                "removedText": cut.removed_text,
                "keptText": cut.kept_text,
                "wordTiming": t.word_timing,
                "version": DETECT_VERSION,
            }),
            // Transcript-based edits are never auto-applied (uncalibrated): always review.
            needs_review: true,
            status: "pending".into(),
            created_at: db::now(),
        })
        .collect();
    db::replace_suggestions_of(c, project_id, &t.asset_id, db::SPEECH_KINDS, &items, DETECT_VERSION)
}

/// The RemoveRange op that cuts source range [start, end) of `asset_id`.
/// Refuses ranges that span parts, sped-up parts, and cuts whose minimum-length
/// rounding would also remove a word that was not selected.
pub fn cut_op(t: &Timeline, asset_id: &str, start: Us, end: Us, transcript: Option<&Transcript>, cut_ids: &[String]) -> AppResult<Op> {
    let p = t
        .parts
        .iter()
        .find(|p| p.asset_id == asset_id && p.source_in_us <= start && end <= p.source_out_us)
        .or_else(|| {
            // Mid-pause cut points may extend slightly past an already trimmed edge.
            t.parts.iter().find(|p| {
                p.asset_id == asset_id && start.max(p.source_in_us) < end.min(p.source_out_us) && {
                    let inside = end.min(p.source_out_us) - start.max(p.source_in_us);
                    inside * 10 >= (end - start) * 9
                }
            })
        })
        .ok_or_else(|| AppError::InvalidRange("These words are no longer on the timeline, or they span two parts".into()))?;
    if (p.speed - 1.0).abs() > f64::EPSILON {
        return Err(AppError::InvalidRange(
            "These words are inside a sped-up range; reset its speed first".into(),
        ));
    }
    let (a, b) = (start.max(p.source_in_us), end.min(p.source_out_us));
    // RemoveRange folds a left/right remainder shorter than MIN_PART_US into the cut.
    let mut removed = vec![(a, b)];
    if a - p.source_in_us > 0 && a - p.source_in_us < MIN_PART_US {
        removed.push((p.source_in_us, a));
    }
    if p.source_out_us - b > 0 && p.source_out_us - b < MIN_PART_US {
        removed.push((b, p.source_out_us));
    }
    if let Some(tr) = transcript {
        let keep: HashSet<&str> = cut_ids.iter().map(String::as_str).collect();
        for w in tr.words.iter().filter(|w| !w.unsupported && !keep.contains(w.id.as_str())) {
            let mid = (w.start_us + w.end_us) / 2;
            if removed.iter().any(|(s, e)| *s <= mid && mid < *e) {
                return Err(AppError::InvalidRange(format!(
                    "Cutting here would also remove \"{}\". Adjust the selection or the part first.",
                    w.shown()
                )));
            }
        }
    }
    Ok(Op::RemoveRange {
        part_id: p.id.clone(),
        start_us: a,
        end_us: b,
        new_part_id: uuid::Uuid::new_v4().to_string(),
    })
}

/// Op for approving a filler/repeat/retake suggestion.
pub fn suggestion_op(c: &rusqlite::Connection, t: &Timeline, s: &Suggestion) -> AppResult<Op> {
    let tr = db::get_transcript(c, &s.asset_id)?;
    let ids = evidence_ids(s);
    let op = cut_op(t, &s.asset_id, s.start_us, s.end_us, tr.as_ref(), &ids)?;
    let text = s.evidence.get("removedText").and_then(|v| v.as_str()).unwrap_or("");
    Ok(Op::Batch {
        ops: vec![op],
        label: format!("Cut {}: \"{}\"", s.kind, short(text)),
    })
}

fn short(text: &str) -> String {
    let mut out: String = text.chars().take(40).collect();
    if text.chars().count() > 40 {
        out.push('…');
    }
    out
}

// ---------------- transcript editing ----------------

pub fn transcripts(state: &AppState, project_id: &str) -> AppResult<Vec<Transcript>> {
    db::list_transcripts(&*state.conn()?, project_id)
}

fn owned_transcript(c: &rusqlite::Connection, project_id: &str, asset_id: &str) -> AppResult<Transcript> {
    if db::get_asset(c, asset_id)?.project_id != project_id {
        return Err(AppError::NotFound("Part not in this project".into()));
    }
    db::get_transcript(c, asset_id)?.ok_or_else(|| AppError::NotFound("This part has no transcript yet".into()))
}

/// Sanitises a word correction: printable text, at most 64 characters. Empty restores the original.
pub fn clean_correction(text: &str) -> AppResult<Option<String>> {
    let t = text.trim();
    if t.chars().any(char::is_control) {
        return Err(AppError::Invalid("Corrections cannot contain control characters".into()));
    }
    if t.chars().count() > MAX_CORRECTION_CHARS {
        return Err(AppError::Invalid(format!(
            "Corrections are at most {MAX_CORRECTION_CHARS} characters"
        )));
    }
    Ok((!t.is_empty()).then(|| t.split_whitespace().collect::<Vec<_>>().join(" ")))
}

/// Corrects one word's text (timing unchanged) and refreshes speech suggestions.
pub fn correct_word(state: &AppState, project_id: &str, asset_id: &str, word_id: &str, text: &str) -> AppResult<Transcript> {
    let c = state.conn()?;
    let mut t = owned_transcript(&c, project_id, asset_id)?;
    let fix = clean_correction(text)?;
    let w = t
        .words
        .iter_mut()
        .find(|w| w.id == word_id)
        .ok_or_else(|| AppError::NotFound("Word not found".into()))?;
    w.corrected = fix.filter(|f| *f != w.text.trim());
    db::save_transcript(&c, project_id, &t)?;
    let fillers = db::get_settings(&c)?.transcription.filler_words;
    detect_and_store(&c, project_id, &t, &fillers)?;
    Ok(t)
}

/// Cuts the selected contiguous words from the timeline (one undoable revision).
pub fn cut_words(state: &AppState, project_id: &str, asset_id: &str, word_ids: &[String], expected_seq: i64) -> AppResult<Snapshot> {
    {
        let c = state.conn()?;
        let t = owned_transcript(&c, project_id, asset_id)?;
        let (s, e, text) =
            detect::word_range(&t, word_ids).ok_or_else(|| AppError::Invalid("Select one run of neighbouring words".into()))?;
        if let Some(p) = policy::overlapping(&db::list_protections(&c, project_id)?, asset_id, s, e) {
            return Err(AppError::Invalid(format!(
                "These words are inside a protected range ({})",
                p.reason
            )));
        }
        let h = db::head(&c, project_id)?;
        if h.seq != expected_seq {
            return Err(AppError::StaleRevision);
        }
        let op = Op::Batch {
            ops: vec![cut_op(&h.timeline, asset_id, s, e, Some(&t), word_ids)?],
            label: format!("Cut words: \"{}\"", short(&text)),
        };
        let next = timeline::apply(&h.timeline, &op)?;
        db::commit(&c, project_id, h.seq, &next, &op, "user")?;
    }
    service::snapshot(state, project_id)
}

// ---------------- captions ----------------

/// Caption cues on the current edited timeline.
pub fn cues(state: &AppState, project_id: &str, style: &CueStyle) -> AppResult<Vec<captions::Cue>> {
    let snap = service::snapshot(state, project_id)?;
    let ts = transcripts(state, project_id)?;
    let map: HashMap<String, &Transcript> = ts.iter().map(|t| (t.asset_id.clone(), t)).collect();
    Ok(captions::build_cues(&captions::timeline_words(&snap.layout, &map), style))
}

/// Caption text in `format` ("srt" | "vtt").
pub fn caption_text(state: &AppState, project_id: &str, format: &str, style: &CueStyle) -> AppResult<String> {
    let cues = cues(state, project_id, style)?;
    if cues.is_empty() {
        return Err(AppError::Invalid("No transcribed speech on the timeline yet".into()));
    }
    match format {
        "srt" => Ok(captions::to_srt(&cues)),
        "vtt" => Ok(captions::to_vtt(&cues, style.per_word)),
        _ => Err(AppError::Invalid("Caption format must be srt or vtt".into())),
    }
}

/// Writes a caption file next to the user's chosen path; never over a source or without consent.
pub fn export_captions(
    state: &AppState,
    project_id: &str,
    dest: &str,
    format: &str,
    style: &CueStyle,
    overwrite: bool,
) -> AppResult<String> {
    let dest = PathBuf::from(dest);
    let ext = dest.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext != format {
        return Err(AppError::Invalid(format!("The file name must end in .{format}")));
    }
    let sources: Vec<PathBuf> = db::list_assets(&*state.conn()?, project_id)?
        .iter()
        .map(|a| PathBuf::from(&a.path))
        .collect();
    export::check_destination(&dest, &sources, overwrite)?;
    let text = caption_text(state, project_id, format, style)?;
    let tmp = dest.with_extension(format!("{format}.part"));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &dest)?;
    Ok(dest.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::Part;
    use crate::transcribe::{RawWord, assemble};

    fn transcript(asset: &str, words: &[(&str, Us, Us)]) -> Transcript {
        let raw = words
            .iter()
            .map(|(w, s, e)| RawWord {
                start_us: *s,
                end_us: *e,
                text: w.to_string(),
                p: 0.9,
            })
            .collect();
        let (words, segments, _) = assemble(raw, &[], None);
        Transcript {
            asset_id: asset.into(),
            words,
            segments,
            ..Default::default()
        }
    }

    fn tl(parts: &[(Us, Us)]) -> Timeline {
        Timeline {
            parts: parts
                .iter()
                .enumerate()
                .map(|(i, (a, b))| Part {
                    id: format!("p{i}"),
                    asset_id: "A".into(),
                    source_in_us: *a,
                    source_out_us: *b,
                    asset_duration_us: 60_000_000,
                    speed: 1.0,
                    volume: 1.0,
                })
                .collect(),
            joins: vec![
                crate::timeline::Join {
                    kind: crate::timeline::JoinKind::Cut,
                    duration_us: 0
                };
                parts.len().saturating_sub(1)
            ],
            ..Default::default()
        }
    }

    #[test]
    fn cut_op_targets_the_containing_part() {
        let t = tl(&[(0, 10_000_000), (12_000_000, 30_000_000)]);
        match cut_op(&t, "A", 15_000_000, 15_300_000, None, &[]).unwrap() {
            Op::RemoveRange {
                part_id, start_us, end_us, ..
            } => assert_eq!((part_id.as_str(), start_us, end_us), ("p1", 15_000_000, 15_300_000)),
            o => panic!("{o:?}"),
        }
        assert!(cut_op(&t, "A", 9_000_000, 13_000_000, None, &[]).is_err(), "spans two parts");
        assert!(cut_op(&t, "B", 1_000_000, 2_000_000, None, &[]).is_err());
    }

    #[test]
    fn cut_op_refuses_to_fold_away_an_unselected_word() {
        // Part starts at 1.0 s; "so" at 1.00–1.10 s, then "uh" 1.15–1.40 s is cut.
        let t = tl(&[(1_000_000, 20_000_000)]);
        let tr = transcript(
            "A",
            &[
                ("so", 1_000_000, 1_100_000),
                ("uh", 1_150_000, 1_400_000),
                ("we", 2_000_000, 2_300_000),
            ],
        );
        let uh = vec![tr.words[1].id.clone()];
        let err = cut_op(&t, "A", 1_125_000, 1_700_000, Some(&tr), &uh).unwrap_err();
        assert!(err.to_string().contains("\"so\""), "{err}");
        // Selecting both words is fine.
        let both = vec![tr.words[0].id.clone(), tr.words[1].id.clone()];
        assert!(cut_op(&t, "A", 1_000_000, 1_700_000, Some(&tr), &both).is_ok());
    }

    #[test]
    fn corrections_are_sanitised() {
        assert_eq!(clean_correction("  Spring   Boot ").unwrap().as_deref(), Some("Spring Boot"));
        assert_eq!(clean_correction("   ").unwrap(), None);
        assert!(clean_correction("a\u{0007}b").is_err());
        assert!(clean_correction(&"x".repeat(65)).is_err());
    }
}
