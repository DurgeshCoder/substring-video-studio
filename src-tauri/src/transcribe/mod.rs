//! Local speech-to-text (master prompt §7). The transcript is stored per asset in
//! *source* time, independently of the edited timeline, with stable word and
//! segment ids (`w<n>`, `s<n>`, unique within the asset). Times come from the
//! recognizer's DTW alignment, never from an LLM.
//!
//! Measured on whisper.cpp 1.9.6 (2026-12-14): default token offsets drift by
//! the length of preceding silence (a word at 20.2 s reported at 0.0 s), while
//! `-dtw` token times were correct; so DTW is required for word times.

pub mod captions;
pub mod detect;
pub mod whisper;

use crate::analysis::audio::WINDOW_US;
use crate::timeline::Us;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Word {
    pub id: String,
    pub start_us: Us,
    pub end_us: Us,
    /// As recognized (leading space removed).
    pub text: String,
    /// Creator's correction of the text. Never changes video.
    #[serde(default)]
    pub corrected: Option<String>,
    /// Recognizer token probability (mean), 0–1. Not a calibrated confidence.
    pub p: f32,
    /// No audible sound under this word (likely a recognizer hallucination over
    /// silence). Kept for transparency; excluded from captions and detectors.
    #[serde(default)]
    pub unsupported: bool,
}

