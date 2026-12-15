//! Local speech-edit candidates from the transcript (master prompt §8):
//! filler sounds, accidental repetitions and retakes. Deterministic rules,
//! review-only (AGENTS rule 3). Cut points sit in the middle of the pauses
//! between words, so no kept word is clipped.

use super::{Transcript, Word, join_words};
use crate::timeline::Us;
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpeechCut {
    pub kind: &'static str, // filler | repeat | retake
    pub start_us: Us,
    pub end_us: Us,
    pub word_ids: Vec<String>,
    pub removed_text: String,
    pub kept_text: String,
    pub reason: String,
}

/// Correction phrases (English, Hinglish in Latin script, Hindi in Devanagari).
const MARKERS: &[&[&str]] = &[
    &["sorry"],
    &["let", "me", "repeat"],
    &["let", "me", "say", "that", "again"],
    &["let", "me", "start", "again"],
    &["one", "more", "time"],
    &["phir", "se"],
    &["fir", "se"],
    &["dobara"],
    &["galat", "bol", "diya"],
    &["सॉरी"],
    &["सॉरी।"],
    &["माफ़", "कीजिए"],
    &["दोबारा"],
    &["फिर", "से"],
    &["गलत", "बोल", "दिया"],
];

pub fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || matches!(*c, '\u{0900}'..='\u{097F}'))
        .filter(|c| !matches!(*c, '।' | '॥'))
        .flat_map(char::to_lowercase)
        .collect()
}

fn ends_sentence(w: &Word) -> bool {
    w.shown().trim_end().ends_with(['.', '?', '!', '।', '॥'])
}

/// Spoken words only (hallucinations over silence excluded), with original indices.
fn spoken(t: &Transcript) -> Vec<(usize, &Word, String)> {
    t.words
        .iter()
        .enumerate()
        .filter(|(_, w)| !w.unsupported)
        .map(|(i, w)| (i, w, norm(w.shown())))
        .filter(|(_, _, n)| !n.is_empty())
        .collect()
}

/// Range [first, last] of spoken words → source cut in the middle of the surrounding pauses.
fn cut_range(sp: &[(usize, &Word, String)], first: usize, last: usize) -> (Us, Us) {
    let a = sp[first].1.start_us;
    let b = sp[last].1.end_us;
    let start = if first > 0 { (sp[first - 1].1.end_us.min(a) + a) / 2 } else { a };
    let end = if last + 1 < sp.len() {
        (b + sp[last + 1].1.start_us.max(b)) / 2
    } else {
        b
    };
    (start, end)
}

/// Cut points for removing the contiguous spoken words `ids` (in transcript order),
/// half-way into the surrounding pauses. None if the ids are unknown or not contiguous.
pub fn word_range(t: &Transcript, ids: &[String]) -> Option<(Us, Us, String)> {
    let sp = spoken(t);
    let pos: Vec<usize> = ids.iter().map(|id| sp.iter().position(|x| &x.1.id == id)).collect::<Option<_>>()?;
    let (first, last) = (*pos.iter().min()?, *pos.iter().max()?);
    if last - first + 1 != pos.len() {
        return None;
    }
    let (s, e) = cut_range(&sp, first, last);
    Some((s, e, join_words(sp[first..=last].iter().map(|x| x.1.shown()))))
}

fn make(kind: &'static str, sp: &[(usize, &Word, String)], first: usize, last: usize, kept: String, reason: String) -> SpeechCut {
    let (s, e) = cut_range(sp, first, last);
    SpeechCut {
        kind,
        start_us: s,
        end_us: e,
        word_ids: sp[first..=last].iter().map(|x| x.1.id.clone()).collect(),
        removed_text: join_words(sp[first..=last].iter().map(|x| x.1.shown())),
        kept_text: kept,
        reason,
    }
}

fn context(sp: &[(usize, &Word, String)], from: usize, n: usize) -> String {
    join_words(sp[from.min(sp.len())..(from + n).min(sp.len())].iter().map(|x| x.1.shown()))
}

