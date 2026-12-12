//! End-to-end pipeline tests with real ffmpeg:
//! probe → edge analysis → trim → join → render → validate.
//! `synthetic_*` always runs (if ffmpeg is installed). `real_lecture_12` uses the
//! creator's recordings in the repo root and is run explicitly with `--ignored`.

use lcwd_studio_lib::analysis::edge;
use lcwd_studio_lib::media::probe;
use lcwd_studio_lib::render::{compile, export};
use lcwd_studio_lib::settings::TrimSettings;
use lcwd_studio_lib::timeline::{self, Join, JoinKind, Op, Part, SpeechBounds, Timeline};
use lcwd_studio_lib::tools;
use sha2::Digest;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

fn make_clip(tools: &tools::Tools, out: &Path, lead_s: f64, speech_s: f64, tail_s: f64, freq: u32) {
    let total = lead_s + speech_s + tail_s;
    let audio = format!(
        "anullsrc=r=48000:cl=stereo:d={lead_s}[s1];sine=f={freq}:r=48000:d={speech_s},volume=0.3,aformat=channel_layouts=stereo[t];anullsrc=r=48000:cl=stereo:d={tail_s}[s2];[s1][t][s2]concat=n=3:v=0:a=1[a]"
    );
    let st = Command::new(&tools.ffmpeg)
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            &format!("testsrc2=s=640x360:r=30:d={total}"),
        ])
        .args([
            "-filter_complex",
            &audio,
            "-map",
            "0:v",
            "-map",
            "[a]",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-g",
            "57",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(out)
        .status()
        .unwrap();
    assert!(st.success());
}

fn analyze(tools: &tools::Tools, p: &Path, ts: &TrimSettings) -> (probe::MediaInfo, edge::EdgeAnalysis) {
    let info = probe::probe(tools, p).unwrap();
    // testsrc2 animates everywhere, so mask the whole frame for the screen check here.
    let masks = [lcwd_studio_lib::analysis::screen::NormRect {
        x: 0.0,
        y: 0.0,
        w: 1.0,
        h: 1.0,
    }];
    let (a, peaks) = edge::analyze(tools, p, &info, ts, &masks, &|| false).unwrap();
    assert!(!peaks.is_empty());
    (info, a)
}

fn build_timeline(items: &[(String, &probe::MediaInfo, &edge::EdgeAnalysis)], join: Join) -> (Timeline, HashMap<String, SpeechBounds>) {
    let parts: Vec<Part> = items
        .iter()
        .map(|(id, info, _)| Part {
            id: format!("part-{id}"),
            asset_id: id.clone(),
            source_in_us: 0,
            source_out_us: info.duration_us,
            asset_duration_us: info.duration_us,
        })
        .collect();
    let mut t = timeline::apply(
        &Timeline {
            fade_in_us: 1_000_000,
            fade_out_us: 1_000_000,
            ..Default::default()
        },
        &Op::AddParts { parts, join },
    )
    .unwrap();
    let mut sp = HashMap::new();
    for (id, info, a) in items {
        // Approve every proposed trim (what "Approve all safe trims" does).
        let mut i = 0;
        let mut o = info.duration_us;
        for p in &a.proposals {
            if p.kind == "trim_start" {
                i = p.end_us;
            } else {
                o = p.start_us;
            }
        }
        t = timeline::apply(
            &t,
            &Op::SetTrim {
                part_id: format!("part-{id}"),
                source_in_us: i,
                source_out_us: o,
            },
        )
        .unwrap();
        if let (Some(s), Some(e)) = (a.speech_start_us, a.speech_end_us) {
            sp.insert(id.clone(), SpeechBounds { start_us: s, end_us: e });
        }
    }
    (t, sp)
}

fn render_and_validate(tools: &tools::Tools, c: &compile::Compiled, out: &Path, decode: bool) -> export::Validation {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    let filter = out.with_extension("filtergraph");
    std::fs::write(&filter, &c.filter).unwrap();
    rt.block_on(async {
        let (_tx, mut rx) = tokio::sync::watch::channel(false);
        export::render(tools, c, &filter, out, &|_| {}, &mut rx).await.unwrap();
        export::validate(
            tools,
            out,
            c.expected_us,
            c.fps_num as f64 / c.fps_den as f64,
            decode,
            &|_| {},
            &mut rx,
        )
        .await
        .unwrap()
    })
}

#[test]
fn synthetic_three_parts_trim_join_export() {
    let Ok(tools) = tools::resolve(None, None) else {
        eprintln!("ffmpeg not installed; skipping");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let specs = [(5.0, 6.0, 4.0, 440), (1.0, 5.0, 2.0, 660), (0.8, 4.0, 3.3, 550)];
    let ts = TrimSettings::default();
    let mut analyzed = Vec::new();
    for (k, (l, s, t, f)) in specs.iter().enumerate() {
        let p = dir.path().join(format!("12.{}.mp4", k + 1));
        make_clip(&tools, &p, *l, *s, *t, *f);
        let (info, a) = analyze(&tools, &p, &ts);
        let ss = a.speech_start_us.unwrap() as f64 / 1e6;
        let se = a.speech_end_us.unwrap() as f64 / 1e6;
        assert!((ss - l).abs() < 0.12, "speech start {ss} vs {l}");
        assert!((se - (l + s)).abs() < 0.12, "speech end {se} vs {}", l + s);
        analyzed.push((format!("a{k}"), p, info, a));
    }
    // First clip: 5 s lead → start trim to 4.6 s; 4 s tail → end trim from 11.8 s.
    let a0 = &analyzed[0].3;
    assert!(
        a0.proposals
            .iter()
            .any(|p| p.kind == "trim_start" && (p.end_us - 4_600_000).abs() < 120_000)
    );
    assert!(
        a0.proposals
            .iter()
            .any(|p| p.kind == "trim_end" && (p.start_us - 11_800_000).abs() < 120_000)
    );

    let items: Vec<(String, &probe::MediaInfo, &edge::EdgeAnalysis)> = analyzed.iter().map(|(id, _, i, a)| (id.clone(), i, a)).collect();
    let (t, sp) = build_timeline(
        &items,
        Join {
            kind: JoinKind::Crossfade,
            duration_us: 400_000,
        },
    );
    let layout = timeline::compute_layout(&t, &sp);
    assert!(layout.joins.iter().all(|j| j.effective_us == 400_000), "{:?}", layout.joins);
    let assets: HashMap<String, compile::AssetRef> = analyzed
        .iter()
        .map(|(id, p, info, _)| {
            (
                id.clone(),
                compile::AssetRef {
                    path: p.clone(),
                    info: info.clone(),
                },
            )
        })
        .collect();
    let es = compile::ExportSettings {
        encoder: "software".into(),
        quality: "small".into(),
        ..Default::default()
    };
    let c = compile::compile(&t, &layout, &assets, 0, &es, false, false).unwrap();
    let out = dir.path().join("out.mp4");
    let v = render_and_validate(&tools, &c, &out, true);
    assert!(v.ok, "{:?}", v.problems);
    assert_eq!((v.width, v.height), (640, 360));
    eprintln!(
        "synthetic export: expected {:.3}s, video {:.3}s, audio {:.3}s",
        c.expected_us as f64 / 1e6,
        v.video_duration_us as f64 / 1e6,
        v.audio_duration_us as f64 / 1e6
    );
}

fn sha(p: &Path) -> String {
    let mut h = sha2::Sha256::new();
    let mut f = std::fs::File::open(p).unwrap();
    std::io::copy(&mut f, &mut h).unwrap();
    format!("{:x}", h.finalize())
}

/// Build 1 acceptance on the creator's lecture 12 (read-only).
/// Run: cargo test --test pipeline real_lecture_12 -- --ignored --nocapture
#[test]
#[ignore]
fn real_lecture_12() {
    let tools = tools::resolve(None, None).unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let files = ["12.1 BeansScope Masterclass.mp4", "12.2.mp4", "12.3.mp4"].map(|f| root.join(f));
    if !files.iter().all(|f| f.is_file()) {
        eprintln!("lecture 12 files not present; skipping");
        return;
    }
    let before: Vec<String> = files.iter().map(|f| sha(f)).collect();
    let ts = TrimSettings::default();
    let masks = ts.webcam_masks.clone();
    let mut analyzed = Vec::new();
    for (k, f) in files.iter().enumerate() {
        let t0 = Instant::now();
        let info = probe::probe(&tools, f).unwrap();
        let (a, _) = edge::analyze(&tools, f, &info, &ts, &masks, &|| false).unwrap();
        eprintln!(
            "PART {} ({}): dur {:.2}s levels {:?} speech {:?}..{:?} [{:.1}s]",
            k + 1,
            f.file_name().unwrap().to_string_lossy(),
            info.duration_us as f64 / 1e6,
            a.levels
                .as_ref()
                .map(|l| (l.noise_floor_db, l.speech_db, l.threshold_db, l.reliable)),
            a.speech_start_us.map(|v| v as f64 / 1e6),
            a.speech_end_us.map(|v| v as f64 / 1e6),
            t0.elapsed().as_secs_f64()
        );
        for p in &a.proposals {
            eprintln!(
                "   {} {:.2}–{:.2}s review={} | {}",
                p.kind,
                p.start_us as f64 / 1e6,
                p.end_us as f64 / 1e6,
                p.needs_review,
                p.reason
            );
        }
        for n in &a.notes {
            eprintln!("   note: {n}");
        }
        analyzed.push((format!("a{k}"), f.clone(), info, a));
    }
    let items: Vec<(String, &probe::MediaInfo, &edge::EdgeAnalysis)> = analyzed.iter().map(|(id, _, i, a)| (id.clone(), i, a)).collect();
    let (t, sp) = build_timeline(
        &items,
        Join {
            kind: JoinKind::Crossfade,
            duration_us: 400_000,
        },
    );
    let mut t = t;
    t.join_pause_us = timeline::model::DEFAULT_JOIN_PAUSE_US;
    let layout = timeline::compute_layout(&t, &sp);
    eprintln!(
        "JOINS (effective, clamped, tightened, speech gap): {:?}",
        layout
            .joins
            .iter()
            .map(|j| (j.effective_us, j.clamped, j.tightened_us, j.speech_gap_us))
            .collect::<Vec<_>>()
    );
    for (k, p) in layout.parts.iter().enumerate() {
        eprintln!(
            "PART {} plays {:.2}–{:.2} s, audio lead fade {:.2}, tail fade {:.2}, out {:.2}–{:.2}",
            k + 1,
            p.source_in_us as f64 / 1e6,
            p.source_out_us as f64 / 1e6,
            p.audio_lead_fade_us as f64 / 1e6,
            p.audio_tail_fade_us as f64 / 1e6,
            p.out_start_us as f64 / 1e6,
            p.out_end_us as f64 / 1e6
        );
    }
    // Every join gap honours the pause target or was already shorter; speech guards hold.
    for j in &layout.joins {
        if let Some(g) = j.speech_gap_us {
            assert!(g <= timeline::model::DEFAULT_JOIN_PAUSE_US + 1, "{j:?}");
        }
    }
    eprintln!("FADES: in {:?} out {:?}", layout.fade_in, layout.fade_out);
    let assets: HashMap<String, compile::AssetRef> = analyzed
        .iter()
        .map(|(id, p, info, _)| {
            (
                id.clone(),
                compile::AssetRef {
                    path: p.clone(),
                    info: info.clone(),
                },
            )
        })
        .collect();
    let status = tools::status(None, None);
    let es = compile::ExportSettings {
        resolution: "1080p".into(),
        encoder: "hardware".into(),
        quality: "high".into(),
        ..Default::default()
    };
    let c = compile::compile(&t, &layout, &assets, 0, &es, status.has_videotoolbox, status.has_hevc_videotoolbox).unwrap();
    let out_dir = std::env::var("LCWD_ACCEPTANCE_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let out = out_dir.join("lecture12-build1-acceptance.mp4");
    let _ = std::fs::remove_file(&out);
    let t0 = Instant::now();
    let v = render_and_validate(&tools, &c, &out, true);
    eprintln!(
        "EXPORT {}: expected {:.3}s video {:.3}s audio {:.3}s {}x{} {} ok={} problems={:?} [{:.1}s incl. full decode]",
        out.display(),
        c.expected_us as f64 / 1e6,
        v.video_duration_us as f64 / 1e6,
        v.audio_duration_us as f64 / 1e6,
        v.width,
        v.height,
        v.video_codec,
        v.ok,
        v.problems,
        t0.elapsed().as_secs_f64()
    );
    assert!(v.ok);
    let after: Vec<String> = files.iter().map(|f| sha(f)).collect();
    assert_eq!(before, after, "source recordings must be byte-identical");
    eprintln!("SOURCES UNCHANGED (sha256 verified)");
}
