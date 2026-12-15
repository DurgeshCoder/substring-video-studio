//! Captions on the edited timeline (master prompt §11). Word times are mapped
//! from source to output through the layout; words that were cut are dropped,
//! so captions stay in sync with every trim, cut and speed-up.

use super::{Transcript, join_words};
use crate::timeline::{Layout, Us};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CaptionWord {
    pub start_us: Us,
    pub end_us: Us,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Cue {
    pub start_us: Us,
    pub end_us: Us,
    pub text: String,
    pub words: Vec<CaptionWord>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CueStyle {
    pub max_chars: usize,
    pub max_us: Us,
    /// One word per cue (word-level captions).
    pub per_word: bool,
}

impl Default for CueStyle {
    fn default() -> Self {
        Self {
            max_chars: 84,
            max_us: 6_000_000,
            per_word: false,
        }
    }
}

const GAP_BREAK_US: Us = 700_000;
const MIN_CUE_US: Us = 700_000;

/// Output-time words of the whole lecture, in order.
pub fn timeline_words(l: &Layout, transcripts: &HashMap<String, &Transcript>) -> Vec<(CaptionWord, bool)> {
    let mut out: Vec<(CaptionWord, bool)> = Vec::new();
    for (pi, p) in l.parts.iter().enumerate() {
        let Some(t) = transcripts.get(&p.asset_id) else { continue };
        let speed = p.speed.max(1.0);
        let map = |src: Us| p.out_start_us + ((src - p.source_in_us) as f64 / speed).round() as Us;
        let mut first_in_part = true;
        for w in t.words.iter().filter(|w| !w.unsupported) {
            let mid = (w.start_us + w.end_us) / 2;
            if mid < p.source_in_us || mid >= p.source_out_us {
                continue;
            }
            let s = map(w.start_us.max(p.source_in_us));
            let e = map(w.end_us.min(p.source_out_us));
            // Crossfades overlap parts: never go backwards in output time.
            let s = out.last().map_or(s, |(lw, _)| s.max(lw.end_us));
            if e <= s {
                continue;
            }
            out.push((
                CaptionWord {
                    start_us: s,
                    end_us: e,
                    text: w.shown().to_string(),
                },
                first_in_part && pi > 0,
            ));
            first_in_part = false;
        }
    }
    out
}

pub fn build_cues(words: &[(CaptionWord, bool)], style: &CueStyle) -> Vec<Cue> {
    let mut cues: Vec<Cue> = Vec::new();
    let mut cur: Vec<CaptionWord> = Vec::new();
    let flush = |cur: &mut Vec<CaptionWord>, cues: &mut Vec<Cue>| {
        if cur.is_empty() {
            return;
        }
        let text = join_words(cur.iter().map(|w| w.text.as_str()));
        cues.push(Cue {
            start_us: cur[0].start_us,
            end_us: cur[cur.len() - 1].end_us,
            text,
            words: std::mem::take(cur),
        });
    };
    for (w, part_start) in words {
        if let Some(last) = cur.last() {
            let text_len: usize = cur.iter().map(|x| x.text.chars().count() + 1).sum::<usize>() + w.text.chars().count();
            let brk = style.per_word
                || *part_start
                || w.start_us - last.end_us >= GAP_BREAK_US
                || w.end_us - cur[0].start_us > style.max_us
                || text_len > style.max_chars
                || last.text.ends_with(['.', '?', '!', '।']);
            if brk {
                flush(&mut cur, &mut cues);
            }
        }
        cur.push(w.clone());
    }
    flush(&mut cur, &mut cues);
    // Readability: stretch short cues into the following silence.
    for i in 0..cues.len() {
        let limit = cues.get(i + 1).map_or(Us::MAX, |n| n.start_us);
        if cues[i].end_us - cues[i].start_us < MIN_CUE_US {
            cues[i].end_us = (cues[i].start_us + MIN_CUE_US).min(limit);
        }
    }
    cues
}

/// Splits a cue into at most two balanced lines.
pub fn wrap(text: &str, max_line: usize) -> String {
    if text.chars().count() <= max_line {
        return text.to_string();
    }
    let words: Vec<&str> = text.split(' ').collect();
    let total = text.chars().count();
    let mut best = (usize::MAX, 1);
    let mut acc = 0;
    for i in 1..words.len() {
        acc += words[i - 1].chars().count() + 1;
        let diff = (acc as isize - (total - acc) as isize).unsigned_abs();
        if diff < best.0 {
            best = (diff, i);
        }
    }
    format!("{}\n{}", words[..best.1].join(" "), words[best.1..].join(" "))
}

fn stamp(us: Us, sep: char) -> String {
    let ms = us.max(0) / 1000;
    format!(
        "{:02}:{:02}:{:02}{sep}{:03}",
        ms / 3_600_000,
        (ms / 60_000) % 60,
        (ms / 1000) % 60,
        ms % 1000
    )
}

pub fn to_srt(cues: &[Cue]) -> String {
    let mut o = String::new();
    for (i, c) in cues.iter().enumerate() {
        o.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            stamp(c.start_us, ','),
            stamp(c.end_us, ','),
            wrap(&c.text, 42)
        ));
    }
    o
}

