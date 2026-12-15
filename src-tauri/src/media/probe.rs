//! FFprobe adapter: streams, duration, frame rate, keyframe interval and chapters.

use crate::error::{AppError, AppResult};
use crate::tools::Tools;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioStream {
    /// Index among audio streams (for `-map 0:a:N`).
    pub audio_index: usize,
    pub stream_index: i64,
    pub codec: String,
    pub channels: i64,
    pub sample_rate: i64,
    pub title: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub start_us: i64,
    pub end_us: i64,
    pub title: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub container: String,
    pub duration_us: i64,
    pub video_codec: String,
    pub width: i64,
    pub height: i64,
    pub fps_num: i64,
    pub fps_den: i64,
    pub variable_frame_rate: bool,
    pub pix_fmt: Option<String>,
    pub keyframe_interval_us: Option<i64>,
    pub audio: Vec<AudioStream>,
    pub chapters: Vec<Chapter>,
    pub size_bytes: u64,
    /// Formats the macOS WebView can play directly.
    pub preview_native: bool,
}

impl MediaInfo {
    pub fn fps(&self) -> f64 {
        if self.fps_den == 0 {
            30.0
        } else {
            self.fps_num as f64 / self.fps_den as f64
        }
    }
}

fn parse_rate(s: &str) -> (i64, i64) {
    let mut it = s.split('/');
    let n = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let d = it.next().and_then(|v| v.parse().ok()).unwrap_or(1);
    (n, d)
}

