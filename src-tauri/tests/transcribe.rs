//! Real speech recognition with the installed whisper-cli and model.
//! Fixtures are synthesized on the fly with macOS `say` (no media in git).
//! Ignored by default (needs whisper-cli, a ggml model and ~1 min of CPU):
//!   cargo test --test transcribe -- --ignored
//! Set LCWD_MODELS_DIR to use a models folder other than the app's.

use lcwd_studio_lib::settings::TranscriptionSettings;
use lcwd_studio_lib::tools;
use lcwd_studio_lib::transcribe::{detect, whisper};
use std::path::{Path, PathBuf};
use std::process::Command;

fn models_dir() -> PathBuf {
    std::env::var_os("LCWD_MODELS_DIR").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Application Support/com.lcwd.studio/models")
    })
}

/// `say` → 48 kHz AAC in MP4 with `lead_s` of silence before the speech.
fn speech_clip(tools: &tools::Tools, dir: &Path, name: &str, voice: &str, text: &str, lead_s: u32) -> Option<PathBuf> {
    let aiff = dir.join(format!("{name}.aiff"));
    let ok = Command::new("say")
        .args(["-v", voice, "-o"])
        .arg(&aiff)
        .arg(text)
        .status()
        .ok()?
        .success();
    if !ok {
        return None;
    }
    let out = dir.join(format!("{name}.m4a"));
    let st = Command::new(&tools.ffmpeg)
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            &format!("anullsrc=r=48000:cl=mono:d={lead_s}"),
            "-i",
        ])
        .arg(&aiff)
        .args([
            "-filter_complex",
            "[1:a]aresample=48000[s];[0:a][s]concat=n=2:v=0:a=1[a]",
            "-map",
            "[a]",
            "-c:a",
            "aac",
        ])
        .arg(&out)
        .status()
        .ok()?;
    st.success().then_some(out)
}

struct Env {
    tools: tools::Tools,
    engine: PathBuf,
    model: PathBuf,
}

fn env() -> Option<Env> {
    let tools = tools::resolve(None, None).ok()?;
    let s = TranscriptionSettings::default();
    let engine = whisper::resolve_engine(None)?;
    let model = whisper::choose_model(&s, &models_dir())?;
    Command::new("say").arg("-v").arg("?").output().ok()?;
    Some(Env { tools, engine, model })
}

fn transcribe(e: &Env, src: &Path, work: &Path, s: &TranscriptionSettings) -> lcwd_studio_lib::transcribe::Transcript {
    let job = whisper::Job {
        tools: &e.tools,
        engine: &e.engine,
        model: &e.model,
        settings: s,
        source: src,
        audio_index: 0,
        asset_id: src.file_stem().unwrap().to_str().unwrap(),
        size_bytes: std::fs::metadata(src).unwrap().len() as i64,
        work_dir: work,
        threshold_db: None,
    };
    let t0 = std::time::Instant::now();
    let t = whisper::run(&job, &|_, _| {}, &|| false).expect("transcription");
    eprintln!(
        "{}: {:.1}s, lang={}, timing={}, {} words: {}",
        src.display(),
        t0.elapsed().as_secs_f64(),
        t.language,
        t.word_timing,
        t.words.len(),
        lcwd_studio_lib::transcribe::join_words(t.words.iter().map(|w| w.shown()))
    );
    t
}

#[test]
#[ignore]
fn english_with_leading_silence_has_true_word_times() {
    let Some(e) = env() else {
        eprintln!("SKIP: whisper-cli, model or `say` not available");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let text = "Today we will learn Spring Boot. The BeanFactory creates every bean. Sorry, the ApplicationContext creates every bean.";
    let src = speech_clip(&e.tools, dir.path(), "en", "Aman", text, 20).expect("fixture");
    let s = TranscriptionSettings {
        language: "en".into(),
        ..Default::default()
    };
    let t = transcribe(&e, &src, &dir.path().join("work"), &s);
    assert_eq!(t.word_timing, "dtw", "{:?}", t.notes);
    let first = t.words.iter().find(|w| !w.unsupported).expect("words");
    // Speech starts at 20 s: without DTW whisper reports ~0 s here.
    assert!(
        (19_000_000..23_000_000).contains(&first.start_us),
        "first word at {} us",
        first.start_us
    );
    let all = lcwd_studio_lib::transcribe::join_words(t.words.iter().map(|w| w.shown()));
    assert!(all.contains("Spring Boot"), "{all}");
    for w in t.words.windows(2) {
        assert!(w[0].start_us <= w[1].start_us, "words out of order");
    }
    // The spoken correction is offered as a retake suggestion.
    let r = detect::retakes(&t);
    eprintln!("retakes: {r:?}");
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(
        r[0].removed_text.contains("BeanFactory") || r[0].removed_text.contains("Bean"),
        "{r:?}"
    );
    assert!(!r[0].removed_text.contains("ApplicationContext"));
}

#[test]
#[ignore]
fn hindi_is_recognised_in_devanagari() {
    let Some(e) = env() else {
        eprintln!("SKIP: whisper-cli, model or `say` not available");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let src = speech_clip(&e.tools, dir.path(), "hi", "Lekha", "नमस्ते दोस्तों। आज हम जावा प्रोग्रामिंग सीखेंगे।", 2).expect("fixture");
    let t = transcribe(&e, &src, &dir.path().join("work"), &TranscriptionSettings::default());
    assert_eq!(t.language, "hi");
    let all = lcwd_studio_lib::transcribe::join_words(t.words.iter().map(|w| w.shown()));
    assert!(all.chars().any(|c| ('\u{0900}'..='\u{097F}').contains(&c)), "{all}");
    assert!(t.words.iter().all(|w| w.end_us > w.start_us));
}
