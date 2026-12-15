//! Lecture chapters on the *edited* timeline (master prompt §16): one chapter
//! per recorded part, plus the recording's own chapter markers (OBS), mapped
//! from source time through the layout, plus approved topic chapters
//! (`Timeline::chapter_marks`). Deterministic; no AI involved. Titles
//! come from file names / container metadata (untrusted, sanitized) unless the
//! creator renamed them (`Timeline::chapter_titles`).

use super::layout::{Layout, source_to_output};
use super::model::*;
use crate::media::probe::Chapter as ContainerChapter;
use serde::Serialize;

/// YouTube: first chapter at 0:00, at least 3 chapters, each at least 10 s.
pub const MIN_CHAPTER_US: Us = 10_000_000;
pub const MIN_YOUTUBE_CHAPTERS: usize = 3;
pub const MAX_TITLE_CHARS: usize = 100;

pub struct ChapterSource<'a> {
    pub asset_id: &'a str,
    pub display_name: &'a str,
    pub container: &'a [ContainerChapter],
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    /// Stable key for title overrides: `part:<asset>` or `rec:<asset>:<n>`.
    pub key: String,
    pub start_us: Us,
    pub end_us: Us,
    pub title: String,
    /// part | recording | topic
    pub origin: String,
    pub renamed: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChapterSet {
    pub chapters: Vec<Chapter>,
    pub youtube_ok: bool,
    pub notes: Vec<String>,
}

/// Removes control characters, collapses whitespace, caps the length.
pub fn sanitize_title(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    cleaned.chars().take(MAX_TITLE_CHARS).collect()
}

/// "12.1 BeansScope Masterclass.mp4" → "BeansScope Masterclass". Keeps the
/// name when stripping would leave nothing.
pub fn title_from_file(name: &str) -> String {
    let stem = match name.rfind('.') {
        Some(i) if i > 0 && name.len() - i <= 5 => &name[..i],
        _ => name,
    };
    let stem = sanitize_title(&stem.replace('_', " "));
    let rest = stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ' || c == '-');
    if rest.is_empty() { stem } else { rest.to_string() }
}

struct Cand {
    key: String,
    start: Us,
    title: String,
    origin: &'static str,
}

pub fn generate(t: &Timeline, l: &Layout, sources: &[ChapterSource]) -> ChapterSet {
    let mut notes = Vec::new();
    // Once topic chapters (what is taught, from the transcript) are approved,
    // they are the chapters: part file names and recording markers are not used.
    let topic_mode = !t.chapter_marks.is_empty();
    let mut cands: Vec<Cand> = Vec::new();
    let mut seen_assets: Vec<&str> = Vec::new();
    for p in &l.parts {
        if seen_assets.contains(&p.asset_id.as_str()) {
            continue; // a part split by cuts/speed-ups is still one chapter
        }
        seen_assets.push(&p.asset_id);
        let Some(src) = sources.iter().find(|s| s.asset_id == p.asset_id) else {
            continue;
        };
        if !topic_mode {
            cands.push(Cand {
                key: format!("part:{}", p.asset_id),
                start: p.out_start_us,
                title: title_from_file(src.display_name),
                origin: "part",
            });
        }
        for m in t.chapter_marks.iter().filter(|m| m.asset_id == p.asset_id) {
            match source_to_output(l, &m.asset_id, m.source_us) {
                Some(out) => cands.push(Cand {
                    key: format!("topic:{}", m.id),
                    start: out,
                    title: m.title.clone(),
                    origin: "topic",
                }),
                None => notes.push(format!("Topic chapter \"{}\" was cut out; skipped.", m.title)),
            }
        }
        for (n, c) in src.container.iter().enumerate().filter(|_| !topic_mode) {
            match source_to_output(l, src.asset_id, c.start_us) {
                Some(out) => cands.push(Cand {
                    key: format!("rec:{}:{n}", src.asset_id),
                    start: out,
                    title: c
                        .title
                        .as_deref()
                        .map(sanitize_title)
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("Chapter {}", n + 1)),
                    origin: "recording",
                }),
                None => notes.push(format!(
                    "Recording marker at {:.1} s in \"{}\" was trimmed out; skipped.",
                    c.start_us as f64 / 1e6,
                    src.display_name
                )),
            }
        }
    }
    if topic_mode {
        notes.push("Chapters come from the topics taught (transcript); part file names are not used.".into());
    }
    // Earlier first; a part start wins over a recording marker at the same time.
    cands.sort_by_key(|c| (c.start, c.origin != "part"));
    let total = l.total_us;
    let mut kept: Vec<Cand> = Vec::new();
    for c in cands {
        match kept.last() {
            Some(prev) if c.start - prev.start < MIN_CHAPTER_US => {
                notes.push(format!("\"{}\" starts less than 10 s after \"{}\"; merged.", c.title, prev.title))
            }
            _ => kept.push(c),
        }
    }
    if let Some(first) = kept.first_mut() {
        first.start = 0;
    }
    while kept.len() > 1 && total - kept.last().map_or(0, |c| c.start) < MIN_CHAPTER_US {
        let c = kept.pop().unwrap();
        notes.push(format!("\"{}\" is less than 10 s before the end; merged.", c.title));
    }
    let chapters: Vec<Chapter> = kept
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let over = t.chapter_titles.get(&c.key).map(|s| sanitize_title(s)).filter(|s| !s.is_empty());
            Chapter {
                key: c.key.clone(),
                start_us: c.start,
                end_us: kept.get(i + 1).map_or(total, |n| n.start),
                renamed: over.is_some(),
                title: over.unwrap_or_else(|| c.title.clone()),
                origin: c.origin.into(),
            }
        })
        .collect();
    let youtube_ok = chapters.len() >= MIN_YOUTUBE_CHAPTERS;
    if !chapters.is_empty() && !youtube_ok {
        notes.push(format!(
            "YouTube shows chapters only when there are at least {MIN_YOUTUBE_CHAPTERS}, each 10 s or longer (this lecture has {}).",
            chapters.len()
        ));
    }
    ChapterSet {
        chapters,
        youtube_ok,
        notes,
    }
}

