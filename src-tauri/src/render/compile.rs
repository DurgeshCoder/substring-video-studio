//! Compiles an immutable timeline snapshot + export settings into an ffmpeg
//! argument list and filter script. No shell is involved anywhere.

use super::loudness::{self, LoudnessMeasure, LoudnessTarget};
use crate::error::{AppError, AppResult};
use crate::media::probe::MediaInfo;
use crate::timeline::{AnimKind, JoinKind, Layout, Overlay, OverlayKind, Timeline};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ExportSettings {
    pub resolution: String, // original | 1080p | 720p | custom
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub fps: String,     // source | 30 | 60
    pub codec: String,   // h264 | hevc
    pub quality: String, // high | balanced | small | custom
    pub bitrate_kbps: Option<u32>,
    pub encoder: String, // hardware | software
    pub audio_bitrate_kbps: u32,
    pub range: String, // all | inout
    pub in_us: Option<i64>,
    pub out_us: Option<i64>,
    pub dest_path: String,
    pub overwrite: bool,
    pub write_report: bool,
    /// off | youtube | course | podcast (render/loudness.rs).
    pub loudness: String,
    /// Write the lecture chapters (timeline/chapters.rs) into the file. Whole-lecture exports only.
    pub embed_chapters: bool,
    /// Add the transcript as a soft caption track (viewers can turn it on). Whole-lecture exports only.
    pub embed_captions: bool,
    /// off | light | voice: speech clean-up on export (see `cleanup_filter`).
    pub audio_cleanup: String,
}

/// Export-only voice clean-up, applied to the joined lecture before loudness
/// normalization: rumble high-pass and adaptive FFT denoise; "voice" adds a
/// gentle compressor. Never a gate: quiet speech is never removed.
pub fn cleanup_filter(name: &str) -> AppResult<Option<&'static str>> {
    match name {
        "" | "off" => Ok(None),
        "light" => Ok(Some("highpass=f=80,afftdn=nr=12:tn=1")),
        "voice" => Ok(Some(
            "highpass=f=80,afftdn=nr=12:tn=1,acompressor=threshold=-24dB:ratio=2.5:attack=15:release=250",
        )),
        _ => Err(AppError::Invalid("Unknown audio clean-up option".into())),
    }
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            resolution: "original".into(),
            width: None,
            height: None,
            fps: "source".into(),
            codec: "h264".into(),
            quality: "high".into(),
            bitrate_kbps: None,
            encoder: "hardware".into(),
            audio_bitrate_kbps: 192,
            range: "all".into(),
            in_us: None,
            out_us: None,
            dest_path: String::new(),
            overwrite: false,
            write_report: true,
            loudness: "off".into(),
            embed_chapters: false,
            embed_captions: false,
            audio_cleanup: "off".into(),
        }
    }
}

pub struct AssetRef {
    pub path: PathBuf,
    pub info: MediaInfo,
}

#[derive(Debug, Clone)]
pub struct Compiled {
    /// Input arguments (each part, then each overlay image).
    pub input_args: Vec<String>,
    pub filter: String,
    pub codec_args: Vec<String>,
    pub expected_us: i64,
    pub width: i64,
    pub height: i64,
    pub fps_num: i64,
    pub fps_den: i64,
    pub notes: Vec<String>,
    /// Set when loudness normalization is requested.
    pub loudness: Option<Loudness>,
}

/// Two-pass loudness plan: an audio-only graph (same parts and joins as the
/// render) to measure, and the placeholder in `filter` the measurement replaces.
#[derive(Debug, Clone)]
pub struct Loudness {
    pub target: LoudnessTarget,
    pub measure_inputs: Vec<String>,
    pub measure_graph: String,
    placeholder: String,
}

impl Compiled {
    /// The render graph with second-pass loudnorm parameters filled in.
    pub fn filter_with(&self, m: Option<&LoudnessMeasure>) -> String {
        match &self.loudness {
            Some(l) => self.filter.replacen(&l.placeholder, &loudness::apply_filter(&l.target, m), 1),
            None => self.filter.clone(),
        }
    }
}

fn s(us: i64) -> String {
    format!("{:.6}", us as f64 / 1e6)
}

fn even(v: f64) -> i64 {
    ((v / 2.0).round() as i64 * 2).max(2)
}

pub fn target_size(es: &ExportSettings, src: &MediaInfo) -> AppResult<(i64, i64)> {
    let aspect = if src.height > 0 {
        src.width as f64 / src.height as f64
    } else {
        16.0 / 9.0
    };
    Ok(match es.resolution.as_str() {
        "original" => (even(src.width as f64), even(src.height as f64)),
        "1080p" => (even(1080.0 * aspect), 1080),
        "720p" => (even(720.0 * aspect), 720),
        "custom" => match (es.width, es.height) {
            (Some(w), Some(h)) if (16..=7680).contains(&w) && (16..=4320).contains(&h) => (even(w as f64), even(h as f64)),
            _ => return Err(AppError::Invalid("Custom size must be 16–7680 × 16–4320".into())),
        },
        other => return Err(AppError::Invalid(format!("Unknown resolution {other}"))),
    })
}

fn target_fps(es: &ExportSettings, src: &MediaInfo) -> AppResult<(i64, i64)> {
    Ok(match es.fps.as_str() {
        "source" if src.fps_num > 0 && src.fps_den > 0 => (src.fps_num, src.fps_den),
        "source" => (30, 1),
        "30" => (30, 1),
        "60" => (60, 1),
        o => return Err(AppError::Invalid(format!("Unknown frame rate {o}"))),
    })
}

