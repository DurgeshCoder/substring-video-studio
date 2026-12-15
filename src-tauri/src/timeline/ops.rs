//! Validated edit operations. Every operation produces a new immutable
//! timeline; invalid operations are rejected without side effects.

use super::model::*;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Op {
    AddParts {
        parts: Vec<Part>,
        join: Join,
    },
    SetTrim {
        part_id: String,
        source_in_us: Us,
        source_out_us: Us,
    },
    SetJoin {
        index: usize,
        kind: JoinKind,
        duration_us: Us,
    },
    SetAllJoins {
        kind: JoinKind,
        duration_us: Us,
    },
    SetFades {
        fade_in_us: Us,
        fade_out_us: Us,
    },
    SetJoinPause {
        pause_us: Us,
    },
    SplitPart {
        part_id: String,
        at_source_us: Us,
        new_part_id: String,
    },
    DeletePart {
        part_id: String,
    },
    /// Remove source range [start, end) from inside a part (approved silent gap).
    /// The part is split around it with a cut join; `new_part_id` names the right piece.
    RemoveRange {
        part_id: String,
        start_us: Us,
        end_us: Us,
        new_part_id: String,
    },
    /// Play source range [start, end) of a part faster: it becomes its own part
    /// with `speed`, joined to its neighbours by cuts.
    SpeedRange {
        part_id: String,
        start_us: Us,
        end_us: Us,
        speed: f64,
        mid_part_id: String,
        right_part_id: String,
    },
    ReorderParts {
        part_ids: Vec<String>,
    },
    /// Play a whole part faster (1 = normal).
    SetPartSpeed {
        part_id: String,
        speed: f64,
    },
    /// Audio gain of a part (0 = mute, 1 = as recorded, 2 = +6 dB).
    SetPartVolume {
        part_id: String,
        volume: f64,
    },
    /// Copy a part and put the copy right after it (cut join).
    DuplicatePart {
        part_id: String,
        new_part_id: String,
    },
    /// Overlay track names / hidden / locked.
    SetTracks {
        tracks: Vec<OverlayTrack>,
    },
    /// Remove an empty overlay track; tracks above it move down.
    RemoveTrack {
        index: u32,
    },
    AddMusic {
        clip: MusicClip,
    },
    UpdateMusic {
        clip: MusicClip,
    },
    RemoveMusic {
        id: String,
    },
    AddOverlay {
        overlay: Overlay,
    },
    UpdateOverlay {
        overlay: Overlay,
    },
    RemoveOverlay {
        id: String,
    },
    /// Rename a chapter (empty title restores the generated one).
    SetChapterTitle {
        key: String,
        title: String,
    },
    /// Replace all topic chapter marks (empty list clears them).
    SetChapterMarks {
        marks: Vec<ChapterMark>,
    },
    Batch {
        ops: Vec<Op>,
        label: String,
    },
}

impl Op {
    pub fn label(&self) -> String {
        match self {
            Op::AddParts { parts, .. } => format!("Import {} part(s)", parts.len()),
            Op::SetTrim { .. } => "Trim part".into(),
            Op::SetJoin { .. } => "Change transition".into(),
            Op::SetAllJoins { .. } => "Change all transitions".into(),
            Op::SetFades { .. } => "Change lecture fades".into(),
            Op::SetJoinPause { .. } => "Change pause between parts".into(),
            Op::SplitPart { .. } => "Split part".into(),
            Op::DeletePart { .. } => "Delete part".into(),
            Op::RemoveRange { .. } => "Cut range".into(),
            Op::SpeedRange { speed, .. } => format!("Speed up silent gap {speed}×"),
            Op::ReorderParts { .. } => "Reorder parts".into(),
            Op::SetPartSpeed { speed, .. } => format!("Part speed {speed}×"),
            Op::SetPartVolume { volume, .. } => {
                if *volume == 0.0 {
                    "Mute part".into()
                } else {
                    format!("Part volume {}%", (volume * 100.0).round())
                }
            }
            Op::DuplicatePart { .. } => "Duplicate part".into(),
            Op::SetTracks { .. } => "Change tracks".into(),
            Op::RemoveTrack { .. } => "Remove track".into(),
            Op::AddMusic { clip } => format!("Add music {}", clip.name),
            Op::UpdateMusic { clip } => format!("Edit music {}", clip.name),
            Op::RemoveMusic { .. } => "Remove music".into(),
            Op::AddOverlay { overlay } => format!("Add {}", overlay.name),
            Op::UpdateOverlay { overlay } => format!("Edit {}", overlay.name),
            Op::RemoveOverlay { .. } => "Remove overlay".into(),
            Op::SetChapterTitle { .. } => "Rename chapter".into(),
            Op::SetChapterMarks { marks } => format!("Set {} topic chapter(s)", marks.len()),
            Op::Batch { label, .. } => label.clone(),
        }
    }
}

fn part_index(t: &Timeline, id: &str) -> AppResult<usize> {
    t.parts
        .iter()
        .position(|p| p.id == id)
        .ok_or_else(|| AppError::NotFound(format!("Part {id} not found")))
}

fn cut() -> Join {
    Join {
        kind: JoinKind::Cut,
        duration_us: 0,
    }
}

fn fresh_id(t: &Timeline, id: &str) -> AppResult<()> {
    if id.is_empty() || t.parts.iter().any(|q| q.id == id) {
        return Err(AppError::Invalid("Invalid new part id".into()));
    }
    Ok(())
}

/// Shortest range RemoveRange accepts: a single filler word ("uh") can be ~100 ms.
pub const MIN_CUT_US: Us = 40_000;

