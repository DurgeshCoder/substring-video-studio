//! Runs a compiled export: temp output → progress → validation → atomic rename.
//! Never claims success before validation passes (AGENTS rule 6).

use super::compile::Compiled;
use crate::error::{AppError, AppResult};
use crate::tools::Tools;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::watch;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Validation {
    pub ok: bool,
    pub expected_us: i64,
    pub video_duration_us: i64,
    pub audio_duration_us: i64,
    pub width: i64,
    pub height: i64,
    pub video_codec: String,
    pub audio_codec: String,
    pub decode_checked: bool,
    pub problems: Vec<String>,
    /// Measured output loudness when normalization was requested.
    #[serde(default)]
    pub loudness: Option<super::loudness::LoudnessReport>,
}

pub fn temp_path_for(dest: &Path) -> PathBuf {
    let stem = dest
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "export".into());
    let ext = dest
        .extension()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "mp4".into());
    dest.with_file_name(format!(".{stem}.partial-{}.{ext}", uuid::Uuid::new_v4().simple()))
}

async fn run_with_progress(
    mut cmd: Command,
    total_us: i64,
    on_progress: &(dyn Fn(f64) + Send + Sync),
    cancel: &mut watch::Receiver<bool>,
) -> AppResult<String> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|e| AppError::ToolFailed(format!("ffmpeg: {e}")))?;
    let stdout = child.stdout.take().ok_or_else(|| AppError::ToolFailed("no stdout".into()))?;
    let mut stderr = child.stderr.take().ok_or_else(|| AppError::ToolFailed("no stderr".into()))?;
    let err_task = tokio::spawn(async move {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s).await;
        s
    });
    let mut lines = BufReader::new(stdout).lines();
    loop {
        tokio::select! {
            line = lines.next_line() => {
                match line? {
                    Some(l) => {
                        if let Some(v) = l.strip_prefix("out_time_us=").and_then(|v| v.trim().parse::<i64>().ok())
                            && total_us > 0
                        {
                            on_progress((v as f64 / total_us as f64).clamp(0.0, 1.0));
                        }
                    }
                    None => break,
                }
            }
            _ = cancel.changed() => {
                if *cancel.borrow() {
                    let _ = child.kill().await;
                    return Err(AppError::Cancelled);
                }
            }
        }
    }
    let status = child.wait().await?;
    let err = err_task.await.unwrap_or_default();
    if !status.success() {
        let tail: Vec<&str> = err.lines().rev().take(8).collect();
        return Err(AppError::ToolFailed(format!(
            "ffmpeg failed: {}",
            tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
        )));
    }
    Ok(err)
}

pub async fn render(
    tools: &Tools,
    c: &Compiled,
    filter_path: &Path,
    tmp: &Path,
    on_progress: &(dyn Fn(f64) + Send + Sync),
    cancel: &mut watch::Receiver<bool>,
) -> AppResult<()> {
    render_with(tools, c, filter_path, Embeds::default(), tmp, on_progress, cancel).await
}

/// `chapters`: optional FFMETADATA file whose chapters are written into the output.
/// Extra tracks written into the output: chapters (FFMETADATA) and a soft caption track (SRT → mov_text).
#[derive(Default, Clone, Copy)]
pub struct Embeds<'a> {
    pub chapters: Option<&'a Path>,
    /// (SRT file, ISO 639-2 language such as "eng" / "hin" / "und")
    pub captions: Option<(&'a Path, &'a str)>,
}