fn stamp(us: Us, hours: bool) -> String {
    let s = us.max(0) / 1_000_000;
    if hours {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// "00:00 Title" lines for a YouTube description (H:MM:SS when ≥ 1 hour).
pub fn youtube_text(set: &ChapterSet, total_us: Us) -> String {
    let hours = total_us >= 3_600_000_000;
    set.chapters
        .iter()
        .map(|c| format!("{} {}", stamp(c.start_us, hours), c.title))
        .collect::<Vec<_>>()
        .join("\n")
}

fn meta_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(ch, '=' | ';' | '#' | '\\' | '\n') {
            o.push('\\');
        }
        o.push(ch);
    }
    o
}

/// FFMETADATA1 document embedding the chapters in an exported file.
pub fn ffmetadata(set: &ChapterSet) -> String {
    let mut o = String::from(";FFMETADATA1\n");
    for c in &set.chapters {
        o.push_str(&format!(
            "[CHAPTER]\nTIMEBASE=1/1000\nSTART={}\nEND={}\ntitle={}\n",
            c.start_us / 1000,
            c.end_us / 1000,
            meta_escape(&c.title)
        ));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::layout::compute;
    use std::collections::HashMap;

    fn part(id: &str, asset: &str, i: Us, o: Us, d: Us) -> Part {
        Part {
            id: id.into(),
            asset_id: asset.into(),
            source_in_us: i,
            source_out_us: o,
            asset_duration_us: d,
            speed: 1.0,
            volume: 1.0,
        }
    }
    const M: Us = 60_000_000;
    fn cut() -> Join {
        Join {
            kind: JoinKind::Cut,
            duration_us: 0,
        }
    }

    fn lecture() -> Timeline {
        // Part 1 trimmed to [2 s, 8 min); part 1 split by a cut gap; parts 2 and 3 whole.
        Timeline {
            parts: vec![
                part("a1", "A", 2_000_000, 4 * M, 8 * M),
                part("a2", "A", 4 * M + 5_000_000, 8 * M, 8 * M),
                part("b", "B", 0, 7 * M, 7 * M),
                part("c", "C", 0, 7 * M, 7 * M),
            ],
            joins: vec![cut(), cut(), cut()],
            join_pause_us: 0,
            ..Default::default()
        }
    }

    #[test]
    fn titles_from_file_names_are_clean() {
        assert_eq!(title_from_file("12.1 BeansScope Masterclass.mp4"), "BeansScope Masterclass");
        assert_eq!(title_from_file("03 - Intro_to_Java.mkv"), "Intro to Java");
        assert_eq!(title_from_file("2024.mp4"), "2024");
        assert_eq!(sanitize_title("a\u{7}b\n  c"), "a b c");
        assert_eq!(sanitize_title(&"x".repeat(300)).len(), MAX_TITLE_CHARS);
    }

    #[test]
    fn one_chapter_per_part_on_edited_timeline() {
        let t = lecture();
        let l = compute(&t, &HashMap::new());
        let src = [
            ChapterSource {
                asset_id: "A",
                display_name: "12.1 Beans.mp4",
                container: &[],
            },
            ChapterSource {
                asset_id: "B",
                display_name: "12.2 Scopes.mp4",
                container: &[],
            },
            ChapterSource {
                asset_id: "C",
                display_name: "12.3 Summary.mp4",
                container: &[],
            },
        ];
        let set = generate(&t, &l, &src);
        let starts: Vec<Us> = set.chapters.iter().map(|c| c.start_us).collect();
        // Part 1 output = (4 min − 2 s) + (4 min − 5 s) = 8 min − 7 s.
        assert_eq!(starts, vec![0, 8 * M - 7_000_000, 15 * M - 7_000_000]);
        assert_eq!(set.chapters[0].title, "Beans");
        assert_eq!(set.chapters[2].end_us, l.total_us);
        assert!(set.youtube_ok);
        assert_eq!(youtube_text(&set, l.total_us), "00:00 Beans\n07:53 Scopes\n14:53 Summary");
    }

    #[test]
    fn topic_marks_replace_part_chapters_follow_cuts_and_skip_when_cut_out() {
        let mut t = lecture();
        let mark = |id: &str, asset: &str, s: Us, title: &str| ChapterMark {
            id: id.into(),
            asset_id: asset.into(),
            source_us: s,
            title: title.into(),
        };
        let op = crate::timeline::Op::SetChapterMarks {
            marks: vec![
                mark("t0", "A", 2_000_000, "What is a Spring bean"),
                mark("t1", "A", 5 * M, "Bean scopes"),         // after the cut gap
                mark("t2", "A", 4 * M + 1_000_000, "Gone"),    // inside the cut gap
                mark("t3", "B", 30_000_000, "Prototype demo"), // inside part 2
            ],
        };
        t = crate::timeline::apply(&t, &op).unwrap();
        t = crate::timeline::apply(
            &t,
            &crate::timeline::Op::SetChapterTitle {
                key: "topic:t1".into(),
                title: "Singleton vs prototype".into(),
            },
        )
        .unwrap();
        let l = compute(&t, &HashMap::new());
        let rec = [crate::media::probe::Chapter {
            start_us: 3 * M,
            end_us: 4 * M,
            title: Some("OBS marker".into()),
        }];
        let src = [
            ChapterSource {
                asset_id: "A",
                display_name: "12.1 Beans.mp4",
                container: &rec,
            },
            ChapterSource {
                asset_id: "B",
                display_name: "12.2 Scopes.mp4",
                container: &[],
            },
            ChapterSource {
                asset_id: "C",
                display_name: "12.3 Summary.mp4",
                container: &[],
            },
        ];
        let set = generate(&t, &l, &src);
        let got: Vec<(&str, Us, &str)> = set
            .chapters
            .iter()
            .map(|c| (c.key.as_str(), c.start_us, c.title.as_str()))
            .collect();
        // Only taught topics: no part file names, no recording markers.
        assert_eq!(
            got,
            vec![
                ("topic:t0", 0, "What is a Spring bean"),
                // 5 min source in part a2 → (4 min − 2 s) + (5 min − 4 min 5 s) = 4 min 53 s.
                ("topic:t1", 4 * M + 53_000_000, "Singleton vs prototype"),
                // Part B starts at 8 min − 7 s; 30 s into it.
                ("topic:t3", 8 * M + 23_000_000, "Prototype demo"),
            ]
        );
        assert!(set.youtube_ok);
        assert!(set.notes.iter().any(|n| n.contains("Gone")));
        // Marks outside the recording or for unknown parts are refused.
        let bad = crate::timeline::Op::SetChapterMarks {
            marks: vec![mark("x", "Z", 0, "t")],
        };
        assert!(crate::timeline::apply(&t, &bad).is_err());
        let bad = crate::timeline::Op::SetChapterMarks {
            marks: vec![mark("x", "A", 9 * M, "t")],
        };
        assert!(crate::timeline::apply(&t, &bad).is_err());
        // Clearing the topics brings the part chapters back.
        let cleared = crate::timeline::apply(&t, &crate::timeline::Op::SetChapterMarks { marks: vec![] }).unwrap();
        assert!(generate(&cleared, &l, &src).chapters[0].key.starts_with("part:"));
    }

    #[test]
    fn recording_markers_map_through_cuts_and_short_ones_merge() {
        let t = lecture();
        let l = compute(&t, &HashMap::new());
        let marks = [
            // inside the cut gap [4 min, 4 min + 5 s): skipped
            ContainerChapter {
                start_us: 4 * M + 1_000_000,
                end_us: 4 * M + 2_000_000,
                title: Some("gone".into()),
            },
            // 6 min in source → output (4 min − 2 s) + (6 min − 4 min − 5 s)
            ContainerChapter {
                start_us: 6 * M,
                end_us: 7 * M,
                title: Some("Bean\u{0}Factory".into()),
            },
            // 5 s into part 1 → within 10 s of the part start: merged
            ContainerChapter {
                start_us: 7_000_000,
                end_us: 9_000_000,
                title: None,
            },
        ];
        let src = [
            ChapterSource {
                asset_id: "A",
                display_name: "a.mp4",
                container: &marks,
            },
            ChapterSource {
                asset_id: "B",
                display_name: "b.mp4",
                container: &[],
            },
            ChapterSource {
                asset_id: "C",
                display_name: "c.mp4",
                container: &[],
            },
        ];
        let set = generate(&t, &l, &src);
        let rec: Vec<&Chapter> = set.chapters.iter().filter(|c| c.origin == "recording").collect();
        assert_eq!(rec.len(), 1);
        assert_eq!(rec[0].title, "Bean Factory");
        assert_eq!(rec[0].start_us, 4 * M - 2_000_000 + 2 * M - 5_000_000);
        assert_eq!(
            set.notes
                .iter()
                .filter(|n| n.contains("trimmed out") || n.contains("merged"))
                .count(),
            2
        );
        let starts: Vec<Us> = set.chapters.iter().map(|c| c.start_us).collect();
        assert!(starts.windows(2).all(|w| w[1] - w[0] >= MIN_CHAPTER_US));
    }

    #[test]
    fn renamed_titles_and_youtube_minimum() {
        let mut t = lecture();
        t.parts.truncate(2);
        t.joins.truncate(1);
        t.chapter_titles.insert("part:A".into(), "  Bean   lifecycle ".into());
        let l = compute(&t, &HashMap::new());
        let src = [ChapterSource {
            asset_id: "A",
            display_name: "a.mp4",
            container: &[],
        }];
        let set = generate(&t, &l, &src);
        assert_eq!(set.chapters.len(), 1);
        assert_eq!(set.chapters[0].title, "Bean lifecycle");
        assert!(set.chapters[0].renamed);
        assert!(!set.youtube_ok && !set.notes.is_empty());
    }

    #[test]
    fn ffmetadata_escapes_special_characters() {
        let set = ChapterSet {
            chapters: vec![Chapter {
                key: "k".into(),
                start_us: 0,
                end_us: 12_345_678,
                title: "a=b;c#d\\e".into(),
                origin: "part".into(),
                renamed: false,
            }],
            youtube_ok: false,
            notes: vec![],
        };
        assert_eq!(
            ffmetadata(&set),
            ";FFMETADATA1\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=12345\ntitle=a\\=b\\;c\\#d\\\\e\n"
        );
        assert_eq!(stamp(3_725_000_000, true), "1:02:05");
    }
}