/// Clamps [start, end) into the part's kept range; it must be at least MIN_PART_US long.
fn range_in_part(p: &Part, start: Us, end: Us) -> AppResult<(Us, Us)> {
    range_in_part_min(p, start, end, MIN_PART_US)
}

fn range_in_part_min(p: &Part, start: Us, end: Us, min: Us) -> AppResult<(Us, Us)> {
    let a = start.max(p.source_in_us);
    let b = end.min(p.source_out_us);
    if b - a < min {
        return Err(AppError::InvalidRange("Range is not inside this part any more".into()));
    }
    Ok((a, b))
}

fn validate_part(p: &Part) -> AppResult<()> {
    if !(1.0..=MAX_PART_SPEED).contains(&p.speed) {
        return Err(AppError::InvalidRange("Part speed out of range".into()));
    }
    if !(0.0..=MAX_PART_VOLUME).contains(&p.volume) {
        return Err(AppError::InvalidRange("Part volume must be 0–200%".into()));
    }
    if p.source_in_us < 0 || p.source_out_us > p.asset_duration_us || p.source_out_us - p.source_in_us < MIN_PART_US {
        return Err(AppError::InvalidRange(format!(
            "Part range must stay inside the source and be at least {} ms long",
            MIN_PART_US / 1000
        )));
    }
    Ok(())
}

fn validate_join(kind: JoinKind, d: Us) -> AppResult<Join> {
    if !(0..=MAX_TRANSITION_US).contains(&d) {
        return Err(AppError::InvalidRange("Transition duration must be 0–2 s".into()));
    }
    Ok(Join {
        kind,
        duration_us: if kind == JoinKind::Cut { 0 } else { d },
    })
}

fn validate_overlay(o: &Overlay) -> AppResult<()> {
    let finite = [o.x, o.y, o.w, o.h, o.opacity].iter().all(|v| v.is_finite());
    if !finite || o.start_us < 0 || o.end_us <= o.start_us {
        return Err(AppError::InvalidRange("Overlay needs a positive time range".into()));
    }
    if o.w <= 0.0 || o.h <= 0.0 || o.w > 4.0 || o.h > 4.0 || !(-2.0..=2.0).contains(&o.x) || !(-2.0..=2.0).contains(&o.y) {
        return Err(AppError::InvalidRange("Overlay position/size out of bounds".into()));
    }
    if !(0.0..=1.0).contains(&o.opacity) {
        return Err(AppError::InvalidRange("Opacity must be 0–1".into()));
    }
    if o.track as usize >= MAX_TRACKS {
        return Err(AppError::InvalidRange(format!("At most {MAX_TRACKS} overlay tracks")));
    }
    let span = o.end_us - o.start_us;
    if o.anim_in.duration_us < 0 || o.anim_out.duration_us < 0 || o.anim_in.duration_us + o.anim_out.duration_us > span {
        return Err(AppError::InvalidRange(
            "Animation durations must fit inside the overlay duration".into(),
        ));
    }
    match o.kind {
        OverlayKind::Image if o.image_path.as_deref().unwrap_or("").is_empty() => {
            Err(AppError::Invalid("Image overlay needs an image file".into()))
        }
        OverlayKind::Video => validate_clip(o),
        _ if o.clip.is_some() => Err(AppError::Invalid("Only video overlays carry a clip".into())),
        _ => Ok(()),
    }
}

