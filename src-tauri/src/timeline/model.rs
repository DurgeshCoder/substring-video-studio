//! Non-destructive edit decision list. All times are integer microseconds,
//! intervals are half-open [in, out). Source media is never modified.

use serde::{Deserialize, Serialize};

pub type Us = i64;

pub const MIN_PART_US: Us = 200_000;
pub const MAX_TRANSITION_US: Us = 2_000_000;
pub const MAX_FADE_US: Us = 5_000_000;
/// Transitions shorter than this after clamping become plain cuts.
pub const MIN_EFFECTIVE_TRANSITION_US: Us = 100_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    pub parts: Vec<Part>,
    /// joins[i] sits between parts[i] and parts[i+1]; len = parts.len() - 1 (or 0).
    pub joins: Vec<Join>,
    pub fade_in_us: Us,
    pub fade_out_us: Us,
    pub overlays: Vec<Overlay>,
    /// Target pause between the last word of a part and the first word of the
    /// next one. Extra edge silence at joins is tightened to this (never closer
    /// to speech than the join guards). 0 = off. Projects saved before this
    /// field existed get the default.
    #[serde(default = "default_join_pause_us")]
    pub join_pause_us: Us,
    /// Creator-renamed chapter titles, keyed by chapter key (timeline/chapters.rs).
    #[serde(default)]
    pub chapter_titles: std::collections::BTreeMap<String, String>,
    /// Topic chapter starts inside parts (AI-proposed, creator-approved),
    /// anchored to source time so they follow every trim and cut.
    #[serde(default)]
    pub chapter_marks: Vec<ChapterMark>,
    /// Overlay track settings by track index (name, hidden, locked). The
    /// timeline shows max(tracks.len(), highest used track + 1) tracks.
    #[serde(default)]
    pub tracks: Vec<OverlayTrack>,
    /// Background music clips on their own audio track, mixed under the
    /// lecture audio. The music files are read, never modified.
    #[serde(default)]
    pub music: Vec<MusicClip>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MusicClip {
    pub id: String,
    /// User audio file (mp3, m4a, wav, …).
    pub path: String,
    pub name: String,
    /// Where the clip starts on the edited lecture (output time).
    pub start_us: Us,
    /// Range of the music file that plays: [source_in, source_in + duration).
    pub source_in_us: Us,
    pub duration_us: Us,
    pub asset_duration_us: Us,
    /// Gain (0–2); background music usually sits around 0.15–0.3.
    pub volume: f64,
    pub fade_in_us: Us,
    pub fade_out_us: Us,
    /// Timeline track it sits on (tracks hold overlays, video clips and audio alike).
    #[serde(default)]
    pub track: u32,
}