pub fn video_bitrate_kbps(es: &ExportSettings, w: i64, h: i64, fps: f64) -> u32 {
    if let (Some(b), "custom") = (es.bitrate_kbps, es.quality.as_str()) {
        return b.clamp(200, 200_000);
    }
    let base = match es.quality.as_str() {
        "high" => 10_000.0,
        "small" => 3_000.0,
        _ => 6_000.0,
    };
    let scale = (w * h) as f64 / (1920.0 * 1080.0) * (fps / 30.0).max(1.0);
    (base * scale.max(0.1)).round() as u32
}

fn codec_args(
    es: &ExportSettings,
    w: i64,
    h: i64,
    fps: f64,
    has_vt: bool,
    has_hevc_vt: bool,
    notes: &mut Vec<String>,
) -> AppResult<Vec<String>> {
    let kbps = video_bitrate_kbps(es, w, h, fps);
    let mut a: Vec<String> = Vec::new();
    let hw = es.encoder == "hardware";
    match (es.codec.as_str(), hw) {
        ("hevc", _) => {
            if !has_hevc_vt {
                return Err(AppError::Invalid(
                    "HEVC export needs the hardware encoder, which is not available".into(),
                ));
            }
            if !hw {
                notes.push("HEVC uses the hardware encoder (software HEVC is not available in Build 1).".into());
            }
            a.extend(["-c:v", "hevc_videotoolbox", "-tag:v", "hvc1"].map(String::from));
            a.extend(["-b:v".into(), format!("{kbps}k")]);
        }
        ("h264", true) if has_vt => {
            a.extend(["-c:v", "h264_videotoolbox", "-profile:v", "high"].map(String::from));
            a.extend([
                "-b:v".into(),
                format!("{kbps}k"),
                "-maxrate".into(),
                format!("{}k", kbps * 3 / 2),
                "-bufsize".into(),
                format!("{}k", kbps * 2),
            ]);
        }
        ("h264", _) => {
            if hw {
                notes.push("Hardware encoder unavailable; used software x264.".into());
            }
            a.extend(["-c:v", "libx264", "-preset", "medium", "-profile:v", "high"].map(String::from));
            if es.quality == "custom" {
                a.extend(["-b:v".into(), format!("{kbps}k")]);
            } else {
                let crf = match es.quality.as_str() {
                    "high" => "18",
                    "small" => "25",
                    _ => "21",
                };
                a.extend(["-crf".into(), crf.into()]);
            }
        }
        (o, _) => return Err(AppError::Invalid(format!("Unknown codec {o}"))),
    }
    a.extend(["-pix_fmt", "yuv420p", "-c:a", "aac", "-ar", "48000"].map(String::from));
    a.extend(["-b:a".into(), format!("{}k", es.audio_bitrate_kbps.clamp(64, 320))]);
    a.extend(["-movflags", "+faststart"].map(String::from));
    Ok(a)
}

/// ffmpeg expression: eased 0→1 progress of the in-animation, eased 0→1 of out.
/// Gaussian blur strength for blur animations at 1080p (scaled with frame height). Mirrors src/lib/anim.ts.
pub const BLUR_SIGMA_1080: f64 = 14.0;
/// Zoom animation: scale from/to this fraction. Mirrors src/lib/anim.ts.
pub const ZOOM_FROM: f64 = 0.85;
/// Pop animation: scale from/to this fraction (springy overshoot on the way in). Mirrors src/lib/anim.ts.
pub const POP_FROM: f64 = 0.5;

/// ffmpeg expression: ease-out-back (overshoots ~10% then settles), 0→1.
fn back_in_expr(start: i64, dur: i64) -> String {
    let q = format!("(clip((t-{})/{},0,1)-1)", s(start), s(dur.max(1)));
    format!("(1+2.70158*pow({q},3)+1.70158*pow({q},2))")
}

fn zoom_scale_expr(o: &Overlay, end: i64) -> String {
    let mut f = Vec::new();
    if o.anim_in.kind == AnimKind::Zoom && o.anim_in.duration_us > 0 {
        f.push(format!(
            "({ZOOM_FROM}+{}*{})",
            1.0 - ZOOM_FROM,
            ease_in_expr(o.start_us, o.anim_in.duration_us)
        ));
    }
    if o.anim_out.kind == AnimKind::Zoom && o.anim_out.duration_us > 0 {
        f.push(format!(
            "(1-{}*{})",
            1.0 - ZOOM_FROM,
            ease_out_expr(end - o.anim_out.duration_us, o.anim_out.duration_us)
        ));
    }
    if o.anim_in.kind == AnimKind::Pop && o.anim_in.duration_us > 0 {
        f.push(format!(
            "({POP_FROM}+{}*{})",
            1.0 - POP_FROM,
            back_in_expr(o.start_us, o.anim_in.duration_us)
        ));
    }
    if o.anim_out.kind == AnimKind::Pop && o.anim_out.duration_us > 0 {
        f.push(format!(
            "(1-{}*{})",
            1.0 - POP_FROM,
            ease_out_expr(end - o.anim_out.duration_us, o.anim_out.duration_us)
        ));
    }
    if f.is_empty() { "1".into() } else { f.join("*") }
}

fn ease_in_expr(start: i64, dur: i64) -> String {
    format!("(1-pow(1-clip((t-{})/{},0,1),3))", s(start), s(dur.max(1)))
}
fn ease_out_expr(start: i64, dur: i64) -> String {
    format!("pow(clip((t-{})/{},0,1),3)", s(start), s(dur.max(1)))
}