/// WebVTT; with `karaoke`, inline word timestamps let players highlight the current word.
pub fn to_vtt(cues: &[Cue], karaoke: bool) -> String {
    let mut o = String::from("WEBVTT\n\n");
    for c in cues {
        let body = if karaoke && c.words.len() > 1 {
            let mut b = String::new();
            for (i, w) in c.words.iter().enumerate() {
                if i > 0 {
                    b.push_str(&format!(" <{}>", stamp(w.start_us, '.')));
                }
                b.push_str(&vtt_escape(&w.text));
            }
            b
        } else {
            wrap(&vtt_escape(&c.text), 42)
        };
        o.push_str(&format!("{} --> {}\n{}\n\n", stamp(c.start_us, '.'), stamp(c.end_us, '.'), body));
    }
    o
}

fn vtt_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::*;
    use crate::transcribe::{RawWord, assemble};

    fn transcript(asset: &str, words: &[(&str, Us, Us)]) -> Transcript {
        let raw = words
            .iter()
            .map(|(t, s, e)| RawWord {
                start_us: *s,
                end_us: *e,
                text: t.to_string(),
                p: 0.9,
            })
            .collect();
        let (words, segments, _) = assemble(raw, &[], None);
        Transcript {
            asset_id: asset.into(),
            engine: "t".into(),
            model: "t".into(),
            language: "en".into(),
            config_key: "k".into(),
            word_timing: "dtw".into(),
            words,
            segments,
            notes: vec![],
            created_at: String::new(),
        }
    }

    fn part(id: &str, asset: &str, i: Us, o: Us) -> Part {
        Part {
            id: id.into(),
            asset_id: asset.into(),
            source_in_us: i,
            source_out_us: o,
            asset_duration_us: 100_000_000,
            speed: 1.0,
            volume: 1.0,
        }
    }

    #[test]
    fn captions_follow_cuts_and_trims() {
        // Source: "Spring Boot is a language. sorry. Spring Boot is a framework."
        let t = transcript(
            "A",
            &[
                ("Spring", 1_000_000, 1_300_000),
                ("Boot", 1_300_000, 1_600_000),
                ("is", 1_600_000, 1_700_000),
                ("a", 1_700_000, 1_800_000),
                ("language.", 1_800_000, 2_400_000),
                ("sorry.", 2_600_000, 3_000_000),
                ("Spring", 3_200_000, 3_500_000),
                ("Boot", 3_500_000, 3_800_000),
                ("is", 3_800_000, 3_900_000),
                ("a", 3_900_000, 4_000_000),
                ("framework.", 4_000_000, 4_600_000),
            ],
        );
        // Trimmed start at 0.5 s; the retake 1.0–3.2 s was cut.
        let tl = Timeline {
            parts: vec![part("p1", "A", 500_000, 1_000_000), part("p2", "A", 3_200_000, 10_000_000)],
            joins: vec![Join {
                kind: JoinKind::Cut,
                duration_us: 0,
            }],
            join_pause_us: 0,
            ..Default::default()
        };
        let l = compute_layout(&tl, &HashMap::new());
        let map: HashMap<String, &Transcript> = [("A".to_string(), &t)].into();
        let words = timeline_words(&l, &map);
        let cues = build_cues(&words, &CueStyle::default());
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].text, "Spring Boot is a framework.");
        assert_eq!(cues[0].start_us, 500_000, "3.2 s source → 0.5 s output");
        let srt = to_srt(&cues);
        assert!(
            srt.starts_with("1\n00:00:00,500 --> 00:00:01,900\nSpring Boot is a framework."),
            "{srt}"
        );
        let vtt = to_vtt(&cues, true);
        assert!(vtt.contains("Spring <00:00:00.800>Boot"), "{vtt}");
    }

    #[test]
    fn speed_up_and_line_limits() {
        let mut ws = Vec::new();
        for i in 0..30 {
            ws.push(("word", i * 300_000, i * 300_000 + 250_000));
        }
        let t = transcript("A", &ws);
        let mut p = part("p", "A", 0, 9_000_000);
        p.speed = 2.0;
        let tl = Timeline {
            parts: vec![p],
            join_pause_us: 0,
            ..Default::default()
        };
        let l = compute_layout(&tl, &HashMap::new());
        let map: HashMap<String, &Transcript> = [("A".to_string(), &t)].into();
        let words = timeline_words(&l, &map);
        assert_eq!(words[10].0.start_us, 1_500_000, "2× halves the time");
        let cues = build_cues(&words, &CueStyle::default());
        assert!(cues.iter().all(|c| c.text.chars().count() <= 84));
        assert!(cues.windows(2).all(|w| w[0].end_us <= w[1].start_us));
        assert!(wrap(&cues[0].text, 42).lines().count() <= 2);
        let per_word = build_cues(
            &words,
            &CueStyle {
                per_word: true,
                ..Default::default()
            },
        );
        assert_eq!(per_word.len(), 30);
    }

    #[test]
    fn devanagari_and_escaping() {
        let t = transcript("A", &[("आज", 0, 300_000), ("हम", 300_000, 600_000), ("<b>", 600_000, 900_000)]);
        let tl = Timeline {
            parts: vec![part("p", "A", 0, 2_000_000)],
            join_pause_us: 0,
            ..Default::default()
        };
        let l = compute_layout(&tl, &HashMap::new());
        let map: HashMap<String, &Transcript> = [("A".to_string(), &t)].into();
        let cues = build_cues(&timeline_words(&l, &map), &CueStyle::default());
        assert_eq!(cues[0].text, "आज हम <b>");
        assert!(to_vtt(&cues, false).contains("आज हम &lt;b&gt;"));
    }
}
