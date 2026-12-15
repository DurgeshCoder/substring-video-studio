//! EBU R128 loudness normalization for exports (two-pass ffmpeg `loudnorm`).
//!
//! Pass 1 measures the joined lecture audio (an audio-only graph of the same
//! parts and joins the render uses). Pass 2 applies `loudnorm` with those
//! measurements, before the lecture fades, so fades stay intact. After the
//! render, the output file is measured again and reported; exports are never
//! called normalized without that measurement.

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};

/// Target integrated loudness (LUFS), true peak (dBTP) and loudness range (LU).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoudnessTarget {
    pub i: f64,
    pub tp: f64,
    pub lra: f64,
}

/// Export presets. Conservative LRA values keep the voice natural (no heavy
/// compression); only the podcast preset narrows the range a little.
pub fn target(preset: &str) -> AppResult<Option<LoudnessTarget>> {
    Ok(match preset {
        "" | "off" => None,
        "youtube" => Some(LoudnessTarget {
            i: -14.0,
            tp: -1.0,
            lra: 11.0,
        }),
        "course" => Some(LoudnessTarget {
            i: -16.0,
            tp: -1.5,
            lra: 11.0,
        }),
        "podcast" => Some(LoudnessTarget {
            i: -16.0,
            tp: -1.0,
            lra: 7.0,
        }),
        o => return Err(AppError::Invalid(format!("Unknown loudness preset {o}"))),
    })
}

/// `loudnorm` first-pass measurements (print_format=json).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoudnessMeasure {
    pub input_i: f64,
    pub input_tp: f64,
    pub input_lra: f64,
    pub input_thresh: f64,
    pub target_offset: f64,
}

/// Outcome of the post-render check, stored with the export validation.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoudnessReport {
    pub target: LoudnessTarget,
    /// Joined lecture before normalization; None when it was silent.
    pub source: Option<LoudnessMeasure>,
    pub output_i: Option<f64>,
    pub output_tp: Option<f64>,
    /// Output within ±1 LU of the target and at or under the true-peak ceiling (+0.5 dB tolerance).
    pub within_tolerance: bool,
    pub note: Option<String>,
}

/// Extracts the last `loudnorm` JSON block from ffmpeg's stderr. Silent audio
/// measures as `-inf`: returns None (nothing to normalize).
pub fn parse_measure(stderr: &str) -> AppResult<Option<LoudnessMeasure>> {
    let start = stderr
        .rfind("\"input_i\"")
        .and_then(|i| stderr[..i].rfind('{'))
        .ok_or_else(|| AppError::ToolFailed("Loudness measurement produced no result".into()))?;
    let end = stderr[start..]
        .find('}')
        .map(|e| start + e + 1)
        .ok_or_else(|| AppError::ToolFailed("Loudness measurement truncated".into()))?;
    let v: serde_json::Value =
        serde_json::from_str(&stderr[start..end]).map_err(|e| AppError::ToolFailed(format!("Loudness measurement unreadable: {e}")))?;
    let num = |k: &str| -> Option<f64> { v[k].as_str().and_then(|s| s.trim().parse::<f64>().ok()).filter(|x| x.is_finite()) };
    Ok(match (num("input_i"), num("input_tp"), num("input_lra"), num("input_thresh")) {
        (Some(i), Some(tp), Some(lra), Some(th)) => Some(LoudnessMeasure {
            input_i: i,
            input_tp: tp,
            input_lra: lra,
            input_thresh: th,
            target_offset: num("target_offset").unwrap_or(0.0),
        }),
        _ => None,
    })
}

/// Single-pass filter (used for the measurement pass and as the placeholder
/// the second pass replaces). Always followed by a resample: loudnorm works at 192 kHz.
pub fn measure_filter(t: &LoudnessTarget) -> String {
    format!("loudnorm=I={:.1}:TP={:.1}:LRA={:.1}:print_format=json", t.i, t.tp, t.lra)
}

pub fn placeholder(t: &LoudnessTarget) -> String {
    format!("loudnorm=I={:.1}:TP={:.1}:LRA={:.1},aresample=48000", t.i, t.tp, t.lra)
}