fn ext_of(path: &str) -> String {
    std::path::Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn validate_clip(o: &Overlay) -> AppResult<()> {
    let c = o
        .clip
        .as_ref()
        .ok_or_else(|| AppError::Invalid("Video overlay needs a video file".into()))?;
    if c.path.is_empty() || !CLIP_VIDEO_EXTS.contains(&ext_of(&c.path).as_str()) {
        return Err(AppError::Invalid("Video clips must be MP4, MOV, M4V or WebM".into()));
    }
    if c.source_in_us < 0 || c.source_in_us + (o.end_us - o.start_us) > c.media_duration_us {
        return Err(AppError::InvalidRange("Video clip must stay inside its file".into()));
    }
    if !c.volume.is_finite() || !(0.0..=MAX_PART_VOLUME).contains(&c.volume) {
        return Err(AppError::InvalidRange("Clip volume must be 0–200%".into()));
    }
    Ok(())
}

fn validate_music(m: &MusicClip) -> AppResult<()> {
    let ext = ext_of(&m.path);
    if m.track as usize >= MAX_TRACKS {
        return Err(AppError::InvalidRange(format!("At most {MAX_TRACKS} tracks")));
    }
    if m.id.is_empty() || m.id.len() > 64 || m.path.is_empty() || !MUSIC_EXTS.contains(&ext.as_str()) {
        return Err(AppError::Invalid("Music needs an audio file (mp3, m4a, wav, …)".into()));
    }
    if m.name.chars().count() > 200 {
        return Err(AppError::Invalid("Music name is too long".into()));
    }
    if m.start_us < 0 || m.source_in_us < 0 || m.duration_us < MIN_MUSIC_US || m.source_in_us + m.duration_us > m.asset_duration_us {
        return Err(AppError::InvalidRange(
            "Music range must stay inside the file and be at least 0.2 s".into(),
        ));
    }
    if !(0.0..=MAX_PART_VOLUME).contains(&m.volume) || !m.volume.is_finite() {
        return Err(AppError::InvalidRange("Music volume must be 0–200%".into()));
    }
    if !(0..=MAX_MUSIC_FADE_US).contains(&m.fade_in_us)
        || !(0..=MAX_MUSIC_FADE_US).contains(&m.fade_out_us)
        || m.fade_in_us + m.fade_out_us > m.duration_us
    {
        return Err(AppError::InvalidRange("Music fades must be 0–10 s and fit in the clip".into()));
    }
    Ok(())
}

pub fn apply(t: &Timeline, op: &Op) -> AppResult<Timeline> {
    let mut n = t.clone();
    match op {
        Op::AddParts { parts, join } => {
            let join = validate_join(join.kind, join.duration_us)?;
            for p in parts {
                validate_part(p)?;
                if n.parts.iter().any(|q| q.id == p.id) {
                    return Err(AppError::Invalid("Duplicate part id".into()));
                }
                if !n.parts.is_empty() {
                    n.joins.push(join.clone());
                }
                n.parts.push(p.clone());
            }
        }
        Op::SetTrim {
            part_id,
            source_in_us,
            source_out_us,
        } => {
            let i = part_index(&n, part_id)?;
            let p = &mut n.parts[i];
            p.source_in_us = *source_in_us;
            p.source_out_us = *source_out_us;
            validate_part(p)?;
        }
        Op::SetJoin { index, kind, duration_us } => {
            let j = validate_join(*kind, *duration_us)?;
            *n.joins.get_mut(*index).ok_or_else(|| AppError::NotFound("Join not found".into()))? = j;
        }
        Op::SetAllJoins { kind, duration_us } => {
            let j = validate_join(*kind, *duration_us)?;
            n.joins.iter_mut().for_each(|x| *x = j.clone());
        }
        Op::SetFades { fade_in_us, fade_out_us } => {
            if !(0..=MAX_FADE_US).contains(fade_in_us) || !(0..=MAX_FADE_US).contains(fade_out_us) {
                return Err(AppError::InvalidRange("Fades must be 0–5 s".into()));
            }
            n.fade_in_us = *fade_in_us;
            n.fade_out_us = *fade_out_us;
        }
        Op::SetJoinPause { pause_us } => {
            if *pause_us != 0 && !(MIN_JOIN_PAUSE_US..=MAX_JOIN_PAUSE_US).contains(pause_us) {
                return Err(AppError::InvalidRange("Pause between parts must be off or 0.3–2 s".into()));
            }
            n.join_pause_us = *pause_us;
        }
        Op::SplitPart {
            part_id,
            at_source_us,
            new_part_id,
        } => {
            let i = part_index(&n, part_id)?;
            let p = n.parts[i].clone();
            if *at_source_us - p.source_in_us < MIN_PART_US || p.source_out_us - *at_source_us < MIN_PART_US {
                return Err(AppError::InvalidRange("Split point too close to the part edge".into()));
            }
            if n.parts.iter().any(|q| &q.id == new_part_id) || new_part_id.is_empty() {
                return Err(AppError::Invalid("Invalid new part id".into()));
            }
            let right = Part {
                id: new_part_id.clone(),
                source_in_us: *at_source_us,
                ..p.clone()
            };
            n.parts[i].source_out_us = *at_source_us;
            n.parts.insert(i + 1, right);
            n.joins.insert(
                i,
                Join {
                    kind: JoinKind::Cut,
                    duration_us: 0,
                },
            );
        }
        Op::RemoveRange {
            part_id,
            start_us,
            end_us,
            new_part_id,
        } => {
            let i = part_index(&n, part_id)?;
            let (a, b) = range_in_part_min(&n.parts[i], *start_us, *end_us, MIN_CUT_US)?;
            let p = n.parts[i].clone();
            let keep_left = a - p.source_in_us >= MIN_PART_US;
            let keep_right = p.source_out_us - b >= MIN_PART_US;
            match (keep_left, keep_right) {
                (true, true) => {
                    fresh_id(&n, new_part_id)?;
                    n.parts[i].source_out_us = a;
                    n.parts.insert(
                        i + 1,
                        Part {
                            id: new_part_id.clone(),
                            source_in_us: b,
                            ..p
                        },
                    );
                    n.joins.insert(i, cut());
                }
                (false, true) => n.parts[i].source_in_us = b,
                (true, false) => n.parts[i].source_out_us = a,
                (false, false) => return Err(AppError::InvalidRange("That would remove the whole part".into())),
            }
        }
        Op::SpeedRange {
            part_id,
            start_us,
            end_us,
            speed,
            mid_part_id,
            right_part_id,
        } => {
            if !(1.0 < *speed && *speed <= MAX_PART_SPEED) {
                return Err(AppError::InvalidRange(format!(
                    "Speed must be above 1× and at most {MAX_PART_SPEED}×"
                )));
            }
            let i = part_index(&n, part_id)?;
            let (a, b) = range_in_part(&n.parts[i], *start_us, *end_us)?;
            let p = n.parts[i].clone();
            if (p.speed - 1.0).abs() > f64::EPSILON {
                return Err(AppError::Invalid("This part is already sped up".into()));
            }
            let keep_left = a - p.source_in_us >= MIN_PART_US;
            let keep_right = p.source_out_us - b >= MIN_PART_US;
            let (a, b) = (
                if keep_left { a } else { p.source_in_us },
                if keep_right { b } else { p.source_out_us },
            );
            let mut pieces = Vec::new();
            if keep_left {
                pieces.push(Part {
                    source_out_us: a,
                    ..p.clone()
                });
            }
            fresh_id(&n, mid_part_id)?;
            let mid_id = if keep_left { mid_part_id.clone() } else { p.id.clone() };
            pieces.push(Part {
                id: mid_id,
                source_in_us: a,
                source_out_us: b,
                speed: *speed,
                ..p.clone()
            });
            if keep_right {
                fresh_id(&n, right_part_id)?;
                if right_part_id == mid_part_id {
                    return Err(AppError::Invalid("Invalid new part id".into()));
                }
                pieces.push(Part {
                    id: right_part_id.clone(),
                    source_in_us: b,
                    ..p.clone()
                });
            }
            let extra = pieces.len() - 1;
            n.parts.splice(i..=i, pieces);
            for _ in 0..extra {
                n.joins.insert(i, cut());
            }
        }
        Op::DeletePart { part_id } => {
            let i = part_index(&n, part_id)?;
            if n.parts.len() == 1 {
                return Err(AppError::Invalid("A lecture needs at least one part".into()));
            }
            n.parts.remove(i);
            let ji = if i == 0 { 0 } else { i - 1 };
            if ji < n.joins.len() {
                n.joins.remove(ji);
            }
        }
        Op::ReorderParts { part_ids } => {
            if part_ids.len() != n.parts.len() {
                return Err(AppError::Invalid("Reorder must list every part exactly once".into()));
            }
            let mut out = Vec::with_capacity(part_ids.len());
            for id in part_ids {
                let p = n
                    .parts
                    .iter()
                    .find(|p| &p.id == id)
                    .ok_or_else(|| AppError::NotFound(format!("Part {id} not found")))?;
                if out.iter().any(|q: &Part| &q.id == id) {
                    return Err(AppError::Invalid("Duplicate part in reorder".into()));
                }
                out.push(p.clone());
            }
            n.parts = out;
        }
        Op::SetPartSpeed { part_id, speed } => {
            let i = part_index(&n, part_id)?;
            n.parts[i].speed = *speed;
            validate_part(&n.parts[i])?;
        }
        Op::SetPartVolume { part_id, volume } => {
            let i = part_index(&n, part_id)?;
            n.parts[i].volume = *volume;
            validate_part(&n.parts[i])?;
        }
        Op::DuplicatePart { part_id, new_part_id } => {
            let i = part_index(&n, part_id)?;
            fresh_id(&n, new_part_id)?;
            let copy = Part {
                id: new_part_id.clone(),
                ..n.parts[i].clone()
            };
            n.parts.insert(i + 1, copy);
            n.joins.insert(i, cut());
        }
        Op::SetTracks { tracks } => {
            if tracks.len() > MAX_TRACKS {
                return Err(AppError::Invalid(format!("At most {MAX_TRACKS} overlay tracks")));
            }
            let mut clean = Vec::with_capacity(tracks.len());
            for tr in tracks {
                if tr.name.chars().count() > MAX_TRACK_NAME_CHARS {
                    return Err(AppError::Invalid(format!(
                        "Track names are limited to {MAX_TRACK_NAME_CHARS} characters"
                    )));
                }
                let name: String = tr.name.chars().filter(|c| !c.is_control()).collect();
                clean.push(OverlayTrack {
                    name: name.trim().to_string(),
                    ..tr.clone()
                });
            }
            n.tracks = clean;
        }
        Op::RemoveTrack { index } => {
            if n.overlays.iter().any(|o| o.track == *index) || n.music.iter().any(|m| m.track == *index) {
                return Err(AppError::Invalid("Only an empty track can be removed".into()));
            }
            let used = n
                .overlays
                .iter()
                .map(|o| o.track)
                .chain(n.music.iter().map(|m| m.track))
                .map(|t| t as usize + 1)
                .max()
                .unwrap_or(0);
            if (*index as usize) >= n.tracks.len().max(used) {
                return Err(AppError::NotFound("Track not found".into()));
            }
            for o in n.overlays.iter_mut().filter(|o| o.track > *index) {
                o.track -= 1;
            }
            for m in n.music.iter_mut().filter(|m| m.track > *index) {
                m.track -= 1;
            }
            if (*index as usize) < n.tracks.len() {
                n.tracks.remove(*index as usize);
            }
        }
        Op::AddMusic { clip } => {
            validate_music(clip)?;
            if n.music.len() >= MAX_MUSIC_CLIPS {
                return Err(AppError::Invalid(format!("At most {MAX_MUSIC_CLIPS} music clips")));
            }
            if n.music.iter().any(|m| m.id == clip.id) {
                return Err(AppError::Invalid("Duplicate music id".into()));
            }
            n.music.push(clip.clone());
        }
        Op::UpdateMusic { clip } => {
            validate_music(clip)?;
            let slot = n
                .music
                .iter_mut()
                .find(|m| m.id == clip.id)
                .ok_or_else(|| AppError::NotFound("Music clip not found".into()))?;
            if slot.path != clip.path {
                return Err(AppError::Invalid("A music clip cannot change its file".into()));
            }
            *slot = clip.clone();
        }
        Op::RemoveMusic { id } => {
            let before = n.music.len();
            n.music.retain(|m| &m.id != id);
            if n.music.len() == before {
                return Err(AppError::NotFound("Music clip not found".into()));
            }
        }
        Op::AddOverlay { overlay } => {
            validate_overlay(overlay)?;
            if n.overlays.iter().any(|o| o.id == overlay.id) {
                return Err(AppError::Invalid("Duplicate overlay id".into()));
            }
            n.overlays.push(overlay.clone());
        }
        Op::UpdateOverlay { overlay } => {
            validate_overlay(overlay)?;
            let slot = n
                .overlays
                .iter_mut()
                .find(|o| o.id == overlay.id)
                .ok_or_else(|| AppError::NotFound("Overlay not found".into()))?;
            *slot = overlay.clone();
        }
        Op::RemoveOverlay { id } => {
            let before = n.overlays.len();
            n.overlays.retain(|o| &o.id != id);
            if n.overlays.len() == before {
                return Err(AppError::NotFound("Overlay not found".into()));
            }
        }
        Op::SetChapterTitle { key, title } => {
            let valid_key = (key.starts_with("part:") || key.starts_with("rec:") || key.starts_with("topic:")) && key.len() <= 200;
            if !valid_key {
                return Err(AppError::Invalid("Unknown chapter".into()));
            }
            let clean = super::chapters::sanitize_title(title);
            if title.chars().count() > super::chapters::MAX_TITLE_CHARS {
                return Err(AppError::Invalid("Chapter titles are limited to 100 characters".into()));
            }
            if clean.is_empty() {
                n.chapter_titles.remove(key);
            } else {
                n.chapter_titles.insert(key.clone(), clean);
            }
        }
        Op::SetChapterMarks { marks } => {
            if marks.len() > MAX_CHAPTER_MARKS {
                return Err(AppError::Invalid(format!("At most {MAX_CHAPTER_MARKS} topic chapters")));
            }
            let mut ids = std::collections::HashSet::new();
            let mut clean = Vec::with_capacity(marks.len());
            for m in marks {
                let ok_id = !m.id.is_empty() && m.id.len() <= 64 && m.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
                if !ok_id || !ids.insert(m.id.clone()) {
                    return Err(AppError::Invalid("Invalid topic chapter id".into()));
                }
                let Some(p) = n.parts.iter().find(|p| p.asset_id == m.asset_id) else {
                    return Err(AppError::Invalid(
                        "Topic chapter refers to a part that is not on the timeline".into(),
                    ));
                };
                if m.source_us < 0 || m.source_us >= p.asset_duration_us {
                    return Err(AppError::Invalid("Topic chapter is outside its recording".into()));
                }
                if m.title.chars().count() > super::chapters::MAX_TITLE_CHARS {
                    return Err(AppError::Invalid("Chapter titles are limited to 100 characters".into()));
                }
                let title = super::chapters::sanitize_title(&m.title);
                if title.is_empty() {
                    return Err(AppError::Invalid("Topic chapter needs a title".into()));
                }
                clean.push(ChapterMark { title, ..m.clone() });
            }
            clean.sort_by(|a, b| (a.asset_id.as_str(), a.source_us).cmp(&(b.asset_id.as_str(), b.source_us)));
            n.chapter_marks = clean;
        }
        Op::Batch { ops, .. } => {
            for o in ops {
                if matches!(o, Op::Batch { .. }) {
                    return Err(AppError::Invalid("Nested batches are not allowed".into()));
                }
                n = apply(&n, o)?;
            }
        }
    }
    debug_assert_eq!(n.joins.len(), n.parts.len().saturating_sub(1));
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn base() -> Timeline {
        let parts = vec![
            Part {
                id: "p1".into(),
                asset_id: "a".into(),
                source_in_us: 0,
                source_out_us: 10_000_000,
                asset_duration_us: 10_000_000,
                speed: 1.0,
                volume: 1.0,
            },
            Part {
                id: "p2".into(),
                asset_id: "b".into(),
                source_in_us: 0,
                source_out_us: 8_000_000,
                asset_duration_us: 8_000_000,
                speed: 1.0,
                volume: 1.0,
            },
        ];
        apply(
            &Timeline::default(),
            &Op::AddParts {
                parts,
                join: Join {
                    kind: JoinKind::Crossfade,
                    duration_us: 400_000,
                },
            },
        )
        .unwrap()
    }

    fn overlay_on(track: u32, id: &str) -> Overlay {
        Overlay {
            id: id.into(),
            kind: OverlayKind::Text,
            name: "T".into(),
            track,
            start_us: 0,
            end_us: 2_000_000,
            x: 0.1,
            y: 0.1,
            w: 0.3,
            h: 0.1,
            opacity: 1.0,
            anim_in: Anim {
                kind: AnimKind::Pop,
                duration_us: 300_000,
            },
            anim_out: Anim {
                kind: AnimKind::SlideRight,
                duration_us: 200_000,
            },
            style: serde_json::json!({}),
            text: Some("x".into()),
            image_path: None,
            raster_path: None,
            clip: None,
        }
    }

    #[test]
    fn part_speed_and_volume_are_validated_and_undoable() {
        let t = base();
        let sped = apply(
            &t,
            &Op::SetPartSpeed {
                part_id: "p1".into(),
                speed: 2.0,
            },
        )
        .unwrap();
        assert_eq!(sped.parts[0].speed, 2.0);
        assert_eq!(sped.parts[0].output_us(), 5_000_000);
        assert!(
            apply(
                &t,
                &Op::SetPartSpeed {
                    part_id: "p1".into(),
                    speed: 0.5
                }
            )
            .is_err()
        );
        assert!(
            apply(
                &t,
                &Op::SetPartSpeed {
                    part_id: "p1".into(),
                    speed: 9.0
                }
            )
            .is_err()
        );
        let muted = apply(
            &t,
            &Op::SetPartVolume {
                part_id: "p2".into(),
                volume: 0.0,
            },
        )
        .unwrap();
        assert_eq!(muted.parts[1].volume, 0.0);
        assert!(
            apply(
                &t,
                &Op::SetPartVolume {
                    part_id: "p2".into(),
                    volume: 2.5
                }
            )
            .is_err()
        );
        assert!(
            apply(
                &t,
                &Op::SetPartVolume {
                    part_id: "p2".into(),
                    volume: -0.1
                }
            )
            .is_err()
        );
        // Source of truth unchanged: the original timeline is untouched.
        assert_eq!(t.parts[0].speed, 1.0);
    }

    #[test]
    fn duplicate_part_inserts_copy_after_with_cut() {
        let t = base();
        let d = apply(
            &t,
            &Op::DuplicatePart {
                part_id: "p1".into(),
                new_part_id: "p1b".into(),
            },
        )
        .unwrap();
        assert_eq!(d.parts.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["p1", "p1b", "p2"]);
        assert_eq!(d.parts[1].source_in_us, d.parts[0].source_in_us);
        assert_eq!(d.joins.len(), 2);
        assert_eq!(d.joins[0].kind, JoinKind::Cut);
        assert_eq!(d.joins[1].kind, JoinKind::Crossfade);
        assert!(
            apply(
                &t,
                &Op::DuplicatePart {
                    part_id: "p1".into(),
                    new_part_id: "p2".into()
                }
            )
            .is_err()
        );
    }

    fn music(id: &str) -> MusicClip {
        MusicClip {
            id: id.into(),
            path: "/m/bed.mp3".into(),
            name: "bed".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 30_000_000,
            asset_duration_us: 60_000_000,
            volume: 0.2,
            fade_in_us: 1_000_000,
            fade_out_us: 2_000_000,
            track: 0,
        }
    }

    #[test]
    fn music_clips_are_validated_and_keep_their_file() {
        let t = apply(&base(), &Op::AddMusic { clip: music("m1") }).unwrap();
        assert_eq!(t.music.len(), 1);
        assert!(apply(&t, &Op::AddMusic { clip: music("m1") }).is_err(), "duplicate id");
        let bad_ext = MusicClip {
            path: "/m/movie.mkv".into(),
            ..music("m2")
        };
        assert!(apply(&t, &Op::AddMusic { clip: bad_ext }).is_err());
        let past_end = MusicClip {
            source_in_us: 40_000_000,
            ..music("m2")
        };
        assert!(apply(&t, &Op::AddMusic { clip: past_end }).is_err());
        let loud = MusicClip {
            volume: 3.0,
            ..music("m2")
        };
        assert!(apply(&t, &Op::AddMusic { clip: loud }).is_err());
        let fades = MusicClip {
            fade_in_us: 20_000_000,
            fade_out_us: 20_000_000,
            ..music("m2")
        };
        assert!(apply(&t, &Op::AddMusic { clip: fades }).is_err());
        let moved = apply(
            &t,
            &Op::UpdateMusic {
                clip: MusicClip {
                    start_us: 5_000_000,
                    ..music("m1")
                },
            },
        )
        .unwrap();
        assert_eq!(moved.music[0].start_us, 5_000_000);
        let swapped = MusicClip {
            path: "/m/other.mp3".into(),
            ..music("m1")
        };
        assert!(apply(&t, &Op::UpdateMusic { clip: swapped }).is_err());
        assert!(apply(&t, &Op::RemoveMusic { id: "m1".into() }).unwrap().music.is_empty());
        assert!(apply(&t, &Op::RemoveMusic { id: "nope".into() }).is_err());
    }

    fn clip_on(track: u32, id: &str) -> Overlay {
        Overlay {
            kind: OverlayKind::Video,
            text: None,
            clip: Some(VideoClipSource {
                path: "/clips/broll.mp4".into(),
                source_in_us: 1_000_000,
                media_duration_us: 5_000_000,
                volume: 0.0,
                has_audio: true,
            }),
            ..overlay_on(track, id)
        }
    }

    #[test]
    fn any_track_holds_video_clips_and_audio_and_keeps_them_on_removal() {
        let mut t = apply(&base(), &Op::AddOverlay { overlay: clip_on(1, "v") }).unwrap();
        // Clip must stay inside its file, be a supported video, and have sane gain.
        let long = Overlay {
            end_us: 4_500_000,
            ..clip_on(1, "v2")
        };
        assert!(apply(&t, &Op::AddOverlay { overlay: long }).is_err());
        let mkv = clip_on(1, "v3");
        let mkv = Overlay {
            clip: Some(VideoClipSource {
                path: "/clips/rec.mkv".into(),
                ..mkv.clip.clone().unwrap()
            }),
            ..mkv
        };
        assert!(apply(&t, &Op::AddOverlay { overlay: mkv }).is_err());
        let loud = clip_on(1, "v4");
        let loud = Overlay {
            clip: Some(VideoClipSource {
                volume: 3.0,
                ..loud.clip.clone().unwrap()
            }),
            ..loud
        };
        assert!(apply(&t, &Op::AddOverlay { overlay: loud }).is_err());
        let fake = Overlay {
            clip: clip_on(0, "x").clip,
            ..overlay_on(0, "v5")
        };
        assert!(apply(&t, &Op::AddOverlay { overlay: fake }).is_err(), "text overlay with a clip");
        assert!(
            apply(
                &t,
                &Op::AddOverlay {
                    overlay: Overlay {
                        clip: None,
                        ..clip_on(0, "v6")
                    }
                }
            )
            .is_err()
        );

        // Audio on track 2 next to nothing else; track 0 stays empty.
        t = apply(
            &t,
            &Op::AddMusic {
                clip: MusicClip { track: 2, ..music("m") },
            },
        )
        .unwrap();
        assert!(
            apply(
                &t,
                &Op::AddMusic {
                    clip: MusicClip {
                        track: MAX_TRACKS as u32,
                        ..music("m2")
                    },
                },
            )
            .is_err()
        );
        assert!(apply(&t, &Op::RemoveTrack { index: 2 }).is_err(), "audio keeps its track");
        t = apply(&t, &Op::RemoveTrack { index: 0 }).unwrap();
        assert_eq!(t.overlays[0].track, 0, "video clip moved down with its track");
        assert_eq!(t.music[0].track, 1, "audio moved down with its track");
    }

    #[test]
    fn tracks_can_be_named_and_only_empty_ones_removed() {
        let mut t = base();
        t = apply(
            &t,
            &Op::AddOverlay {
                overlay: overlay_on(0, "o0"),
            },
        )
        .unwrap();
        t = apply(
            &t,
            &Op::AddOverlay {
                overlay: overlay_on(2, "o2"),
            },
        )
        .unwrap();
        let tracks = vec![
            OverlayTrack {
                name: " Titles\u{7} ".into(),
                hidden: false,
                locked: true,
            },
            OverlayTrack::default(),
            OverlayTrack {
                name: "Logos".into(),
                hidden: true,
                locked: false,
            },
        ];
        t = apply(&t, &Op::SetTracks { tracks }).unwrap();
        assert_eq!(t.tracks[0].name, "Titles");
        assert!(t.tracks[2].hidden);
        assert!(apply(&t, &Op::RemoveTrack { index: 0 }).is_err(), "track 0 has an overlay");
        let r = apply(&t, &Op::RemoveTrack { index: 1 }).unwrap();
        assert_eq!(r.tracks.len(), 2);
        assert_eq!(r.tracks[1].name, "Logos");
        assert_eq!(r.overlays.iter().find(|o| o.id == "o2").unwrap().track, 1);
        assert!(apply(&t, &Op::RemoveTrack { index: 7 }).is_err());
        let too_many = vec![OverlayTrack::default(); MAX_TRACKS + 1];
        assert!(apply(&t, &Op::SetTracks { tracks: too_many }).is_err());
        assert!(
            apply(
                &t,
                &Op::AddOverlay {
                    overlay: overlay_on(MAX_TRACKS as u32, "ox")
                }
            )
            .is_err()
        );
    }

    #[test]
    fn chapter_titles_set_and_clear() {
        let t = base();
        let set = |k: &str, v: &str| Op::SetChapterTitle {
            key: k.into(),
            title: v.into(),
        };
        let t1 = apply(&t, &set("part:a1", " Beans \n intro ")).unwrap();
        assert_eq!(t1.chapter_titles.get("part:a1").map(String::as_str), Some("Beans intro"));
        let t2 = apply(&t1, &set("part:a1", "  ")).unwrap();
        assert!(t2.chapter_titles.is_empty(), "empty title restores the generated one");
        assert!(apply(&t, &set("../etc", "x")).is_err());
        assert!(apply(&t, &set("part:a1", &"x".repeat(101))).is_err());
        // Old projects without the field still load.
        let old: Timeline = serde_json::from_str(r#"{"parts":[],"joins":[],"fadeInUs":0,"fadeOutUs":0,"overlays":[]}"#).unwrap();
        assert!(old.chapter_titles.is_empty());
    }

    #[test]
    fn add_parts_creates_joins() {
        let t = base();
        assert_eq!(t.parts.len(), 2);
        assert_eq!(t.joins.len(), 1);
    }

    #[test]
    fn trim_validates_bounds() {
        let t = base();
        assert!(
            apply(
                &t,
                &Op::SetTrim {
                    part_id: "p1".into(),
                    source_in_us: 1_000_000,
                    source_out_us: 9_000_000
                }
            )
            .is_ok()
        );
        assert!(
            apply(
                &t,
                &Op::SetTrim {
                    part_id: "p1".into(),
                    source_in_us: -1,
                    source_out_us: 9_000_000
                }
            )
            .is_err()
        );
        assert!(
            apply(
                &t,
                &Op::SetTrim {
                    part_id: "p1".into(),
                    source_in_us: 0,
                    source_out_us: 11_000_000
                }
            )
            .is_err()
        );
        assert!(
            apply(
                &t,
                &Op::SetTrim {
                    part_id: "p1".into(),
                    source_in_us: 5_000_000,
                    source_out_us: 5_100_000
                }
            )
            .is_err()
        );
    }

    #[test]
    fn split_then_delete_keeps_invariants() {
        let t = base();
        let s = apply(
            &t,
            &Op::SplitPart {
                part_id: "p1".into(),
                at_source_us: 4_000_000,
                new_part_id: "p1b".into(),
            },
        )
        .unwrap();
        assert_eq!(s.parts.len(), 3);
        assert_eq!(s.joins[0].kind, JoinKind::Cut);
        assert_eq!(s.parts[0].source_out_us, 4_000_000);
        assert_eq!(s.parts[1].source_in_us, 4_000_000);
        let d = apply(&s, &Op::DeletePart { part_id: "p1b".into() }).unwrap();
        assert_eq!(d.parts.len(), 2);
        assert_eq!(d.joins.len(), 1);
    }

    #[test]
    fn batch_is_atomic() {
        let t = base();
        let bad = Op::Batch {
            ops: vec![
                Op::SetFades {
                    fade_in_us: 500_000,
                    fade_out_us: 500_000,
                },
                Op::SetTrim {
                    part_id: "missing".into(),
                    source_in_us: 0,
                    source_out_us: 1_000_000,
                },
            ],
            label: "x".into(),
        };
        assert!(apply(&t, &bad).is_err());
        assert_eq!(t.fade_in_us, base().fade_in_us);
    }

    #[test]
    fn source_ranges_are_never_widened_beyond_asset() {
        let t = base();
        let r = apply(
            &t,
            &Op::SplitPart {
                part_id: "p2".into(),
                at_source_us: 100_000,
                new_part_id: "x".into(),
            },
        );
        assert!(r.is_err());
    }

    proptest! {
        #[test]
        fn random_edits_preserve_invariants(ops in prop::collection::vec((0u8..5, 0i64..10_000_000, 0i64..10_000_000), 1..40)) {
            let mut t = base();
            let mut counter = 0;
            for (kind, a, b) in ops {
                let ids: Vec<String> = t.parts.iter().map(|p| p.id.clone()).collect();
                let id = ids[(a as usize) % ids.len()].clone();
                let op = match kind {
                    0 => Op::SetTrim { part_id: id, source_in_us: a.min(b), source_out_us: a.max(b) },
                    1 => { counter += 1; Op::SplitPart { part_id: id, at_source_us: b, new_part_id: format!("s{counter}") } }
                    2 => Op::DeletePart { part_id: id },
                    3 => Op::SetJoin { index: (b as usize) % t.joins.len().max(1), kind: JoinKind::Crossfade, duration_us: a % 2_000_000 },
                    _ => Op::SetFades { fade_in_us: a % 5_000_000, fade_out_us: b % 5_000_000 },
                };
                if let Ok(n) = apply(&t, &op) { t = n; }
                prop_assert_eq!(t.joins.len(), t.parts.len().saturating_sub(1));
                prop_assert!(!t.parts.is_empty());
                for p in &t.parts {
                    prop_assert!(p.source_in_us >= 0 && p.source_out_us <= p.asset_duration_us);
                    prop_assert!(p.retained_us() >= MIN_PART_US);
                }
                let l = super::super::layout::compute(&t, &Default::default());
                let sum: i64 = t.parts.iter().map(|p| p.retained_us()).sum();
                prop_assert_eq!(l.total_us, sum); // no speech evidence -> all cuts
            }
        }
    }

    #[test]
    fn remove_range_accepts_a_single_short_word() {
        let t = base();
        let id = t.parts[0].id.clone();
        let cut = |s, e| {
            apply(
                &t,
                &Op::RemoveRange {
                    part_id: id.clone(),
                    start_us: s,
                    end_us: e,
                    new_part_id: "w".into(),
                },
            )
        };
        // A 120 ms "uh" can be removed; a 20 ms sliver cannot.
        let n = cut(4_000_000, 4_120_000).unwrap();
        assert_eq!(n.parts[0].source_out_us, 4_000_000);
        assert_eq!(n.parts[1].source_in_us, 4_120_000);
        assert!(cut(4_000_000, 4_020_000).is_err());
        // Kept pieces still respect the minimum part length: a 100 ms remainder is folded into the cut.
        let edge = cut(t.parts[0].source_in_us + 100_000, t.parts[0].source_in_us + 1_000_000).unwrap();
        assert_eq!(edge.parts.len(), t.parts.len());
        assert_eq!(edge.parts[0].source_in_us, t.parts[0].source_in_us + 1_000_000);
    }

    #[test]
    fn remove_range_splits_with_cut_and_keeps_rest() {
        let t = base();
        let id = t.parts[0].id.clone();
        let n = apply(
            &t,
            &Op::RemoveRange {
                part_id: id.clone(),
                start_us: 3_000_000,
                end_us: 6_000_000,
                new_part_id: "r".into(),
            },
        )
        .unwrap();
        assert_eq!(n.parts.len(), t.parts.len() + 1);
        assert_eq!(
            (n.parts[0].source_in_us, n.parts[0].source_out_us),
            (t.parts[0].source_in_us, 3_000_000)
        );
        assert_eq!(
            (n.parts[1].source_in_us, n.parts[1].source_out_us),
            (6_000_000, t.parts[0].source_out_us)
        );
        assert_eq!(n.joins[0].kind, JoinKind::Cut);
        assert_eq!(n.joins.len(), n.parts.len() - 1);
        // Range touching the part start just trims.
        let e = apply(
            &t,
            &Op::RemoveRange {
                part_id: id,
                start_us: 0,
                end_us: 2_000_000,
                new_part_id: "x".into(),
            },
        )
        .unwrap();
        assert_eq!(e.parts.len(), t.parts.len());
        assert_eq!(e.parts[0].source_in_us, 2_000_000);
    }

    #[test]
    fn speed_range_makes_middle_part_faster() {
        let t = base();
        let id = t.parts[0].id.clone();
        let n = apply(
            &t,
            &Op::SpeedRange {
                part_id: id,
                start_us: 3_000_000,
                end_us: 7_000_000,
                speed: 4.0,
                mid_part_id: "m".into(),
                right_part_id: "r".into(),
            },
        )
        .unwrap();
        assert_eq!(n.parts.len(), t.parts.len() + 2);
        assert_eq!(n.parts[1].id, "m");
        assert_eq!(n.parts[1].speed, 4.0);
        assert_eq!(n.parts[1].output_us(), 1_000_000);
        assert_eq!(n.joins.len(), n.parts.len() - 1);
        assert!(n.joins[..2].iter().all(|j| j.kind == JoinKind::Cut));
        // Bad speed refused.
        let bad = Op::SpeedRange {
            part_id: n.parts[0].id.clone(),
            start_us: 0,
            end_us: 0,
            speed: 20.0,
            mid_part_id: "z".into(),
            right_part_id: "y".into(),
        };
        assert!(apply(&n, &bad).is_err());
    }
}