pub async fn render_with(
    tools: &Tools,
    c: &Compiled,
    filter_path: &Path,
    embeds: Embeds<'_>,
    tmp: &Path,
    on_progress: &(dyn Fn(f64) + Send + Sync),
    cancel: &mut watch::Receiver<bool>,
) -> AppResult<()> {
    let mut cmd = crate::tools::cmd_async(&tools.ffmpeg);
    cmd.args(["-hide_banner", "-nostdin", "-y"]);
    cmd.args(&c.input_args);
    let mut next_input = c.input_args.iter().filter(|a| *a == "-i").count();
    let meta_index = embeds.chapters.map(|m| {
        cmd.args(["-f", "ffmetadata", "-i"]).arg(m);
        next_input += 1;
        next_input - 1
    });
    let subs_index = embeds.captions.map(|(srt, _)| {
        cmd.args(["-f", "srt", "-i"]).arg(srt);
        next_input += 1;
        next_input - 1
    });
    cmd.arg("-/filter_complex").arg(filter_path);
    cmd.args(["-map", "[vout]", "-map", "[aout]"]);
    if let Some(si) = subs_index {
        cmd.args(["-map".to_string(), format!("{si}:s:0")]);
    }
    match meta_index {
        Some(mi) => cmd.args(["-map_chapters".to_string(), mi.to_string()]),
        None => cmd.args(["-map_chapters", "-1"]),
    };
    cmd.args(&c.codec_args);
    if let Some((_, lang)) = embeds.captions {
        let lang: String = lang.chars().filter(|c| c.is_ascii_lowercase()).take(3).collect();
        cmd.args(["-c:s", "mov_text", "-metadata:s:s:0"]).arg(format!("language={lang}"));
        cmd.args(["-disposition:s:0", "0"]);
    }
    cmd.args(["-progress", "pipe:1", "-nostats"]);
    cmd.arg(tmp);
    match run_with_progress(cmd, c.expected_us, on_progress, cancel).await {
        Ok(_) => Ok(()),
        Err(e) => {
            let _ = tokio::fs::remove_file(tmp).await;
            Err(e)
        }
    }
}

/// Loudness pass 1: decodes only the parts' audio through the same joins and
/// measures the result. Writes the graph next to `graph_path`'s siblings.
pub async fn measure_loudness(
    tools: &Tools,
    l: &super::compile::Loudness,
    graph_path: &Path,
    total_us: i64,
    on_progress: &(dyn Fn(f64) + Send + Sync),
    cancel: &mut watch::Receiver<bool>,
) -> AppResult<Option<super::loudness::LoudnessMeasure>> {
    tokio::fs::write(graph_path, &l.measure_graph).await?;
    let mut cmd = crate::tools::cmd_async(&tools.ffmpeg);
    cmd.args(["-hide_banner", "-nostdin", "-vn"]);
    cmd.args(&l.measure_inputs);
    cmd.arg("-/filter_complex").arg(graph_path);
    cmd.args(["-map", "[ameas]", "-f", "null", "-progress", "pipe:1", "-nostats", "-"]);
    let r = run_with_progress(cmd, total_us, on_progress, cancel).await;
    let _ = tokio::fs::remove_file(graph_path).await;
    super::loudness::parse_measure(&r?)
}

/// Measures the first audio stream of a rendered file (post-render check).
pub async fn measure_file_loudness(
    tools: &Tools,
    file: &Path,
    t: &super::loudness::LoudnessTarget,
    total_us: i64,
    on_progress: &(dyn Fn(f64) + Send + Sync),
    cancel: &mut watch::Receiver<bool>,
) -> AppResult<Option<super::loudness::LoudnessMeasure>> {
    let mut cmd = crate::tools::cmd_async(&tools.ffmpeg);
    cmd.args(["-hide_banner", "-nostdin", "-vn", "-i"])
        .arg(file)
        .args(["-map", "0:a:0", "-af", &super::loudness::measure_filter(t)])
        .args(["-f", "null", "-progress", "pipe:1", "-nostats", "-"]);
    super::loudness::parse_measure(&run_with_progress(cmd, total_us, on_progress, cancel).await?)
}