/// Second-pass filter. `linear=true` applies one gain when the measurements
/// allow it (keeps the voice natural); ffmpeg falls back to dynamic otherwise.
pub fn apply_filter(t: &LoudnessTarget, m: Option<&LoudnessMeasure>) -> String {
    match m {
        None => "anull".into(),
        Some(m) => format!(
            "loudnorm=I={:.1}:TP={:.1}:LRA={:.1}:measured_I={:.2}:measured_TP={:.2}:measured_LRA={:.2}:measured_thresh={:.2}:offset={:.2}:linear=true,aresample=48000",
            t.i, t.tp, t.lra, m.input_i, m.input_tp, m.input_lra, m.input_thresh, m.target_offset
        ),
    }
}

pub fn report(t: LoudnessTarget, source: Option<LoudnessMeasure>, output: Option<LoudnessMeasure>) -> LoudnessReport {
    let (oi, otp) = (output.map(|o| o.input_i), output.map(|o| o.input_tp));
    let note = if source.is_none() {
        Some("The lecture audio is silent; loudness was left unchanged.".into())
    } else {
        None
    };
    let within = match (source, oi, otp) {
        (None, _, _) => true,
        (Some(_), Some(i), Some(tp)) => (i - t.i).abs() <= 1.0 && tp <= t.tp + 0.5,
        _ => false,
    };
    LoudnessReport {
        target: t,
        source,
        output_i: oi,
        output_tp: otp,
        within_tolerance: within,
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[Parsed_loudnorm_0 @ 0x1]
{
	"input_i" : "-18.88",
	"input_tp" : "-14.79",
	"input_lra" : "0.00",
	"input_thresh" : "-28.88",
	"output_i" : "-16.01",
	"output_tp" : "-11.91",
	"output_lra" : "0.10",
	"output_thresh" : "-26.01",
	"normalization_type" : "dynamic",
	"target_offset" : "0.01"
}
[out#0/null @ 0x2] video:0KiB"#;

    #[test]
    fn parses_ffmpeg_json_block() {
        let m = parse_measure(SAMPLE).unwrap().unwrap();
        assert_eq!(m.input_i, -18.88);
        assert_eq!(m.input_tp, -14.79);
        assert_eq!(m.input_thresh, -28.88);
        assert_eq!(m.target_offset, 0.01);
    }

    #[test]
    fn silent_audio_is_not_normalized() {
        let s = SAMPLE.replace("\"-18.88\"", "\"-inf\"").replace("\"-14.79\"", "\"-inf\"");
        assert!(parse_measure(&s).unwrap().is_none());
        let t = target("course").unwrap().unwrap();
        assert_eq!(apply_filter(&t, None), "anull");
        let r = report(t, None, None);
        assert!(r.within_tolerance && r.note.is_some());
    }

    #[test]
    fn missing_block_is_an_error_not_a_pass() {
        assert!(parse_measure("ffmpeg: nothing here").is_err());
    }

    #[test]
    fn presets_and_second_pass_filter() {
        assert!(target("off").unwrap().is_none());
        assert!(target("loud").is_err());
        let t = target("youtube").unwrap().unwrap();
        assert_eq!((t.i, t.tp), (-14.0, -1.0));
        let m = parse_measure(SAMPLE).unwrap().unwrap();
        let f = apply_filter(&t, Some(&m));
        assert!(f.starts_with("loudnorm=I=-14.0:TP=-1.0:LRA=11.0:measured_I=-18.88"));
        assert!(f.contains("linear=true") && f.ends_with("aresample=48000"));
    }

    #[test]
    fn tolerance_check() {
        let t = target("course").unwrap().unwrap();
        let m = parse_measure(SAMPLE).unwrap();
        let ok = LoudnessMeasure {
            input_i: -16.4,
            input_tp: -1.4,
            ..m.unwrap()
        };
        assert!(report(t, m, Some(ok)).within_tolerance);
        let loud_peak = LoudnessMeasure { input_tp: 0.2, ..ok };
        assert!(!report(t, m, Some(loud_peak)).within_tolerance);
        let off = LoudnessMeasure { input_i: -18.0, ..ok };
        assert!(!report(t, m, Some(off)).within_tolerance);
        assert!(!report(t, m, None).within_tolerance, "unmeasured output is not a pass");
    }
}