impl Word {
    pub fn shown(&self) -> &str {
        self.corrected.as_deref().unwrap_or(&self.text)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub id: String,
    pub start_us: Us,
    pub end_us: Us,
    /// Half-open index range into `Transcript::words`.
    pub first_word: usize,
    pub end_word: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Transcript {
    pub asset_id: String,
    pub engine: String,
    pub model: String,
    /// Language reported by the recognizer (e.g. "en", "hi").
    pub language: String,
    /// Changes whenever the model, language or vocabulary changes (cache key).
    pub config_key: String,
    pub word_timing: String, // "dtw" | "approximate"
    pub words: Vec<Word>,
    pub segments: Vec<Segment>,
    pub notes: Vec<String>,
    pub created_at: String,
}

impl Transcript {
    pub fn word_index(&self, id: &str) -> Option<usize> {
        // ids are "w<n>" with n = index
        id.strip_prefix('w')
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|&i| self.words.get(i).is_some_and(|w| w.id == id))
    }

    pub fn segment_text(&self, s: &Segment) -> String {
        join_words(
            self.words[s.first_word..s.end_word]
                .iter()
                .filter(|w| !w.unsupported)
                .map(|w| w.shown()),
        )
    }
}

/// Joins words with spaces, without a space before punctuation.
pub fn join_words<'a>(words: impl Iterator<Item = &'a str>) -> String {
    let mut out = String::new();
    for w in words {
        let punct = w.chars().next().is_some_and(|c| ",.!?;:।॥)".contains(c));
        if !out.is_empty() && !punct {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

/// Raw recognized word before ids are assigned.
#[derive(Clone, Debug, PartialEq)]
pub struct RawWord {
    pub start_us: Us,
    pub end_us: Us,
    pub text: String,
    pub p: f32,
}

/// Longest a single word may last (guards against stretched DTW gaps).
const MAX_WORD_US: Us = 1_500_000;
const MIN_WORD_US: Us = 60_000;

/// Words from whisper.cpp `-ojf` JSON. Special tokens (`[_BEG_]`, `[_TT_…]`) are
/// skipped; a token starting with a space starts a new word, other tokens
/// (sub-words, Devanagari marks, punctuation) attach to the current word.
/// Times: DTW (`t_dtw`, centiseconds) when present, else token offsets.
pub fn words_from_whisper(json: &serde_json::Value) -> (Vec<RawWord>, bool) {
    struct Tok {
        text: String,
        at: Us,
        off_from: Us,
        off_to: Us,
        p: f32,
    }
    let mut toks: Vec<Tok> = Vec::new();
    let mut seg_ends: Vec<(usize, Us)> = Vec::new();
    let mut dtw = true;
    for seg in json["transcription"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        for t in seg["tokens"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let text = t["text"].as_str().unwrap_or("");
            if text.starts_with("[_") || text.is_empty() {
                continue;
            }
            let ms = |k: &str| t["offsets"][k].as_i64().unwrap_or(0) * 1000;
            let d = t["t_dtw"].as_i64().unwrap_or(-1);
            if d < 0 {
                dtw = false;
            }
            toks.push(Tok {
                text: text.to_string(),
                at: if d >= 0 { d * 10_000 } else { ms("from") },
                off_from: ms("from"),
                off_to: ms("to"),
                p: t["p"].as_f64().unwrap_or(0.0) as f32,
            });
        }
        seg_ends.push((toks.len(), seg["offsets"]["to"].as_i64().unwrap_or(0) * 1000));
    }
    // Group tokens into words.
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        let starts_word = t.text.starts_with(' ') || groups.is_empty();
        let punct_only = t.text.trim().chars().all(|c| !c.is_alphanumeric());
        if starts_word && !(punct_only && !groups.is_empty()) {
            groups.push((i, i + 1));
        } else if let Some(g) = groups.last_mut() {
            g.1 = i + 1;
        }
    }
    let seg_end_of = |tok: usize| seg_ends.iter().find(|(n, _)| tok < *n).map(|(_, e)| *e);
    let mut out: Vec<RawWord> = Vec::with_capacity(groups.len());
    for (k, &(a, b)) in groups.iter().enumerate() {
        let text: String = toks[a..b].iter().map(|t| t.text.as_str()).collect::<String>().trim().to_string();
        if text.is_empty() {
            continue;
        }
        let start = toks[a].at;
        let spoken = (toks[b - 1].off_to - toks[a].off_from).clamp(MIN_WORD_US, MAX_WORD_US);
        let mut end = start + spoken;
        if let Some(&(na, _)) = groups.get(k + 1) {
            end = end.min(toks[na].at.max(start + MIN_WORD_US));
        }
        if let Some(se) = seg_end_of(b - 1).filter(|&se| dtw && se > start) {
            end = end.min(se.max(start + MIN_WORD_US));
        }
        let p = toks[a..b].iter().map(|t| t.p).sum::<f32>() / (b - a) as f32;
        out.push(RawWord {
            start_us: start,
            end_us: end.max(start + MIN_WORD_US),
            text,
            p,
        });
    }
    // DTW times are monotonic in practice; enforce it so ranges never overlap.
    for i in 1..out.len() {
        if out[i].start_us < out[i - 1].start_us {
            out[i].start_us = out[i - 1].start_us;
        }
        if out[i - 1].end_us > out[i].start_us {
            out[i - 1].end_us = out[i].start_us.max(out[i - 1].start_us + 1);
        }
        if out[i].end_us <= out[i].start_us {
            out[i].end_us = out[i].start_us + MIN_WORD_US;
        }
    }
    (out, dtw)
}

/// True when the loudest 50 ms window under [start−100 ms, end+100 ms) is below the speech threshold.
pub fn unsupported(window_db: &[f32], threshold_db: f32, start: Us, end: Us) -> bool {
    if window_db.is_empty() {
        return false;
    }
    let a = ((start - 100_000).max(0) / WINDOW_US) as usize;
    let b = (((end + 100_000) / WINDOW_US) as usize + 1).min(window_db.len());
    if a >= b {
        return true; // beyond the audio
    }
    window_db[a..b].iter().all(|&d| d <= threshold_db)
}

const SENTENCE_END: &[char] = &['.', '?', '!', '।', '॥'];
const MAX_SEGMENT_US: Us = 15_000_000;
const PAUSE_SPLIT_US: Us = 800_000;

/// Assigns ids, flags words over silence and groups them into sentence-like segments.
pub fn assemble(raw: Vec<RawWord>, window_db: &[f32], threshold_db: Option<f32>) -> (Vec<Word>, Vec<Segment>, usize) {
    let mut words: Vec<Word> = raw
        .into_iter()
        .enumerate()
        .map(|(i, r)| Word {
            id: format!("w{i}"),
            start_us: r.start_us,
            end_us: r.end_us,
            text: r.text,
            corrected: None,
            p: r.p,
            unsupported: false,
        })
        .collect();
    let mut flagged = 0;
    if let Some(th) = threshold_db {
        for w in words.iter_mut() {
            if unsupported(window_db, th, w.start_us, w.end_us) {
                w.unsupported = true;
                flagged += 1;
            }
        }
    }
    let mut segs = Vec::new();
    let mut first = 0;
    for i in 0..words.len() {
        let last = i + 1 == words.len();
        let ends_sentence = words[i].text.ends_with(SENTENCE_END);
        let pause = !last && words[i + 1].start_us - words[i].end_us >= PAUSE_SPLIT_US;
        let long = words[i].end_us - words[first].start_us >= MAX_SEGMENT_US;
        if last || ends_sentence || pause || long {
            segs.push(Segment {
                id: format!("s{}", segs.len()),
                start_us: words[first].start_us,
                end_us: words[i].end_us,
                first_word: first,
                end_word: i + 1,
            });
            first = i + 1;
        }
    }
    (words, segs, flagged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tok(text: &str, from: i64, to: i64, dtw: i64) -> serde_json::Value {
        json!({"text": text, "offsets": {"from": from, "to": to}, "t_dtw": dtw, "p": 0.9})
    }

    #[test]
    fn merges_subword_and_devanagari_tokens_with_dtw_times() {
        // Mirrors real whisper.cpp output: default offsets wrong after silence, DTW right.
        let j = json!({"transcription": [
            {"offsets": {"from": 0, "to": 21960}, "tokens": [
                tok("[_BEG_]", 0, 0, -1), tok(" Today", 0, 4160, 2020), tok(" we", 4160, 5830, 2036),
                tok(" Spring", 13320, 14000, 2104), tok("bo", 14000, 14100, 2120), tok("ot", 14100, 14200, 2128), tok(".", 14200, 14300, 2140)]},
            {"offsets": {"from": 21960, "to": 23000}, "tokens": [
                tok(" आ", 21960, 22070, 2196), tok("ज", 22070, 22200, 2207), tok(" ह", 22200, 22300, 2220), tok("म", 22300, 22400, 2230)]}
        ]});
        let (w, dtw) = words_from_whisper(&j);
        assert!(dtw);
        let texts: Vec<&str> = w.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(texts, ["Today", "we", "Springboot.", "आज", "हम"]);
        assert_eq!(w[0].start_us, 20_200_000, "DTW time, not the drifted offset");
        assert!(w[0].end_us <= w[1].start_us);
        assert!(w.windows(2).all(|p| p[0].end_us <= p[1].start_us));
        assert!(w.iter().all(|x| x.end_us > x.start_us));
    }

    #[test]
    fn falls_back_to_offsets_without_dtw() {
        let j = json!({"transcription": [{"offsets": {"from": 0, "to": 900}, "tokens": [tok(" hi", 0, 400, -1), tok(" there", 400, 900, -1)]}]});
        let (w, dtw) = words_from_whisper(&j);
        assert!(!dtw);
        assert_eq!((w[1].start_us, w[1].end_us), (400_000, 900_000));
    }

    #[test]
    fn assembles_segments_and_flags_words_over_silence() {
        let raw = |t: &str, s: Us, e: Us| RawWord {
            start_us: s,
            end_us: e,
            text: t.into(),
            p: 0.9,
        };
        // Audio: speech 0–3 s, silence 3–10 s (where a "Thank you." hallucination sits), speech 10–12 s.
        let mut db = vec![-25.0f32; 60];
        db.extend(vec![-80.0; 140]);
        db.extend(vec![-25.0; 40]);
        let words = vec![
            raw("Spring", 0, 400_000),
            raw("Boot.", 400_000, 900_000),
            raw("It", 1_200_000, 1_400_000),
            raw("works", 1_400_000, 1_900_000),
            raw("Thank", 5_000_000, 5_300_000),
            raw("you.", 5_300_000, 5_700_000),
            raw("Next", 10_000_000, 10_400_000),
        ];
        let (w, s, flagged) = assemble(words, &db, Some(-45.0));
        assert_eq!(flagged, 2);
        assert!(w[4].unsupported && w[5].unsupported && !w[6].unsupported);
        assert_eq!(w[3].id, "w3");
        let ranges: Vec<(usize, usize)> = s.iter().map(|x| (x.first_word, x.end_word)).collect();
        assert_eq!(ranges, vec![(0, 2), (2, 4), (4, 6), (6, 7)]);
        assert_eq!(s[1].id, "s1");
    }

    #[test]
    fn joins_words_and_resolves_ids() {
        assert_eq!(join_words(["Hello", ",", "world", "।"].into_iter()), "Hello, world।");
        let (w, s, _) = assemble(
            vec![RawWord {
                start_us: 0,
                end_us: 10,
                text: "a".into(),
                p: 1.0,
            }],
            &[],
            None,
        );
        let t = Transcript {
            asset_id: "A".into(),
            engine: "e".into(),
            model: "m".into(),
            language: "en".into(),
            config_key: "k".into(),
            word_timing: "dtw".into(),
            words: w,
            segments: s,
            notes: vec![],
            created_at: String::new(),
        };
        assert_eq!(t.word_index("w0"), Some(0));
        assert_eq!(t.word_index("w1"), None);
        assert_eq!(t.word_index("x0"), None);
    }
}