pub fn fillers(t: &Transcript, filler_words: &[String]) -> Vec<SpeechCut> {
    let set: Vec<String> = filler_words.iter().map(|f| norm(f)).filter(|f| !f.is_empty()).collect();
    let sp = spoken(t);
    let mut out = Vec::new();
    let mut i = 0;
    while i < sp.len() {
        if set.contains(&sp[i].2) {
            let mut j = i;
            while j + 1 < sp.len() && set.contains(&sp[j + 1].2) {
                j += 1;
            }
            out.push(make(
                "filler",
                &sp,
                i,
                j,
                context(&sp, j + 1, 6),
                format!("Filler sound \"{}\"", join_words(sp[i..=j].iter().map(|x| x.1.shown()))),
            ));
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

/// Immediate repetition of 1–4 words ("the the", "we will we will"). The first
/// copy is suggested; single numbers and words that are often repeated on
/// purpose ("very very", "bahut bahut") are left alone.
pub fn repeats(t: &Transcript, filler_words: &[String]) -> Vec<SpeechCut> {
    let fill: Vec<String> = filler_words.iter().map(|f| norm(f)).collect();
    const INTENTIONAL: &[&str] = &[
        "very",
        "bahut",
        "बहुत",
        "no",
        "nahi",
        "नहीं",
        "haan",
        "हाँ",
        "yes",
        "bye",
        "again",
        "slowly",
        "dheere",
        "धीरे",
        "जल्दी",
        "jaldi",
    ];
    let sp = spoken(t);
    let mut out: Vec<SpeechCut> = Vec::new();
    let mut i = 0;
    'outer: while i < sp.len() {
        for n in (1..=4usize).rev() {
            if i + 2 * n > sp.len() {
                continue;
            }
            let same = (0..n).all(|k| sp[i + k].2 == sp[i + n + k].2);
            if !same {
                continue;
            }
            let gap = sp[i + n].1.start_us - sp[i + n - 1].1.end_us;
            let max_gap = if n == 1 { 500_000 } else { 1_500_000 };
            let single_skip = n == 1
                && (INTENTIONAL.contains(&sp[i].2.as_str()) || fill.contains(&sp[i].2) || sp[i].2.chars().all(|c| c.is_ascii_digit()));
            let crosses_sentence = ends_sentence(sp[i + n - 1].1);
            if gap > max_gap || single_skip || crosses_sentence {
                continue;
            }
            let rep = join_words(sp[i..i + n].iter().map(|x| x.1.shown()));
            out.push(make(
                "repeat",
                &sp,
                i,
                i + n - 1,
                context(&sp, i + n, 8),
                format!("Repeated \"{rep}\""),
            ));
            i += n;
            continue 'outer;
        }
        i += 1;
    }
    out
}

fn sentence_start(sp: &[(usize, &Word, String)], before: usize) -> usize {
    let mut s = before;
    while s > 0 && !ends_sentence(sp[s - 1].1) && sp[s].1.start_us - sp[s - 1].1.end_us < 1_500_000 {
        s -= 1;
    }
    s
}

fn ends_clause(w: &Word) -> bool {
    ends_sentence(w) || w.shown().trim_end().ends_with([',', ';', ':', '—'])
}

fn clause_start(sp: &[(usize, &Word, String)], before: usize) -> usize {
    let mut s = before;
    while s > 0 && !ends_clause(sp[s - 1].1) && sp[s].1.start_us - sp[s - 1].1.end_us < SENTENCE_PAUSE_US {
        s -= 1;
    }
    s
}

fn clause_end(sp: &[(usize, &Word, String)], from: usize) -> usize {
    let mut e = from;
    while e + 1 < sp.len() && !ends_clause(sp[e].1) && sp[e + 1].1.start_us - sp[e].1.end_us < SENTENCE_PAUSE_US {
        e += 1;
    }
    e
}

fn sentence_end(sp: &[(usize, &Word, String)], from: usize) -> usize {
    let mut e = from;
    while e + 1 < sp.len() && !ends_sentence(sp[e].1) && sp[e + 1].1.start_us - sp[e].1.end_us < SENTENCE_PAUSE_US {
        e += 1;
    }
    e
}

fn similarity(a: &[(usize, &Word, String)], b: &[(usize, &Word, String)]) -> (usize, f64) {
    let prefix = a.iter().zip(b).take_while(|(x, y)| x.2 == y.2).count();
    let sa: std::collections::HashSet<&str> = a.iter().map(|x| x.2.as_str()).collect();
    let sb: std::collections::HashSet<&str> = b.iter().map(|x| x.2.as_str()).collect();
    let inter = sa.intersection(&sb).count() as f64;
    let union = sa.union(&sb).count().max(1) as f64;
    (prefix, inter / union)
}

/// A pause this long ends a sentence even without punctuation.
const SENTENCE_PAUSE_US: Us = 800_000;

/// Longest acceptable retake removal (anything longer is left to the creator).
const MAX_RETAKE_US: Us = 30_000_000;

/// "X is a language … sorry … X is a framework": the abandoned take and the
/// marker are suggested when the restated sentence resembles it. Also restarts
/// without a marker when two consecutive sentences open with the same ≥ 3 words
/// and the first is the shorter (abandoned) one.
pub fn retakes(t: &Transcript) -> Vec<SpeechCut> {
    let sp = spoken(t);
    let mut out: Vec<SpeechCut> = Vec::new();
    let mut taken_until = 0usize;
    let mut m = 0;
    while m < sp.len() {
        let hit = MARKERS
            .iter()
            .find(|mk| mk.len() + m <= sp.len() && mk.iter().enumerate().all(|(k, w)| sp[m + k].2 == norm(w)));
        if let Some(mk) = hit {
            let marker_end = m + mk.len() - 1;
            if m > 0 && marker_end + 1 < sp.len() {
                // Smallest unit first: the clause before the marker against the clause after
                // it, then whole sentences (whisper often joins a retake with commas).
                let found = [
                    (clause_start(&sp, m - 1), clause_end(&sp, marker_end + 1)),
                    (sentence_start(&sp, m - 1), sentence_end(&sp, marker_end + 1)),
                ]
                .into_iter()
                .map(|(ps, ne)| (ps.max(taken_until), ne))
                .filter(|(ps, _)| *ps < m)
                .find_map(|(ps, ne)| {
                    let (prefix, jac) = similarity(&sp[ps..m], &sp[marker_end + 1..=ne]);
                    let removal = sp[marker_end].1.end_us - sp[ps].1.start_us;
                    ((prefix >= 2 || jac >= 0.5) && removal <= MAX_RETAKE_US).then_some((ps, ne, prefix, jac))
                });
                if let Some((prev_s, next_e, prefix, jac)) = found {
                    let next = &sp[marker_end + 1..=next_e];
                    let marker_text = join_words(sp[m..=marker_end].iter().map(|x| x.1.shown()));
                    out.push(make(
                        "retake",
                        &sp,
                        prev_s,
                        marker_end,
                        join_words(next.iter().map(|x| x.1.shown())),
                        format!(
                            "Retake: \"{marker_text}\" followed by a corrected sentence ({} shared opening words, {:.0}% overlap)",
                            prefix,
                            jac * 100.0
                        ),
                    ));
                    taken_until = marker_end + 1;
                }
            }
            m = marker_end + 1;
            continue;
        }
        m += 1;
    }
    // Restarts without a marker.
    let mut s = 0;
    while s < sp.len() {
        let e = sentence_end(&sp, s);
        if e + 1 >= sp.len() {
            break;
        }
        let e2 = sentence_end(&sp, e + 1);
        let a = &sp[s..=e];
        let b = &sp[e + 1..=e2];
        let (prefix, _) = similarity(a, b);
        let overlaps = out
            .iter()
            .any(|c| c.word_ids.contains(&sp[s].1.id) || c.word_ids.contains(&sp[e].1.id));
        // An abandoned attempt: cut off at a pause (no sentence punctuation), almost
        // entirely repeated at the start of a longer sentence. Parallel sentences that
        // both end properly are teaching content, not restarts.
        let abandoned = !ends_sentence(sp[e].1) && prefix + 1 >= a.len();
        if prefix >= 3 && abandoned && a.len() < b.len() && !overlaps && sp[e].1.end_us - sp[s].1.start_us <= MAX_RETAKE_US {
            out.push(make(
                "retake",
                &sp,
                s,
                e,
                join_words(b.iter().map(|x| x.1.shown())),
                format!("Possible restart: the next sentence begins with the same {prefix} words"),
            ));
        }
        s = e + 1;
    }
    out.sort_by_key(|c| c.start_us);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcribe::{RawWord, assemble};

    /// Words spaced 300 ms apart with 100 ms pauses; "|" inserts a 1 s pause.
    fn t(text: &str) -> Transcript {
        let mut raw = Vec::new();
        let mut at = 0;
        for w in text.split(' ') {
            if w == "|" {
                at += 1_000_000;
                continue;
            }
            raw.push(RawWord {
                start_us: at,
                end_us: at + 200_000,
                text: w.into(),
                p: 0.9,
            });
            at += 300_000;
        }
        let (words, segments, _) = assemble(raw, &[], None);
        Transcript {
            asset_id: "A".into(),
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

    #[test]
    fn hinglish_retake_from_master_prompt() {
        let tr = t("Spring Boot ek programming language hai... sorry... Spring Boot ek framework hai.");
        let r = retakes(&tr);
        assert_eq!(r.len(), 1, "{r:?}");
        assert_eq!(r[0].removed_text, "Spring Boot ek programming language hai... sorry...");
        assert_eq!(r[0].kept_text, "Spring Boot ek framework hai.");
        // Cut from the start of "Spring" to the middle of the pause before the second "Spring".
        assert_eq!(r[0].start_us, 0);
        assert_eq!(r[0].end_us, (tr.words[6].end_us + tr.words[7].start_us) / 2);
        assert!(r[0].end_us <= tr.words[7].start_us, "kept word not clipped");
    }

    #[test]
    fn devanagari_retake() {
        let tr = t("स्प्रिंग बूट एक प्रोग्रामिंग लैंग्वेज है। सॉरी, स्प्रिंग बूट एक फ्रेमवर्क है।");
        let r = retakes(&tr);
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].removed_text.starts_with("स्प्रिंग") && r[0].removed_text.contains("सॉरी"));
        assert_eq!(r[0].kept_text, "स्प्रिंग बूट एक फ्रेमवर्क है।");
    }

    #[test]
    fn intentional_teaching_repetition_is_not_a_retake() {
        // Two different facts with a shared 2-word opening and no marker: keep.
        let tr = t("Java is portable. Java is object oriented and widely used.");
        assert!(retakes(&tr).is_empty());
        // "sorry" followed by unrelated content: keep.
        let tr = t("This loop runs forever. sorry about the noise. Next we open the terminal.");
        assert!(retakes(&tr).is_empty(), "{:?}", retakes(&tr));
    }

    #[test]
    fn restart_without_marker() {
        let tr = t("So the bean factory | So the bean factory creates every bean lazily.");
        let r = retakes(&tr);
        assert_eq!(r.len(), 1, "{r:?}");
        assert_eq!(r[0].removed_text, "So the bean factory");
    }

    #[test]
    fn word_range_needs_contiguous_words_and_cuts_mid_pause() {
        let tr = t("we will create the bean");
        let ids = |v: &[usize]| v.iter().map(|i| tr.words[*i].id.clone()).collect::<Vec<_>>();
        let (s, e, text) = word_range(&tr, &ids(&[2, 1])).unwrap();
        assert_eq!(text, "will create");
        assert!(s < tr.words[1].start_us && s > tr.words[0].end_us);
        assert!(e > tr.words[2].end_us && e < tr.words[3].start_us);
        assert!(word_range(&tr, &ids(&[1, 3])).is_none());
        assert!(word_range(&tr, &["nope".into()]).is_none());
    }

    #[test]
    fn comma_joined_retake_removes_only_the_wrong_clause() {
        // Real whisper output for a spoken correction (tests/transcribe.rs).
        let tr = t("We will learn Spring Boot, the BeanFactory creates every Bean, sorry, the ApplicationContext creates every Bean.");
        let r = retakes(&tr);
        assert_eq!(r.len(), 1, "{r:?}");
        assert_eq!(r[0].removed_text, "the BeanFactory creates every Bean, sorry,");
        assert_eq!(r[0].kept_text, "the ApplicationContext creates every Bean.");
    }

    #[test]
    fn parallel_sentences_are_not_restarts() {
        let tr = t("In Java the class loads. In Java the class initializes its static fields.");
        assert!(retakes(&tr).is_empty());
    }

    #[test]
    fn fillers_and_repeats() {
        let tr = t("um so we we will create the the bean uh uh now. This is very very important.");
        let f = fillers(&tr, &["um".into(), "uh".into()]);
        assert_eq!(f.iter().map(|c| c.removed_text.as_str()).collect::<Vec<_>>(), ["um", "uh uh"]);
        let r = repeats(&tr, &["um".into(), "uh".into()]);
        let texts: Vec<&str> = r.iter().map(|c| c.removed_text.as_str()).collect();
        assert_eq!(texts, ["we", "the"], "\"very very\" is intentional emphasis");
        for c in f.iter().chain(&r) {
            assert!(c.end_us > c.start_us);
            assert_eq!(c.word_ids.len(), c.removed_text.split(' ').count());
        }
    }

    #[test]
    fn hallucinated_words_are_ignored() {
        let mut tr = t("um hello");
        tr.words[0].unsupported = true;
        assert!(fillers(&tr, &["um".into()]).is_empty());
    }
}
