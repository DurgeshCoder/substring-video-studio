//! End-to-end pipeline tests with real ffmpeg:
//! probe → edge analysis → trim → join → render → validate.
//! `synthetic_*` always runs (if ffmpeg is installed). `real_lecture_12` uses the
//! creator's recordings in the repo root and is run explicitly with `--ignored`.

use lcwd_studio_lib::analysis::edge;
use lcwd_studio_lib::media::probe;
use lcwd_studio_lib::render::{compile, export};
use lcwd_studio_lib::settings::TrimSettings;
use lcwd_studio_lib::timeline::{self, Anim, AnimKind, Join, JoinKind, Op, Overlay, OverlayKind, Part, SpeechBounds, Timeline};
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
    let (a, peaks) = edge::analyze(tools, p, &info, ts, &Default::default(), &masks, &|| false).unwrap();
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
            speed: 1.0,
            volume: 1.0,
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
            } else if p.kind == "trim_end" {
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

/// Two-pass loudness normalization through the real graph (parts, crossfade
/// and cut joins, fades): the output is measured independently afterwards.
#[test]
fn synthetic_loudness_normalized_export() {
    let Ok(tools) = tools::resolve(None, None) else {
        eprintln!("ffmpeg not installed; skipping");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let ts = TrimSettings::default();
    let mut analyzed = Vec::new();
    for (k, (l, sp, t, f)) in [(1.0, 6.0, 1.0, 440), (1.0, 5.0, 1.0, 660)].iter().enumerate() {
        let p = dir.path().join(format!("p{k}.mp4"));
        make_clip(&tools, &p, *l, *sp, *t, *f);
        let (info, a) = analyze(&tools, &p, &ts);
        analyzed.push((format!("a{k}"), p, info, a));
    }
    let items: Vec<(String, &probe::MediaInfo, &edge::EdgeAnalysis)> = analyzed.iter().map(|(id, _, i, a)| (id.clone(), i, a)).collect();
    let (t, sp) = build_timeline(
        &items,
        Join {
            kind: JoinKind::Crossfade,
            duration_us: 300_000,
        },
    );
    let layout = timeline::compute_layout(&t, &sp);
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
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    for preset in ["course", "youtube"] {
        let es = compile::ExportSettings {
            encoder: "software".into(),
            quality: "small".into(),
            loudness: preset.into(),
            // One pass also runs the voice clean-up chain through real ffmpeg.
            audio_cleanup: if preset == "course" { "voice".into() } else { "off".into() },
            ..Default::default()
        };
        let c = compile::compile(&t, &layout, &assets, 0, &es, false, false).unwrap();
        let l = c.loudness.clone().expect("loudness plan");
        let out = dir.path().join(format!("loud-{preset}.mp4"));
        let (val, src, measured) = rt.block_on(async {
            let (_tx, mut rx) = tokio::sync::watch::channel(false);
            let src = export::measure_loudness(&tools, &l, &dir.path().join("m.fg"), c.expected_us, &|_| {}, &mut rx)
                .await
                .unwrap()
                .expect("audible source");
            let graph = c.filter_with(Some(&src));
            assert!(graph.contains("measured_I="), "second pass uses measurements");
            let fg = out.with_extension("filtergraph");
            std::fs::write(&fg, graph).unwrap();
            // Embed two chapters (FFMETADATA), as the export job does.
            let set = timeline::chapters::ChapterSet {
                chapters: ["Intro = setup", "Scopes"]
                    .iter()
                    .enumerate()
                    .map(|(i, t)| timeline::chapters::Chapter {
                        key: format!("part:{i}"),
                        start_us: i as i64 * 6_000_000,
                        end_us: if i == 0 { 6_000_000 } else { c.expected_us },
                        title: t.to_string(),
                        origin: "part".into(),
                        renamed: false,
                    })
                    .collect(),
                youtube_ok: false,
                notes: vec![],
            };
            let meta = out.with_extension("chapters.txt");
            std::fs::write(&meta, timeline::chapters::ffmetadata(&set)).unwrap();
            let srt = out.with_extension("srt");
            std::fs::write(
                &srt,
                "1\n00:00:01,000 --> 00:00:02,500\nनमस्ते, Spring Boot\n\n2\n00:00:07,000 --> 00:00:08,000\nsecond cue\n",
            )
            .unwrap();
            let embeds = export::Embeds {
                chapters: Some(&meta),
                captions: Some((&srt, "hin")),
            };
            export::render_with(&tools, &c, &fg, embeds, &out, &|_| {}, &mut rx).await.unwrap();
            let fps = c.fps_num as f64 / c.fps_den as f64;
            let val = export::validate(&tools, &out, c.expected_us, fps, true, &|_| {}, &mut rx)
                .await
                .unwrap();
            let m = export::measure_file_loudness(&tools, &out, &l.target, c.expected_us, &|_| {}, &mut rx)
                .await
                .unwrap();
            (val, src, m)
        });
        assert!(val.ok, "{preset}: {:?}", val.problems);
        let rep = lcwd_studio_lib::render::loudness::report(l.target, Some(src), measured);
        eprintln!(
            "loudness {preset}: source {:.2} LUFS / {:.2} dBTP → output {:?} LUFS / {:?} dBTP (target {} / {}), video {:.3}s audio {:.3}s",
            src.input_i,
            src.input_tp,
            rep.output_i,
            rep.output_tp,
            l.target.i,
            l.target.tp,
            val.video_duration_us as f64 / 1e6,
            val.audio_duration_us as f64 / 1e6
        );
        assert!(rep.within_tolerance, "{preset}: {rep:?}");
        let probe = Command::new(&tools.ffprobe)
            .args(["-v", "error", "-print_format", "json", "-show_chapters"])
            .arg(&out)
            .output()
            .unwrap();
        let j: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
        let ch = j["chapters"].as_array().unwrap();
        assert_eq!(ch.len(), 2, "{j}");
        assert_eq!(ch[0]["tags"]["title"], "Intro = setup");
        assert_eq!(ch[1]["start_time"].as_str().unwrap().parse::<f64>().unwrap(), 6.0);
        // Soft caption track: mov_text, tagged Hindi, Devanagari intact.
        let probe = Command::new(&tools.ffprobe)
            .args(["-v", "error", "-print_format", "json", "-show_streams", "-select_streams", "s"])
            .arg(&out)
            .output()
            .unwrap();
        let j: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
        let s = &j["streams"][0];
        assert_eq!(s["codec_name"], "mov_text", "{j}");
        assert_eq!(s["tags"]["language"], "hin");
        let dump = Command::new(&tools.ffmpeg)
            .args(["-v", "error", "-i"])
            .arg(&out)
            .args(["-map", "0:s:0", "-f", "srt", "-"])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&dump.stdout);
        assert!(text.contains("नमस्ते, Spring Boot") && text.contains("00:00:07,000"), "{text}");
    }
}

/// Speed-up gap, zoom and blur joins, zoom/blur overlay animations: the real
/// ffmpeg graph must render and validate (durations match the layout).
#[test]
fn synthetic_speed_zoom_blur_export() {
    let Ok(tools) = tools::resolve(None, None) else {
        eprintln!("ffmpeg not installed; skipping");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let ts = TrimSettings::default();
    let mut analyzed = Vec::new();
    for (k, (l, sp_, t, f)) in [(1.0, 8.0, 1.5, 440), (1.0, 5.0, 1.5, 660), (1.0, 5.0, 1.5, 550)]
        .iter()
        .enumerate()
    {
        let p = dir.path().join(format!("p{k}.mp4"));
        make_clip(&tools, &p, *l, *sp_, *t, *f);
        let (info, a) = analyze(&tools, &p, &ts);
        analyzed.push((format!("a{k}"), p, info, a));
    }
    let items: Vec<(String, &probe::MediaInfo, &edge::EdgeAnalysis)> = analyzed.iter().map(|(id, _, i, a)| (id.clone(), i, a)).collect();
    let (mut t, sp) = build_timeline(
        &items,
        Join {
            kind: JoinKind::Crossfade,
            duration_us: 400_000,
        },
    );
    t = timeline::apply(
        &t,
        &Op::SetJoin {
            index: 0,
            kind: JoinKind::Zoom,
            duration_us: 400_000,
        },
    )
    .unwrap();
    t = timeline::apply(
        &t,
        &Op::SetJoin {
            index: 1,
            kind: JoinKind::Blur,
            duration_us: 400_000,
        },
    )
    .unwrap();
    // Speed up 3–7 s of part 1 at 4× (a "silent typing" stand-in).
    let first = t.parts[0].id.clone();
    t = timeline::apply(
        &t,
        &Op::SpeedRange {
            part_id: first,
            start_us: 3_000_000,
            end_us: 7_000_000,
            speed: 4.0,
            mid_part_id: "mid".into(),
            right_part_id: "right".into(),
        },
    )
    .unwrap();
    let png = dir.path().join("ov.png");
    let st = Command::new(&tools.ffmpeg)
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=white@0.8:s=200x60,format=rgba",
            "-frames:v",
            "1",
        ])
        .arg(&png)
        .status()
        .unwrap();
    assert!(st.success());
    let ov = |id: &str, a: AnimKind, b: AnimKind, s0: i64| Overlay {
        id: id.into(),
        kind: OverlayKind::Text,
        name: id.into(),
        track: 0,
        start_us: s0,
        end_us: s0 + 2_000_000,
        x: 0.1,
        y: 0.1,
        w: 0.4,
        h: 0.15,
        opacity: 1.0,
        anim_in: Anim {
            kind: a,
            duration_us: 300_000,
        },
        anim_out: Anim {
            kind: b,
            duration_us: 250_000,
        },
        style: serde_json::json!({}),
        text: Some("x".into()),
        image_path: None,
        raster_path: Some(png.display().to_string()),
        clip: None,
    };
    t = timeline::apply(
        &t,
        &Op::AddOverlay {
            overlay: ov("z", AnimKind::Zoom, AnimKind::Zoom, 500_000),
        },
    )
    .unwrap();
    t = timeline::apply(
        &t,
        &Op::AddOverlay {
            overlay: ov("b", AnimKind::Blur, AnimKind::Blur, 3_000_000),
        },
    )
    .unwrap();
    let layout = timeline::compute_layout(&t, &sp);
    let mid = layout.parts.iter().find(|p| p.part_id == "mid").unwrap();
    assert_eq!(mid.out_end_us - mid.out_start_us, 1_000_000);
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
    for needle in ["setpts=PTS/4", "atempo=4", "zoomin", "hblur", "gblur", "eval=frame"] {
        assert!(c.filter.contains(needle), "missing {needle}");
    }
    let out = dir.path().join("fx.mp4");
    let v = render_and_validate(&tools, &c, &out, true);
    assert!(v.ok, "{:?}", v.problems);
    eprintln!(
        "fx export: expected {:.3}s, video {:.3}s, audio {:.3}s",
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
        let (a, _) = edge::analyze(&tools, f, &info, &ts, &Default::default(), &masks, &|| false).unwrap();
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
        let gaps: Vec<_> = a.proposals.iter().filter(|p| p.kind == "silent_gap").collect();
        let typing = gaps.iter().filter(|p| p.screen.as_ref().is_some_and(|s| s.active)).count();
        let total: i64 = gaps.iter().map(|p| p.end_us - p.start_us).sum();
        let longest = gaps.iter().map(|p| p.end_us - p.start_us).max().unwrap_or(0);
        eprintln!(
            "   GAPS: {} suggestions ({} with screen activity), total {:.1}s removable, longest {:.1}s",
            gaps.len(),
            typing,
            total as f64 / 1e6,
            longest as f64 / 1e6
        );
        for p in gaps.iter().take(6) {
            eprintln!(
                "     gap {:.2}–{:.2}s | {}",
                p.start_us as f64 / 1e6,
                p.end_us as f64 / 1e6,
                p.reason
            );
        }
        for p in a.proposals.iter().filter(|p| p.kind != "silent_gap") {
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

fn mean_volume_db(tools: &tools::Tools, p: &Path) -> f64 {
    let out = Command::new(&tools.ffmpeg)
        .args(["-v", "info", "-i"])
        .arg(p)
        .args(["-af", "volumedetect", "-f", "null", "-"])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    let line = err.lines().find(|l| l.contains("mean_volume:")).expect("volumedetect output");
    line.split("mean_volume:")
        .nth(1)
        .unwrap()
        .trim()
        .trim_end_matches(" dB")
        .parse()
        .unwrap()
}

#[test]
fn synthetic_music_part_volume_and_new_animations_export() {
    let Ok(tools) = tools::resolve(None, None) else {
        eprintln!("ffmpeg not installed; skipping");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let ts = TrimSettings::default();
    let mut analyzed = Vec::new();
    for (k, f) in [440u32, 660].iter().enumerate() {
        let p = dir.path().join(format!("p{k}.mp4"));
        make_clip(&tools, &p, 1.0, 4.0, 1.0, *f);
        let (info, a) = analyze(&tools, &p, &ts);
        analyzed.push((format!("a{k}"), p, info, a));
    }
    let items: Vec<(String, &probe::MediaInfo, &edge::EdgeAnalysis)> = analyzed.iter().map(|(id, _, i, a)| (id.clone(), i, a)).collect();
    let (mut t, sp) = build_timeline(
        &items,
        Join {
            kind: JoinKind::Crossfade,
            duration_us: 400_000,
        },
    );
    let first = t.parts[0].id.clone();
    t = timeline::apply(
        &t,
        &Op::SetPartVolume {
            part_id: first.clone(),
            volume: 0.5,
        },
    )
    .unwrap();
    t = timeline::apply(
        &t,
        &Op::DuplicatePart {
            part_id: first,
            new_part_id: "dup".into(),
        },
    )
    .unwrap();
    // Music file: a quiet 220 Hz tone as WAV (read-only input).
    let wav = dir.path().join("bed.wav");
    let st = Command::new(&tools.ffmpeg)
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=f=220:d=30", "-ac", "2"])
        .arg(&wav)
        .status()
        .unwrap();
    assert!(st.success());
    let music_len = timeline::MusicClip {
        id: "m".into(),
        path: wav.display().to_string(),
        name: "bed.wav".into(),
        start_us: 500_000,
        source_in_us: 1_000_000,
        duration_us: 25_000_000,
        asset_duration_us: 30_000_000,
        volume: 0.3,
        fade_in_us: 1_000_000,
        fade_out_us: 1_000_000,
        track: 0,
    };
    let png = dir.path().join("ov.png");
    let st = Command::new(&tools.ffmpeg)
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=white@0.8:s=200x60,format=rgba",
            "-frames:v",
            "1",
        ])
        .arg(&png)
        .status()
        .unwrap();
    assert!(st.success());
    let ov = |id: &str, a: AnimKind, b: AnimKind, s0: i64| Overlay {
        id: id.into(),
        kind: OverlayKind::Text,
        name: id.into(),
        track: 0,
        start_us: s0,
        end_us: s0 + 2_000_000,
        x: 0.1,
        y: 0.1,
        w: 0.4,
        h: 0.15,
        opacity: 1.0,
        anim_in: Anim {
            kind: a,
            duration_us: 400_000,
        },
        anim_out: Anim {
            kind: b,
            duration_us: 300_000,
        },
        style: serde_json::json!({}),
        text: Some("x".into()),
        image_path: None,
        raster_path: Some(png.display().to_string()),
        clip: None,
    };
    t = timeline::apply(
        &t,
        &Op::AddOverlay {
            overlay: ov("p", AnimKind::Pop, AnimKind::SlideDown, 500_000),
        },
    )
    .unwrap();
    t = timeline::apply(
        &t,
        &Op::AddOverlay {
            overlay: ov("r", AnimKind::SlideRight, AnimKind::Pop, 3_000_000),
        },
    )
    .unwrap();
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

    // Without music first, then with it: the music must be audible and the export valid.
    let layout = timeline::compute_layout(&t, &sp);
    let dry = compile::compile(&t, &layout, &assets, 0, &es, false, false).unwrap();
    let out_dry = dir.path().join("dry.mp4");
    assert!(render_and_validate(&tools, &dry, &out_dry, true).ok);
    t = timeline::apply(&t, &Op::AddMusic { clip: music_len }).unwrap();
    let layout = timeline::compute_layout(&t, &sp);
    let c = compile::compile(&t, &layout, &assets, 0, &es, false, false).unwrap();
    for needle in ["volume=0.5000", "amix=inputs=2", "adelay=500:all=1", "2.70158", "eval=frame"] {
        assert!(c.filter.contains(needle), "missing {needle}");
    }
    let out = dir.path().join("music.mp4");
    let v = render_and_validate(&tools, &c, &out, true);
    assert!(v.ok, "{:?}", v.problems);
    assert!(
        (v.audio_duration_us - c.expected_us).abs() < 60_000,
        "music must not lengthen the audio"
    );
    let (d0, d1) = (mean_volume_db(&tools, &out_dry), mean_volume_db(&tools, &out));
    eprintln!(
        "music export: expected {:.3}s, video {:.3}s, audio {:.3}s; mean volume {d0:.1} dB → {d1:.1} dB with music",
        c.expected_us as f64 / 1e6,
        v.video_duration_us as f64 / 1e6,
        v.audio_duration_us as f64 / 1e6
    );
    assert!(d1 > d0 + 0.5, "music should be audible in the mix");
    // The music file is an input only.
    assert!(wav.exists());
}

/// One RGB frame of `p` at `t_s`, scaled to 64×36.
fn frame_rgb(tools: &tools::Tools, p: &Path, t_s: f64) -> Vec<u8> {
    let out = Command::new(&tools.ffmpeg)
        .args(["-v", "error", "-ss", &format!("{t_s:.3}"), "-i"])
        .arg(p)
        .args(["-frames:v", "1", "-vf", "scale=64:36", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout.len(), 64 * 36 * 3);
    out.stdout
}

#[test]
fn synthetic_video_clip_on_a_track_and_in_place_dip_export() {
    let Ok(tools) = tools::resolve(None, None) else {
        eprintln!("ffmpeg not installed; skipping");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let ts = TrimSettings::default();
    let mut analyzed = Vec::new();
    for (k, f) in [440u32, 660].iter().enumerate() {
        let p = dir.path().join(format!("p{k}.mp4"));
        make_clip(&tools, &p, 1.0, 4.0, 1.0, *f);
        let (info, a) = analyze(&tools, &p, &ts);
        analyzed.push((format!("a{k}"), p, info, a));
    }
    let items: Vec<(String, &probe::MediaInfo, &edge::EdgeAnalysis)> = analyzed.iter().map(|(id, _, i, a)| (id.clone(), i, a)).collect();
    let (t, _) = build_timeline(
        &items,
        Join {
            kind: JoinKind::Zoom,
            duration_us: 600_000,
        },
    );
    // A solid red B-roll clip with a loud 1 kHz tone (read-only input).
    let clip_path = dir.path().join("broll.mp4");
    let st = Command::new(&tools.ffmpeg)
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=red:s=320x180:r=30:d=4",
            "-f",
            "lavfi",
            "-i",
            "sine=f=1000:d=4",
        ])
        .args([
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&clip_path)
        .status()
        .unwrap();
    assert!(st.success());
    let info = probe::probe(&tools, &clip_path).unwrap();
    let clip = Overlay {
        id: "v".into(),
        kind: OverlayKind::Video,
        name: "broll.mp4".into(),
        track: 1,
        start_us: 1_000_000,
        end_us: 3_000_000,
        x: 0.6,
        y: 0.6,
        w: 0.3,
        h: 0.3,
        opacity: 1.0,
        anim_in: Anim {
            kind: AnimKind::None,
            duration_us: 0,
        },
        anim_out: Anim {
            kind: AnimKind::None,
            duration_us: 0,
        },
        style: serde_json::json!({}),
        text: None,
        image_path: None,
        raster_path: None,
        clip: Some(timeline::VideoClipSource {
            path: clip_path.display().to_string(),
            source_in_us: 500_000,
            media_duration_us: info.duration_us,
            volume: 1.0,
            has_audio: !info.audio.is_empty(),
        }),
    };
    let t = timeline::apply(&t, &Op::AddOverlay { overlay: clip }).unwrap();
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
    // No speech evidence: the zoom cannot overlap, so it dips through black in place.
    let layout = timeline::compute_layout(&t, &HashMap::new());
    assert_eq!(layout.joins[0].effective_us, 0);
    assert_eq!(layout.joins[0].flash_us, 400_000);
    let c = compile::compile(&t, &layout, &assets, 0, &es, false, false).unwrap();
    let out = dir.path().join("clip.mp4");
    let v = render_and_validate(&tools, &c, &out, true);
    assert!(v.ok, "{:?}", v.problems);
    assert_eq!(c.expected_us, layout.total_us);

    // Picture-in-picture box (x 0.6–0.9, y 0.6–0.9) → pixel (48, 27) of 64×36.
    let px = |f: &[u8], x: usize, y: usize| {
        let i = (y * 64 + x) * 3;
        (f[i], f[i + 1], f[i + 2])
    };
    let red = |p: (u8, u8, u8)| p.0 > 180 && p.1 < 70 && p.2 < 70;
    let during = frame_rgb(&tools, &out, 2.0);
    let before = frame_rgb(&tools, &out, 0.5);
    let after = frame_rgb(&tools, &out, 3.5);
    assert!(red(px(&during, 48, 27)), "clip visible at 2.0 s: {:?}", px(&during, 48, 27));
    assert!(!red(px(&before, 48, 27)) && !red(px(&after, 48, 27)), "clip only inside its time");
    // The in-place dip: black at the cut, picture 0.3 s away.
    let cut_s = layout.parts[1].out_start_us as f64 / 1e6;
    let mean = |f: &[u8]| f.iter().map(|&b| b as f64).sum::<f64>() / f.len() as f64;
    let (at_cut, near) = (mean(&frame_rgb(&tools, &out, cut_s)), mean(&frame_rgb(&tools, &out, cut_s + 0.3)));
    eprintln!(
        "clip export: {:.3}s; PiP during {:?}; dip mean luma at cut {at_cut:.1}, +0.3 s {near:.1}",
        v.video_duration_us as f64 / 1e6,
        px(&during, 48, 27)
    );
    assert!(at_cut < 25.0 && near > 60.0, "dip through black at the cut");
    // The clip's tone is heard in the mix (volume 100%).
    assert!(c.filter.contains("volume=1.0000,adelay=1000:all=1"));
    assert!(clip_path.exists(), "clip file is only read");
}