/// Pixel offset expressions for slide animations (5% of the frame), matching src/shared/anim.ts.
pub fn overlay_position(o: &Overlay, w: i64, h: i64) -> (String, String) {
    let x0 = (o.x * w as f64).round() as i64;
    let y0 = (o.y * h as f64).round() as i64;
    let mut x = x0.to_string();
    let mut y = y0.to_string();
    let out_start = o.end_us - o.anim_out.duration_us;
    if o.anim_in.duration_us > 0 {
        match o.anim_in.kind {
            AnimKind::SlideUp => {
                y = format!(
                    "{y}+(1-{})*{}",
                    ease_in_expr(o.start_us, o.anim_in.duration_us),
                    (h as f64 * 0.05).round()
                )
            }
            AnimKind::SlideLeft => {
                x = format!(
                    "{x}+(1-{})*{}",
                    ease_in_expr(o.start_us, o.anim_in.duration_us),
                    (w as f64 * 0.05).round()
                )
            }
            AnimKind::SlideDown => {
                y = format!(
                    "{y}-(1-{})*{}",
                    ease_in_expr(o.start_us, o.anim_in.duration_us),
                    (h as f64 * 0.05).round()
                )
            }
            AnimKind::SlideRight => {
                x = format!(
                    "{x}-(1-{})*{}",
                    ease_in_expr(o.start_us, o.anim_in.duration_us),
                    (w as f64 * 0.05).round()
                )
            }
            _ => {}
        }
    }
    if o.anim_out.duration_us > 0 {
        match o.anim_out.kind {
            AnimKind::SlideUp => {
                y = format!(
                    "{y}-{}*{}",
                    ease_out_expr(out_start, o.anim_out.duration_us),
                    (h as f64 * 0.05).round()
                )
            }
            AnimKind::SlideLeft => {
                x = format!(
                    "{x}-{}*{}",
                    ease_out_expr(out_start, o.anim_out.duration_us),
                    (w as f64 * 0.05).round()
                )
            }
            AnimKind::SlideDown => {
                y = format!(
                    "{y}+{}*{}",
                    ease_out_expr(out_start, o.anim_out.duration_us),
                    (h as f64 * 0.05).round()
                )
            }
            AnimKind::SlideRight => {
                x = format!(
                    "{x}+{}*{}",
                    ease_out_expr(out_start, o.anim_out.duration_us),
                    (w as f64 * 0.05).round()
                )
            }
            _ => {}
        }
    }
    (x, y)
}