fn secs_to_us(v: Option<&Value>) -> Option<i64> {
    v.and_then(|x| x.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .map(|s| (s * 1_000_000.0).round() as i64)
}

pub fn parse(json: &Value, size_bytes: u64) -> AppResult<MediaInfo> {
    let streams = json["streams"].as_array().cloned().unwrap_or_default();
    let video = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"].as_i64().unwrap_or(0) == 0)
        .ok_or_else(|| AppError::UnsupportedMedia("No video stream found".into()))?;
    let (rn, rd) = parse_rate(video["r_frame_rate"].as_str().unwrap_or("0/1"));
    let (an, ad) = parse_rate(video["avg_frame_rate"].as_str().unwrap_or("0/1"));
    let vfr = an > 0 && ad > 0 && rn > 0 && rd > 0 && (an * rd != rn * ad);
    let (fps_num, fps_den) = if an > 0 && ad > 0 { (an, ad) } else { (rn, rd.max(1)) };
    let duration_us = secs_to_us(json["format"].get("duration"))
        .or_else(|| secs_to_us(video.get("duration")))
        .ok_or_else(|| AppError::UnsupportedMedia("Could not read media duration".into()))?;
    if duration_us <= 0 {
        return Err(AppError::UnsupportedMedia("Media has zero duration".into()));
    }
    let audio = streams
        .iter()
        .filter(|s| s["codec_type"] == "audio")
        .enumerate()
        .map(|(i, s)| AudioStream {
            audio_index: i,
            stream_index: s["index"].as_i64().unwrap_or(0),
            codec: s["codec_name"].as_str().unwrap_or("?").to_string(),
            channels: s["channels"].as_i64().unwrap_or(0),
            sample_rate: s["sample_rate"].as_str().and_then(|v| v.parse().ok()).unwrap_or(0),
            title: s["tags"]["title"].as_str().or(s["tags"]["name"].as_str()).map(|t| t.to_string()),
        })
        .collect();
    let chapters = json["chapters"]
        .as_array()
        .map(|cs| {
            cs.iter()
                .map(|c| Chapter {
                    start_us: secs_to_us(c.get("start_time")).unwrap_or(0),
                    end_us: secs_to_us(c.get("end_time")).unwrap_or(0),
                    title: c["tags"]["title"].as_str().map(|t| t.to_string()),
                })
                .collect()
        })
        .unwrap_or_default();
    let container = json["format"]["format_name"].as_str().unwrap_or("").to_string();
    let video_codec = video["codec_name"].as_str().unwrap_or("?").to_string();
    let preview_native = (container.contains("mp4") || container.contains("mov")) && matches!(video_codec.as_str(), "h264" | "hevc");
    Ok(MediaInfo {
        container,
        duration_us,
        video_codec,
        width: video["width"].as_i64().unwrap_or(0),
        height: video["height"].as_i64().unwrap_or(0),
        fps_num,
        fps_den,
        variable_frame_rate: vfr,
        pix_fmt: video["pix_fmt"].as_str().map(|s| s.to_string()),
        keyframe_interval_us: None,
        audio,
        chapters,
        size_bytes,
        preview_native,
    })
}

/// Keyframe spacing from the first 30 s (cheap estimate for stream-copy eligibility).
fn keyframe_interval(tools: &Tools, path: &Path) -> Option<i64> {
    let out = crate::tools::cmd(&tools.ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-skip_frame",
            "nokey",
            "-read_intervals",
            "%+30",
            "-show_entries",
            "frame=pts_time",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .ok()?;
    let times: Vec<f64> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.trim().trim_end_matches(',').parse().ok())
        .collect();
    if times.len() < 2 {
        return None;
    }
    let gaps: Vec<f64> = times.windows(2).map(|w| w[1] - w[0]).collect();
    Some((gaps.iter().sum::<f64>() / gaps.len() as f64 * 1_000_000.0).round() as i64)
}

/// Duration of an audio file (music); refuses files without an audio stream.
pub fn probe_audio(tools: &Tools, path: &Path) -> AppResult<i64> {
    let out = crate::tools::cmd(&tools.ffprobe)
        .args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"])
        .arg(path)
        .output()
        .map_err(|e| AppError::ToolFailed(format!("ffprobe: {e}")))?;
    if !out.status.success() {
        return Err(AppError::UnsupportedMedia(format!("Cannot read {}", path.display())));
    }
    let json: Value = serde_json::from_slice(&out.stdout)?;
    parse_audio_duration(&json)
}

pub fn parse_audio_duration(json: &Value) -> AppResult<i64> {
    let streams = json["streams"].as_array().cloned().unwrap_or_default();
    let audio = streams
        .iter()
        .find(|s| s["codec_type"] == "audio")
        .ok_or_else(|| AppError::UnsupportedMedia("No audio found in this file".into()))?;
    let d = secs_to_us(json["format"].get("duration"))
        .or_else(|| secs_to_us(audio.get("duration")))
        .ok_or_else(|| AppError::UnsupportedMedia("Could not read the audio length".into()))?;
    if d <= 0 {
        return Err(AppError::UnsupportedMedia("Audio has zero length".into()));
    }
    Ok(d)
}

pub fn probe(tools: &Tools, path: &Path) -> AppResult<MediaInfo> {
    let meta = std::fs::metadata(path).map_err(|e| AppError::NotFound(format!("{}: {e}", path.display())))?;
    let out = crate::tools::cmd(&tools.ffprobe)
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            "-show_chapters",
        ])
        .arg(path)
        .output()
        .map_err(|e| AppError::ToolFailed(format!("ffprobe: {e}")))?;
    if !out.status.success() {
        return Err(AppError::UnsupportedMedia(format!(
            "Cannot read {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let json: Value = serde_json::from_slice(&out.stdout)?;
    let mut info = parse(&json, meta.len())?;
    info.keyframe_interval_us = keyframe_interval(tools, path);
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_duration_needs_an_audio_stream() {
        let ok: Value = serde_json::from_str(r#"{"streams":[{"codec_type":"audio"}],"format":{"duration":"12.5"}}"#).unwrap();
        assert_eq!(parse_audio_duration(&ok).unwrap(), 12_500_000);
        let none: Value = serde_json::from_str(r#"{"streams":[{"codec_type":"video"}],"format":{"duration":"3"}}"#).unwrap();
        assert!(parse_audio_duration(&none).is_err());
    }

    #[test]
    fn parses_obs_like_output() {
        let j: Value = serde_json::from_str(r#"{
          "streams":[
            {"index":0,"codec_type":"video","codec_name":"h264","width":1920,"height":1080,"r_frame_rate":"30/1","avg_frame_rate":"30/1","pix_fmt":"yuv420p","disposition":{"attached_pic":0}},
            {"index":1,"codec_type":"audio","codec_name":"aac","channels":2,"sample_rate":"48000","tags":{"name":"Track1"}},
            {"index":2,"codec_type":"audio","codec_name":"aac","channels":1,"sample_rate":"48000","tags":{"title":"Mic"}}
          ],
          "chapters":[{"start_time":"10.5","end_time":"20.0","tags":{"title":"retake"}}],
          "format":{"format_name":"mov,mp4,m4a,3gp,3g2,mj2","duration":"516.433333"}}"#).unwrap();
        let m = parse(&j, 10).unwrap();
        assert_eq!(m.duration_us, 516_433_333);
        assert_eq!(m.fps(), 30.0);
        assert!(!m.variable_frame_rate);
        assert_eq!(m.audio.len(), 2);
        assert_eq!(m.audio[1].audio_index, 1);
        assert_eq!(m.audio[0].title.as_deref(), Some("Track1"));
        assert_eq!(m.chapters[0].start_us, 10_500_000);
        assert!(m.preview_native);
    }

    #[test]
    fn rejects_audio_only() {
        let j: Value = serde_json::from_str(r#"{"streams":[{"codec_type":"audio"}],"format":{"duration":"3"}}"#).unwrap();
        assert!(parse(&j, 0).is_err());
    }

    #[test]
    fn detects_vfr_and_mkv() {
        let j: Value = serde_json::from_str(r#"{"streams":[{"codec_type":"video","codec_name":"h264","r_frame_rate":"60/1","avg_frame_rate":"30000/1001"}],"format":{"format_name":"matroska,webm","duration":"3"}}"#).unwrap();
        let m = parse(&j, 0).unwrap();
        assert!(m.variable_frame_rate);
        assert!(!m.preview_native);
    }
}