pub const MAX_MUSIC_CLIPS: usize = 20;
pub const MIN_MUSIC_US: Us = 200_000;
pub const MAX_MUSIC_FADE_US: Us = 10_000_000;
/// Audio files accepted as background music.
pub const MUSIC_EXTS: &[&str] = &["mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "aif", "aiff"];
/// Video files accepted as clips on a track (B-roll, picture-in-picture). These
/// play directly in the preview; MKV parts go on the lecture track instead.
pub const CLIP_VIDEO_EXTS: &[&str] = &["mp4", "mov", "m4v", "webm"];

/// Source of a video clip overlay (`OverlayKind::Video`). The file is only read.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VideoClipSource {
    pub path: String,
    /// Where in the file the clip starts; it plays for the overlay's duration.
    pub source_in_us: Us,
    /// Length of the file.
    pub media_duration_us: Us,
    /// Gain of the clip's own audio (0 = muted, the default for B-roll).
    pub volume: f64,
    pub has_audio: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlayTrack {
    pub name: String,
    /// Hidden tracks are left out of preview and export.
    pub hidden: bool,
    /// Locked tracks cannot be edited on the timeline.
    pub locked: bool,
}

pub const MAX_TRACKS: usize = 12;
pub const MAX_TRACK_NAME_CHARS: usize = 40;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChapterMark {
    pub id: String,
    pub asset_id: String,
    pub source_us: Us,
    pub title: String,
}

pub const MAX_CHAPTER_MARKS: usize = 200;

pub const DEFAULT_JOIN_PAUSE_US: Us = 700_000;
pub const MIN_JOIN_PAUSE_US: Us = 300_000;
pub const MAX_JOIN_PAUSE_US: Us = 2_000_000;
/// Speech protection at joins: always keep this much after the last word / before the first word.
pub const JOIN_GUARD_TAIL_US: Us = 250_000;
pub const JOIN_GUARD_LEAD_US: Us = 200_000;

fn default_join_pause_us() -> Us {
    DEFAULT_JOIN_PAUSE_US
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub id: String,
    pub asset_id: String,
    pub source_in_us: Us,
    pub source_out_us: Us,
    pub asset_duration_us: Us,
    /// Playback speed of this part (1 = normal). Speed-up is only applied to
    /// approved silent gaps, which become their own part.
    #[serde(default = "one")]
    pub speed: f64,
    /// Audio gain of this part (1 = as recorded, 0 = muted, up to 2 = +6 dB).
    #[serde(default = "one")]
    pub volume: f64,
}

fn one() -> f64 {
    1.0
}

pub const MAX_PART_SPEED: f64 = 8.0;
pub const MAX_PART_VOLUME: f64 = 2.0;

impl Part {
    /// Source length kept.
    pub fn retained_us(&self) -> Us {
        self.source_out_us - self.source_in_us
    }
    /// Length in the output (source length / speed).
    pub fn output_us(&self) -> Us {
        out_len(self.retained_us(), self.speed)
    }
}

/// Output length of `source_us` played at `speed` (integer µs, rounded).
pub fn out_len(source_us: Us, speed: f64) -> Us {
    if speed <= 1.0 {
        source_us
    } else {
        (source_us as f64 / speed).round() as Us
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum JoinKind {
    Crossfade,
    /// Fade through black.
    Dip,
    /// Outgoing shot zooms in while dissolving (xfade zoomin).
    Zoom,
    /// Dissolve through a blur (xfade hblur).
    Blur,
    Cut,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Join {
    pub kind: JoinKind,
    pub duration_us: Us,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum OverlayKind {
    Text,
    Image,
    /// A video clip (B-roll / picture-in-picture) placed like an image.
    Video,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AnimKind {
    None,
    Fade,
    SlideUp,
    SlideLeft,
    /// Scale 85% → 100% (in) / 100% → 85% (out) with fade.
    Zoom,
    /// Blurred → sharp (in) / sharp → blurred (out) with fade.
    Blur,
    /// Springy scale 50% → overshoot → 100% (in) / 100% → 50% (out) with fade.
    Pop,
    /// Slide in from above (in) / out downwards (out), 5% of the frame.
    SlideDown,
    /// Slide in from the left (in) / out to the right (out), 5% of the frame.
    SlideRight,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Anim {
    pub kind: AnimKind,
    pub duration_us: Us,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Overlay {
    pub id: String,
    pub kind: OverlayKind,
    pub name: String,
    pub track: u32,
    /// Output-time interval (timeline-anchored in Build 1).
    pub start_us: Us,
    pub end_us: Us,
    /// Normalized box in the output frame: 0..1 of width/height.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub opacity: f64,
    pub anim_in: Anim,
    pub anim_out: Anim,
    /// Opaque text style rendered identically by the UI rasterizer.
    #[serde(default)]
    pub style: serde_json::Value,
    #[serde(default)]
    pub text: Option<String>,
    /// Source image for image overlays (user file).
    #[serde(default)]
    pub image_path: Option<String>,
    /// Rasterized PNG used by both preview and export (text overlays).
    #[serde(default)]
    pub raster_path: Option<String>,
    /// Video clip source (`OverlayKind::Video` only).
    #[serde(default)]
    pub clip: Option<VideoClipSource>,
}

/// Speech evidence for one asset in source time (from edge analysis).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpeechBounds {
    pub start_us: Us,
    pub end_us: Us,
}