#[allow(clippy::too_many_arguments)]
pub fn compile(
    t: &Timeline,
    l: &Layout,
    assets: &HashMap<String, AssetRef>,
    audio_index: usize,
    es: &ExportSettings,
    has_vt: bool,
    has_hevc_vt: bool,
) -> AppResult<Compiled> {
    if t.parts.is_empty() {
        return Err(AppError::Invalid("Nothing to export: the timeline has no parts".into()));
    }
    let first = assets
        .get(&t.parts[0].asset_id)
        .ok_or_else(|| AppError::NotFound("Missing media for first part".into()))?;
    let (w, h) = target_size(es, &first.info)?;
    let (fn_, fd) = target_fps(es, &first.info)?;
    let fps_expr = format!("{fn_}/{fd}");
    let mut notes = Vec::new();
    let mut inputs: Vec<String> = Vec::new();
    let mut f = String::new();
    // Audio-only copy of the part and join graph, for the loudness measurement pass.
    let mut fa = String::new();
    let loud_target = loudness::target(&es.loudness)?;

    if l.parts.len() != t.parts.len() {
        return Err(AppError::Invalid("Internal: layout does not match the timeline".into()));
    }
    // Render the layout's effective ranges (trims + join tightening), exactly what preview plays.
    for (i, p) in l.parts.iter().enumerate() {
        let a = assets
            .get(&p.asset_id)
            .ok_or_else(|| AppError::NotFound(format!("Missing media for part {}", i + 1)))?;
        let src_len = p.source_out_us - p.source_in_us;
        let r = p.out_end_us - p.out_start_us; // output length (after speed)
        let sped = p.speed > 1.0;
        let vspeed = if sped {
            format!(",setpts=PTS/{:.6}", p.speed)
        } else {
            String::new()
        };
        let mut aspeed = if sped { format!(",atempo={:.6}", p.speed) } else { String::new() };
        if (p.volume - 1.0).abs() > 1e-6 {
            let _ = write!(aspeed, ",volume={:.4}", p.volume.clamp(0.0, 2.0));
        }
        // Join smoothing: soft fades over non-speech padding only (linear, mirrored in preview).
        let mut env = String::new();
        if p.audio_lead_fade_us > 0 {
            let _ = write!(env, ",afade=t=in:st=0:d={}", s(p.audio_lead_fade_us));
        }
        if p.audio_tail_fade_us > 0 {
            let _ = write!(env, ",afade=t=out:st={}:d={}", s(r - p.audio_tail_fade_us), s(p.audio_tail_fade_us));
        }
        // In-place dip at joins that could not overlap (mirrored in preview mixAt).
        let mut vfade = String::new();
        if let Some(jl) = i.checked_sub(1).and_then(|k| l.joins.get(k)).filter(|j| j.flash_us > 0) {
            let _ = write!(vfade, ",fade=t=in:st=0:d={}:color=black", s(jl.flash_us / 2));
        }
        if let Some(jl) = l.joins.get(i).filter(|j| j.flash_us > 0) {
            let h = jl.flash_us / 2;
            let _ = write!(vfade, ",fade=t=out:st={}:d={}:color=black", s(r - h), s(h));
        }
        inputs.extend([
            "-ss".into(),
            s(p.source_in_us),
            "-t".into(),
            s(src_len),
            "-i".into(),
            a.path.display().to_string(),
        ]);
        let _ = writeln!(
            f,
            "[{i}:v:0]setpts=PTS-STARTPTS{vspeed},fps={fps_expr},scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1,format=yuv420p,trim=duration={}{vfade},settb=AVTB[v{i}];",
            s(r)
        );
        match a.info.audio.get(audio_index.min(a.info.audio.len().saturating_sub(1))) {
            Some(tr) if !a.info.audio.is_empty() => {
                let line = format!(
                    "[{i}:a:{}]asetpts=PTS-STARTPTS{aspeed},aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,apad=whole_dur={},atrim=duration={}{env}[a{i}];",
                    tr.audio_index,
                    s(r),
                    s(r)
                );
                let _ = writeln!(f, "{line}");
                let _ = writeln!(fa, "{line}");
            }
            _ => {
                notes.push(format!("Part {} has no audio; silence inserted.", i + 1));
                let line = format!("anullsrc=r=48000:cl=stereo,atrim=duration={}[a{i}];", s(r));
                let _ = writeln!(f, "{line}");
                let _ = writeln!(fa, "{line}");
            }
        }
    }

    let (mut cv, mut ca) = ("v0".to_string(), "a0".to_string());
    let retained = |k: usize| l.parts[k].out_end_us - l.parts[k].out_start_us;
    let mut cur_len = retained(0);
    for (j, jl) in l.joins.iter().enumerate() {
        let next = j + 1;
        let nr = retained(next);
        let (ov, oa) = (format!("vx{j}"), format!("ax{j}"));
        if jl.effective_us > 0 {
            let tr = match jl.kind {
                JoinKind::Dip => "fadeblack",
                JoinKind::Zoom => "zoomin",
                JoinKind::Blur => "hblur",
                _ => "fade",
            };
            let _ = writeln!(
                f,
                "[{cv}][v{next}]xfade=transition={tr}:duration={}:offset={}[{ov}];",
                s(jl.effective_us),
                s(cur_len - jl.effective_us)
            );
            let line = format!("[{ca}][a{next}]acrossfade=d={}:c1=tri:c2=tri[{oa}];", s(jl.effective_us));
            let _ = writeln!(f, "{line}");
            let _ = writeln!(fa, "{line}");
        } else {
            let _ = writeln!(f, "[{cv}][{ca}][v{next}][a{next}]concat=n=2:v=1:a=1[{ov}][{oa}];");
            let _ = writeln!(fa, "[{ca}][a{next}]concat=n=2:v=0:a=1[{oa}];");
        }
        cur_len += nr - jl.effective_us;
        cv = ov;
        ca = oa;
    }
    if cur_len != l.total_us {
        return Err(AppError::Invalid("Internal: render length differs from layout".into()));
    }
    let total = l.total_us;
    let part_inputs = inputs.clone();

    // Voice clean-up (both graphs, so loudness is measured on the cleaned audio).
    if let Some(cf) = cleanup_filter(&es.audio_cleanup)? {
        let _ = writeln!(f, "[{ca}]{cf}[aclean];");
        let _ = writeln!(fa, "[{ca}]{cf}[aclean];");
        ca = "aclean".into();
    }

    // Loudness: normalize the joined lecture before the lecture fades, so the
    // fades (and their silence at the very start/end) are kept as designed.
    let loud = loud_target.map(|t| {
        let placeholder = loudness::placeholder(&t);
        let _ = writeln!(f, "[{ca}]{placeholder}[anorm];");
        let _ = write!(fa, "[{ca}]{}[ameas]", loudness::measure_filter(&t));
        ca = "anorm".into();
        Loudness {
            target: t,
            measure_inputs: part_inputs,
            measure_graph: std::mem::take(&mut fa),
            placeholder,
        }
    });

    // Lecture fades.
    let mut vf = Vec::new();
    if l.fade_in.video_us > 0 {
        vf.push(format!("fade=t=in:st=0:d={}", s(l.fade_in.video_us)));
    }
    if l.fade_out.video_us > 0 {
        vf.push(format!(
            "fade=t=out:st={}:d={}",
            s(total - l.fade_out.video_us),
            s(l.fade_out.video_us)
        ));
    }
    let mut af = Vec::new();
    if l.fade_in.audio_us > 0 {
        af.push(format!("afade=t=in:st=0:d={}", s(l.fade_in.audio_us)));
    }
    if l.fade_out.audio_us > 0 {
        af.push(format!(
            "afade=t=out:st={}:d={}",
            s(total - l.fade_out.audio_us),
            s(l.fade_out.audio_us)
        ));
    }
    let _ = writeln!(f, "[{cv}]{}[vbase];", if vf.is_empty() { "null".into() } else { vf.join(",") });
    let _ = writeln!(f, "[{ca}]{}[abase];", if af.is_empty() { "anull".into() } else { af.join(",") });

    // Overlays (sorted by track = z-order).
    // Hidden tracks are left out (Timeline::tracks).
    let track_hidden = |track: u32| t.tracks.get(track as usize).is_some_and(|tr| tr.hidden);
    let mut ovs: Vec<&Overlay> = t.overlays.iter().filter(|o| o.start_us < total && !track_hidden(o.track)).collect();
    ovs.sort_by_key(|o| o.track);
    let mut base = "vbase".to_string();
    // Audio of video clips that is mixed in: (input index, overlay).
    let mut clip_audio: Vec<(usize, &Overlay)> = Vec::new();
    for (k, o) in ovs.iter().enumerate() {
        let idx = t.parts.len() + k;
        let end = o.end_us.min(total);
        // Frames of a video clip are placed at output time; stills loop.
        let mut source = String::new();
        if o.kind == OverlayKind::Video {
            let c = o
                .clip
                .as_ref()
                .ok_or_else(|| AppError::Invalid(format!("Video clip \"{}\" has no file", o.name)))?;
            inputs.extend([
                "-ss".into(),
                s(c.source_in_us),
                "-t".into(),
                s(end - o.start_us),
                "-i".into(),
                c.path.clone(),
            ]);
            let _ = write!(source, "setpts=PTS-STARTPTS+{}/TB,fps={fps_expr},", s(o.start_us));
            if c.has_audio && c.volume > 0.0 {
                clip_audio.push((idx, o));
            }
        } else {
            let raster = o.raster_path.as_deref().filter(|p| !p.is_empty()).ok_or_else(|| {
                AppError::Invalid(format!(
                    "Overlay \"{}\" has not been rendered yet — select it once and retry",
                    o.name
                ))
            })?;
            inputs.extend([
                "-loop".into(),
                "1".into(),
                "-framerate".into(),
                fps_expr.clone(),
                "-t".into(),
                s(total),
                "-i".into(),
                raster.to_string(),
            ]);
        }
        let pw = even(o.w * w as f64);
        let ph = even(o.h * h as f64);
        let out_start = end - o.anim_out.duration_us;
        let has_in = |k: AnimKind| o.anim_in.kind == k && o.anim_in.duration_us > 0;
        let has_out = |k: AnimKind| o.anim_out.kind == k && o.anim_out.duration_us > 0;
        let zoom = has_in(AnimKind::Zoom) || has_out(AnimKind::Zoom) || has_in(AnimKind::Pop) || has_out(AnimKind::Pop);
        let mut chain = vec![format!("{source}format=rgba")];
        if zoom {
            let sc = zoom_scale_expr(o, end);
            chain.push(format!("scale=w='max(2,{pw}*{sc})':h='max(2,{ph}*{sc})':eval=frame"));
        } else {
            chain.push(format!("scale={pw}:{ph}"));
        }
        if o.opacity < 0.999 {
            chain.push(format!("colorchannelmixer=aa={:.3}", o.opacity));
        }
        let blur_in = has_in(AnimKind::Blur);
        let blur_out = has_out(AnimKind::Blur);
        let (mut x, mut y) = overlay_position(o, w, h);
        if zoom {
            // Keep the box centred while it scales (overlay `w`/`h` = current overlay size).
            x = format!("{x}+({pw}-w)/2");
            y = format!("{y}+({ph}-h)/2");
        }
        // Sharp copy: alpha fades for every animated edge.
        let mut sharp = Vec::new();
        if o.anim_in.kind != AnimKind::None && o.anim_in.duration_us > 0 {
            sharp.push(format!("fade=t=in:st={}:d={}:alpha=1", s(o.start_us), s(o.anim_in.duration_us)));
        }
        if o.anim_out.kind != AnimKind::None && o.anim_out.duration_us > 0 {
            sharp.push(format!("fade=t=out:st={}:d={}:alpha=1", s(out_start), s(o.anim_out.duration_us)));
        }
        let sharp_s = if sharp.is_empty() { "null".to_string() } else { sharp.join(",") };
        let sigma = (BLUR_SIGMA_1080 * h as f64 / 1080.0).max(1.0);
        let branches = 1 + blur_in as usize + blur_out as usize;
        if branches == 1 {
            let _ = writeln!(f, "[{idx}:v]{},{sharp_s}[ov{k}];", chain.join(","));
        } else {
            let mut labels = format!("[ovs{k}]");
            if blur_in {
                labels.push_str(&format!("[ovbi{k}]"));
            }
            if blur_out {
                labels.push_str(&format!("[ovbo{k}]"));
            }
            let _ = writeln!(f, "[{idx}:v]{},split={branches}{labels};", chain.join(","));
            let _ = writeln!(f, "[ovs{k}]{sharp_s}[ov{k}];");
            // Blurred copies cross-dissolve with the sharp one (blurred → sharp in, sharp → blurred out).
            if blur_in {
                let _ = writeln!(
                    f,
                    "[ovbi{k}]gblur=sigma={sigma:.2},fade=t=out:st={}:d={}:alpha=1[ovbi{k}f];",
                    s(o.start_us),
                    s(o.anim_in.duration_us)
                );
                let nb = format!("vbi{k}");
                let _ = writeln!(
                    f,
                    "[{base}][ovbi{k}f]overlay=x='{x}':y='{y}':eval=frame:enable='between(t,{},{})'[{nb}];",
                    s(o.start_us),
                    s(o.start_us + o.anim_in.duration_us)
                );
                base = nb;
            }
            if blur_out {
                let _ = writeln!(
                    f,
                    "[ovbo{k}]gblur=sigma={sigma:.2},fade=t=in:st={}:d={}:alpha=1[ovbo{k}f];",
                    s(out_start),
                    s(o.anim_out.duration_us)
                );
                let nb = format!("vbo{k}");
                let _ = writeln!(
                    f,
                    "[{base}][ovbo{k}f]overlay=x='{x}':y='{y}':eval=frame:enable='between(t,{},{})'[{nb}];",
                    s(out_start),
                    s(end)
                );
                base = nb;
            }
        }
        let out = format!("vo{k}");
        let _ = writeln!(
            f,
            "[{base}][ov{k}]overlay=x='{x}':y='{y}':eval=frame:enable='between(t,{},{})'[{out}];",
            s(o.start_us),
            s(end)
        );
        base = out;
    }

    // Background music: its own inputs, placed at output time, mixed under the
    // (already normalized) lecture audio; follows the lecture fades.
    let mut alabel = "abase".to_string();
    let mut music = Vec::new();
    // Lecture audio fades, applied to every extra audio source as well.
    let mut lecture_fades = String::new();
    if l.fade_in.audio_us > 0 {
        let _ = write!(lecture_fades, ",afade=t=in:st=0:d={}", s(l.fade_in.audio_us));
    }
    if l.fade_out.audio_us > 0 {
        let _ = write!(
            lecture_fades,
            ",afade=t=out:st={}:d={}",
            s(total - l.fade_out.audio_us),
            s(l.fade_out.audio_us)
        );
    }
    for (idx, o) in &clip_audio {
        let c = o.clip.as_ref().expect("video clip");
        let dur = o.end_us.min(total) - o.start_us;
        let label = format!("mu{}", music.len());
        let _ = writeln!(
            f,
            "[{idx}:a:0]asetpts=PTS-STARTPTS,aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,atrim=duration={},volume={:.4},adelay={}:all=1{lecture_fades}[{label}];",
            s(dur),
            c.volume.clamp(0.0, 2.0),
            o.start_us / 1000
        );
        music.push(label);
    }
    for m in &t.music {
        let dur = m.duration_us.min(total - m.start_us);
        if m.start_us >= total || dur < crate::timeline::MIN_MUSIC_US || track_hidden(m.track) {
            continue;
        }
        let idx = inputs.iter().filter(|a| *a == "-i").count();
        inputs.extend(["-ss".into(), s(m.source_in_us), "-t".into(), s(dur), "-i".into(), m.path.clone()]);
        let mut chain = format!(
            "[{idx}:a:0]asetpts=PTS-STARTPTS,aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,atrim=duration={},volume={:.4}",
            s(dur),
            m.volume.clamp(0.0, 2.0)
        );
        let fi = m.fade_in_us.min(dur);
        let fo = m.fade_out_us.min(dur - fi);
        if fi > 0 {
            let _ = write!(chain, ",afade=t=in:st=0:d={}", s(fi));
        }
        if fo > 0 {
            let _ = write!(chain, ",afade=t=out:st={}:d={}", s(dur - fo), s(fo));
        }
        let delay_ms = m.start_us / 1000;
        let _ = write!(chain, ",adelay={delay_ms}:all=1{lecture_fades}");
        let label = format!("mu{}", music.len());
        let _ = writeln!(f, "{chain}[{label}];");
        music.push(label);
    }
    if !music.is_empty() {
        let ins: String = music.iter().map(|m| format!("[{m}]")).collect();
        // normalize=0 keeps the lecture at its level; the limiter only catches peaks above −1 dBTP.
        let _ = writeln!(
            f,
            "[abase]{ins}amix=inputs={}:duration=first:normalize=0:dropout_transition=0,alimiter=limit=0.891:level=0[amusic];",
            music.len() + 1
        );
        alabel = "amusic".into();
    }

    // Optional in/out range.
    let mut expected = total;
    let (vt, at) = if es.range == "inout" {
        let a = es.in_us.unwrap_or(0).clamp(0, total);
        let b = es.out_us.unwrap_or(total).clamp(0, total);
        if b - a < 200_000 {
            return Err(AppError::InvalidRange("Export range must be at least 0.2 s".into()));
        }
        expected = b - a;
        (
            format!("trim=start={}:end={},setpts=PTS-STARTPTS", s(a), s(b)),
            format!("atrim=start={}:end={},asetpts=PTS-STARTPTS", s(a), s(b)),
        )
    } else {
        ("null".into(), "anull".into())
    };
    let _ = writeln!(f, "[{base}]{vt}[vout];");
    let _ = write!(f, "[{alabel}]{at}[aout]");

    let codec_args = codec_args(es, w, h, fn_ as f64 / fd as f64, has_vt, has_hevc_vt, &mut notes)?;
    Ok(Compiled {
        input_args: inputs,
        filter: f,
        codec_args,
        expected_us: expected,
        width: w,
        height: h,
        fps_num: fn_,
        fps_den: fd,
        notes,
        loudness: loud,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::probe::AudioStream;
    use crate::timeline::*;

    fn info() -> MediaInfo {
        MediaInfo {
            container: "mov,mp4".into(),
            duration_us: 10_000_000,
            video_codec: "h264".into(),
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            variable_frame_rate: false,
            pix_fmt: None,
            keyframe_interval_us: None,
            audio: vec![AudioStream {
                audio_index: 0,
                stream_index: 1,
                codec: "aac".into(),
                channels: 2,
                sample_rate: 48000,
                title: None,
            }],
            chapters: vec![],
            size_bytes: 0,
            preview_native: true,
        }
    }

    fn setup(kind: JoinKind) -> (Timeline, Layout, HashMap<String, AssetRef>) {
        let parts = vec![
            Part {
                id: "p1".into(),
                asset_id: "a".into(),
                source_in_us: 1_000_000,
                source_out_us: 9_000_000,
                asset_duration_us: 10_000_000,
                speed: 1.0,
                volume: 1.0,
            },
            Part {
                id: "p2".into(),
                asset_id: "b".into(),
                source_in_us: 500_000,
                source_out_us: 9_500_000,
                asset_duration_us: 10_000_000,
                speed: 1.0,
                volume: 1.0,
            },
        ];
        let mut t = apply(
            &Timeline::default(),
            &Op::AddParts {
                parts,
                join: Join {
                    kind,
                    duration_us: 400_000,
                },
            },
        )
        .unwrap();
        t.fade_in_us = 1_000_000;
        t.fade_out_us = 1_000_000;
        let mut sp = HashMap::new();
        sp.insert(
            "a".to_string(),
            SpeechBounds {
                start_us: 1_400_000,
                end_us: 8_200_000,
            },
        );
        sp.insert(
            "b".to_string(),
            SpeechBounds {
                start_us: 900_000,
                end_us: 8_700_000,
            },
        );
        let l = compute_layout(&t, &sp);
        let mut assets = HashMap::new();
        assets.insert(
            "a".into(),
            AssetRef {
                path: "/x/12.1.mp4".into(),
                info: info(),
            },
        );
        assets.insert(
            "b".into(),
            AssetRef {
                path: "/x/12.2.mp4".into(),
                info: info(),
            },
        );
        (t, l, assets)
    }

    #[test]
    fn audio_cleanup_runs_before_loudness_in_both_graphs() {
        let (t, l, a) = setup(JoinKind::Cut);
        let es = ExportSettings {
            audio_cleanup: "voice".into(),
            loudness: "course".into(),
            ..Default::default()
        };
        let c = compile(&t, &l, &a, 0, &es, false, false).unwrap();
        let clean = c.filter.find("afftdn").expect("cleanup in render graph");
        assert!(clean < c.filter.find("[anorm]").unwrap());
        assert!(c.loudness.unwrap().measure_graph.contains("afftdn"), "measured after cleanup");
        let bad = ExportSettings {
            audio_cleanup: "gate".into(),
            ..Default::default()
        };
        assert!(compile(&t, &l, &a, 0, &bad, false, false).is_err());
    }

    #[test]
    fn transition_without_room_renders_as_in_place_dip() {
        let (t, _, a) = setup(JoinKind::Crossfade);
        // No speech evidence: the crossfade cannot overlap, so it dips in place.
        let l = compute_layout(&t, &HashMap::new());
        assert_eq!(l.joins[0].flash_us, 400_000);
        let c = compile(&t, &l, &a, 0, &ExportSettings::default(), true, true).unwrap();
        assert!(!c.filter.contains("xfade"));
        assert!(
            c.filter
                .contains("trim=duration=8.000000,fade=t=out:st=7.800000:d=0.200000:color=black")
        );
        assert!(c.filter.contains("trim=duration=9.000000,fade=t=in:st=0:d=0.200000:color=black"));
        assert_eq!(c.expected_us, 17_000_000, "no time removed");
    }

    #[test]
    fn crossfade_graph_offsets_match_layout() {
        let (t, l, a) = setup(JoinKind::Crossfade);
        let c = compile(&t, &l, &a, 0, &ExportSettings::default(), true, true).unwrap();
        assert!(c.filter.contains("xfade=transition=fade:duration=0.400000:offset=7.600000"));
        assert!(c.filter.contains("acrossfade=d=0.400000"));
        assert_eq!(c.expected_us, 8_000_000 + 9_000_000 - 400_000);
        assert!(
            c.filter.contains("afade=t=in:st=0:d=0.400000"),
            "audio fade-in clamped to lead padding"
        );
        assert!(c.filter.contains("fade=t=in:st=0:d=1.000000"));
        assert!(c.input_args.contains(&"1.000000".to_string()));
        assert!(c.codec_args.contains(&"h264_videotoolbox".to_string()));
    }

    #[test]
    fn cut_uses_concat_and_software_fallback() {
        let (t, l, a) = setup(JoinKind::Cut);
        let es = ExportSettings {
            encoder: "hardware".into(),
            ..Default::default()
        };
        let c = compile(&t, &l, &a, 0, &es, false, false).unwrap();
        assert!(c.filter.contains("concat=n=2:v=1:a=1"));
        assert!(c.codec_args.contains(&"libx264".to_string()));
        assert!(!c.notes.is_empty());
    }

    #[test]
    fn overlay_requires_raster_and_uses_enable_window() {
        let (mut t, _, a) = setup(JoinKind::Cut);
        let mut o = Overlay {
            id: "o1".into(),
            kind: OverlayKind::Text,
            name: "Title".into(),
            track: 0,
            start_us: 2_000_000,
            end_us: 6_000_000,
            x: 0.1,
            y: 0.7,
            w: 0.5,
            h: 0.1,
            opacity: 1.0,
            anim_in: Anim {
                kind: AnimKind::SlideUp,
                duration_us: 500_000,
            },
            anim_out: Anim {
                kind: AnimKind::Fade,
                duration_us: 500_000,
            },
            style: serde_json::json!({}),
            text: Some("Bean Scopes".into()),
            image_path: None,
            raster_path: None,
            clip: None,
        };
        t.overlays.push(o.clone());
        let l = compute_layout(&t, &HashMap::new());
        assert!(compile(&t, &l, &a, 0, &ExportSettings::default(), true, true).is_err());
        o.raster_path = Some("/tmp/o1.png".into());
        t.overlays[0] = o;
        let c = compile(&t, &l, &a, 0, &ExportSettings::default(), true, true).unwrap();
        assert!(c.filter.contains("enable='between(t,2.000000,6.000000)'"));
        assert!(c.filter.contains("fade=t=in:st=2.000000:d=0.500000:alpha=1"));
        assert!(c.filter.contains("fade=t=out:st=5.500000:d=0.500000:alpha=1"));
        assert!(c.filter.contains("y='756+(1-(1-pow(1-clip((t-2.000000)/0.500000,0,1),3)))*54'"));
    }

    #[test]
    fn hidden_tracks_pop_slides_and_part_volume_compile() {
        let (mut t, _, a) = setup(JoinKind::Cut);
        let mk = |id: &str, track: u32, ain: AnimKind, aout: AnimKind| Overlay {
            id: id.into(),
            kind: OverlayKind::Text,
            name: id.into(),
            track,
            start_us: 1_000_000,
            end_us: 3_000_000,
            x: 0.1,
            y: 0.1,
            w: 0.5,
            h: 0.1,
            opacity: 1.0,
            anim_in: Anim {
                kind: ain,
                duration_us: 500_000,
            },
            anim_out: Anim {
                kind: aout,
                duration_us: 500_000,
            },
            style: serde_json::json!({}),
            text: Some(id.into()),
            image_path: None,
            raster_path: Some(format!("/tmp/{id}.png")),
            clip: None,
        };
        t.overlays.push(mk("shown", 0, AnimKind::Pop, AnimKind::SlideDown));
        t.overlays.push(mk("hidden", 1, AnimKind::SlideRight, AnimKind::Fade));
        t.tracks = vec![
            crate::timeline::OverlayTrack::default(),
            crate::timeline::OverlayTrack {
                name: "x".into(),
                hidden: true,
                locked: false,
            },
        ];
        t.parts[0].volume = 0.5;
        let l = compute_layout(&t, &HashMap::new());
        let c = compile(&t, &l, &a, 0, &ExportSettings::default(), true, true).unwrap();
        assert!(c.input_args.iter().any(|i| i == "/tmp/shown.png"));
        assert!(!c.input_args.iter().any(|i| i == "/tmp/hidden.png"), "hidden track exported");
        // Pop: springy scale from 50% (ease-out-back), evaluated per frame.
        assert!(c.filter.contains("(0.5+0.5*(1+2.70158*pow((clip((t-1.000000)/0.500000,0,1)-1),3)"));
        assert!(c.filter.contains(":eval=frame"));
        // Slide down on the way out: y grows.
        assert!(c.filter.contains("+pow(clip((t-2.500000)/0.500000,0,1),3)*54"));
        assert!(c.filter.contains(",volume=0.5000"));
    }

    #[test]
    fn video_clips_play_at_output_time_with_their_audio_and_hidden_tracks_stay_out() {
        let (mut t, _, a) = setup(JoinKind::Cut);
        let clip = |id: &str, track: u32, volume: f64| Overlay {
            id: id.into(),
            kind: OverlayKind::Video,
            name: id.into(),
            track,
            start_us: 2_000_000,
            end_us: 5_000_000,
            x: 0.6,
            y: 0.6,
            w: 0.3,
            h: 0.3,
            opacity: 1.0,
            anim_in: Anim {
                kind: AnimKind::Fade,
                duration_us: 300_000,
            },
            anim_out: Anim {
                kind: AnimKind::None,
                duration_us: 0,
            },
            style: serde_json::json!({}),
            text: None,
            image_path: None,
            raster_path: None,
            clip: Some(crate::timeline::VideoClipSource {
                path: format!("/clips/{id}.mp4"),
                source_in_us: 10_000_000,
                media_duration_us: 60_000_000,
                volume,
                has_audio: true,
            }),
        };
        t.overlays.push(clip("broll", 0, 0.5));
        t.overlays.push(clip("muted", 0, 0.0));
        t.overlays.push(clip("gone", 1, 1.0));
        t.music.push(crate::timeline::MusicClip {
            id: "m".into(),
            path: "/music/hidden.mp3".into(),
            name: "hidden.mp3".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 3_000_000,
            asset_duration_us: 3_000_000,
            volume: 0.2,
            fade_in_us: 0,
            fade_out_us: 0,
            track: 1,
        });
        t.tracks = vec![
            crate::timeline::OverlayTrack::default(),
            crate::timeline::OverlayTrack {
                name: "off".into(),
                hidden: true,
                locked: false,
            },
        ];
        let l = compute_layout(&t, &HashMap::new());
        let c = compile(&t, &l, &a, 0, &ExportSettings::default(), true, true).unwrap();
        let i = c.input_args.iter().position(|x| x == "/clips/broll.mp4").unwrap();
        assert_eq!(&c.input_args[i - 5..i], ["-ss", "10.000000", "-t", "3.000000", "-i"]);
        assert!(!c.input_args.iter().any(|x| x == "/clips/gone.mp4"), "hidden track exported");
        assert!(
            !c.input_args.iter().any(|x| x == "/music/hidden.mp3"),
            "hidden track audio exported"
        );
        // Frames are placed at output time and animated like any overlay.
        assert!(c.filter.contains("setpts=PTS-STARTPTS+2.000000/TB,fps="));
        assert!(c.filter.contains("fade=t=in:st=2.000000:d=0.300000:alpha=1"));
        // Only the clip with volume > 0 is heard, delayed to its start.
        assert!(c.filter.contains(&format!("[{}:a:0]asetpts", t.parts.len())));
        assert!(c.filter.contains("volume=0.5000,adelay=2000:all=1"));
        assert!(!c.filter.contains(&format!("[{}:a:0]", t.parts.len() + 1)), "muted clip mixed");
        assert!(c.filter.contains("amix=inputs=2"));
    }

    #[test]
    fn music_is_placed_faded_and_mixed_under_the_lecture() {
        let (mut t, _, a) = setup(JoinKind::Cut);
        let l0 = compute_layout(&t, &HashMap::new());
        let total = l0.total_us;
        t.music.push(crate::timeline::MusicClip {
            id: "m1".into(),
            path: "/music/bed.mp3".into(),
            name: "bed.mp3".into(),
            start_us: 2_000_000,
            source_in_us: 5_000_000,
            duration_us: total * 2, // longer than the lecture: clamped
            asset_duration_us: total * 3,
            volume: 0.2,
            fade_in_us: 1_000_000,
            fade_out_us: 2_000_000,
            track: 0,
        });
        let l = compute_layout(&t, &HashMap::new());
        let c = compile(&t, &l, &a, 0, &ExportSettings::default(), true, true).unwrap();
        let i = c.input_args.iter().position(|x| x == "/music/bed.mp3").unwrap();
        assert_eq!(c.input_args[i - 5], "-ss");
        assert_eq!(c.input_args[i - 4], "5.000000");
        assert_eq!(c.input_args[i - 2], s(total - 2_000_000), "clamped to the lecture end");
        assert!(c.filter.contains("volume=0.2000,afade=t=in:st=0:d=1.000000"));
        assert!(c.filter.contains("adelay=2000:all=1"));
        assert!(c.filter.contains("amix=inputs=2:duration=first:normalize=0"));
        assert!(c.filter.contains("[amusic]anull[aout]"));
        // Without music the lecture audio goes straight out.
        t.music.clear();
        let c2 = compile(
            &t,
            &compute_layout(&t, &HashMap::new()),
            &a,
            0,
            &ExportSettings::default(),
            true,
            true,
        )
        .unwrap();
        assert!(c2.filter.contains("[abase]anull[aout]") && !c2.filter.contains("amix"));
    }

    #[test]
    fn sizes_preserve_aspect() {
        let es = ExportSettings {
            resolution: "720p".into(),
            ..Default::default()
        };
        assert_eq!(target_size(&es, &info()).unwrap(), (1280, 720));
    }
}