pub async fn validate(
    tools: &Tools,
    file: &Path,
    expected_us: i64,
    fps: f64,
    full_decode: bool,
    on_progress: &(dyn Fn(f64) + Send + Sync),
    cancel: &mut watch::Receiver<bool>,
) -> AppResult<Validation> {
    let out = crate::tools::cmd_async(&tools.ffprobe)
        .args(["-v", "error", "-print_format", "json", "-show_streams", "-show_format"])
        .arg(file)
        .output()
        .await?;
    let j: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
    let streams = j["streams"].as_array().cloned().unwrap_or_default();
    let v = streams.iter().find(|s| s["codec_type"] == "video");
    let a = streams.iter().find(|s| s["codec_type"] == "audio");
    let dur = |s: Option<&serde_json::Value>| {
        s.and_then(|x| x["duration"].as_str())
            .and_then(|d| d.parse::<f64>().ok())
            .map(|d| (d * 1e6).round() as i64)
            .unwrap_or(0)
    };
    let mut val = Validation {
        ok: false,
        expected_us,
        video_duration_us: dur(v),
        audio_duration_us: dur(a),
        width: v.and_then(|x| x["width"].as_i64()).unwrap_or(0),
        height: v.and_then(|x| x["height"].as_i64()).unwrap_or(0),
        video_codec: v.and_then(|x| x["codec_name"].as_str()).unwrap_or("").into(),
        audio_codec: a.and_then(|x| x["codec_name"].as_str()).unwrap_or("").into(),
        decode_checked: false,
        problems: vec![],
        loudness: None,
    };
    if v.is_none() {
        val.problems.push("No video stream in output".into());
    }
    if a.is_none() {
        val.problems.push("No audio stream in output".into());
    }
    let frame_us = (1e6 / fps.max(1.0)) as i64;
    let tol = (2 * frame_us).max(50_000);
    if (val.video_duration_us - expected_us).abs() > tol {
        val.problems.push(format!(
            "Video duration {:.3} s differs from expected {:.3} s",
            val.video_duration_us as f64 / 1e6,
            expected_us as f64 / 1e6
        ));
    }
    if a.is_some() && (val.audio_duration_us - val.video_duration_us).abs() > 100_000 {
        val.problems.push(format!(
            "Audio ({:.3} s) and video ({:.3} s) lengths differ by more than 100 ms",
            val.audio_duration_us as f64 / 1e6,
            val.video_duration_us as f64 / 1e6
        ));
    }
    if full_decode && val.problems.is_empty() {
        let mut cmd = crate::tools::cmd_async(&tools.ffmpeg);
        cmd.args(["-hide_banner", "-nostdin", "-v", "error", "-i"])
            .arg(file)
            .args(["-f", "null", "-progress", "pipe:1", "-nostats", "-"]);
        let errs = run_with_progress(cmd, expected_us, on_progress, cancel).await?;
        val.decode_checked = true;
        let real: Vec<&str> = errs.lines().filter(|l| !l.trim().is_empty()).collect();
        if !real.is_empty() {
            val.problems.push(format!(
                "Decode errors: {}",
                real.into_iter().take(3).collect::<Vec<_>>().join(" | ")
            ));
        }
    }
    val.ok = val.problems.is_empty();
    Ok(val)
}

/// Refuses to write over a source file or an existing file without consent.
pub fn check_destination(dest: &Path, sources: &[PathBuf], overwrite: bool) -> AppResult<()> {
    if dest.as_os_str().is_empty() {
        return Err(AppError::Invalid("Choose an output file".into()));
    }
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| AppError::Invalid("Output needs a folder".into()))?;
    if !parent.is_dir() {
        return Err(AppError::Invalid(format!("Folder does not exist: {}", parent.display())));
    }
    let canon_parent = parent.canonicalize()?;
    let canon_dest = canon_parent.join(
        dest.file_name()
            .ok_or_else(|| AppError::Invalid("Output needs a file name".into()))?,
    );
    for s in sources {
        if let Ok(cs) = s.canonicalize()
            && cs == canon_dest
        {
            return Err(AppError::Invalid(
                "The output would overwrite a source recording. Choose another name.".into(),
            ));
        }
    }
    if canon_dest.exists() && !overwrite {
        return Err(AppError::Invalid(
            "A file with this name already exists. Confirm overwrite or choose another name.".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_source_alias_and_existing_without_consent() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("12.1.mp4");
        std::fs::write(&src, b"x").unwrap();
        assert!(check_destination(&src, std::slice::from_ref(&src), true).is_err());
        let other = dir.path().join("out.mp4");
        std::fs::write(&other, b"y").unwrap();
        assert!(check_destination(&other, std::slice::from_ref(&src), false).is_err());
        assert!(check_destination(&other, std::slice::from_ref(&src), true).is_ok());
        assert!(check_destination(&dir.path().join("new.mp4"), &[src], false).is_ok());
    }

    #[test]
    fn temp_path_is_hidden_sibling() {
        let t = temp_path_for(Path::new("/a/b/Lecture.mp4"));
        assert_eq!(t.parent().unwrap(), Path::new("/a/b"));
        assert!(t.file_name().unwrap().to_string_lossy().starts_with(".Lecture.partial-"));
    }
}
