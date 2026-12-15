//! Output-time layout shared by preview and render. Transitions and fades are
//! clamped so they never overlap detected speech (PRD §6.2).

use super::model::*;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PartLayout {
    pub part_id: String,
    pub asset_id: String,
    /// Effective source range played (the part's trim, tightened at joins to the pause target).
    pub source_in_us: Us,
    pub source_out_us: Us,
    pub out_start_us: Us,
    pub out_end_us: Us,
    /// Playback speed (output time × speed = source time).
    pub speed: f64,
    /// Audio gain (0 = muted, 1 = as recorded, up to 2).
    pub volume: f64,
    /// Join smoothing: fade the non-speech lead-in up over this long from the part start (0 = none).
    pub audio_lead_fade_us: Us,
    /// Join smoothing: fade the non-speech tail down over this long before the part end (0 = none).
    pub audio_tail_fade_us: Us,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JoinLayout {
    pub kind: JoinKind,
    pub requested_us: Us,
    pub effective_us: Us,
    pub clamped: bool,
    pub out_start_us: Us,
    /// Silence removed at this join to reach the pause target (end of A + start of B).
    pub tightened_us: Us,
    /// Last word → first word gap in the output, when both are known.
    pub speech_gap_us: Option<Us>,
    /// When the transition cannot overlap (speech on both sides, or a sped-up
    /// part), it plays in place as a quick dip through black of this total
    /// length, half at the end of A and half at the start of B. Nothing overlaps,
    /// no time is removed and the audio is untouched (0 = none).
    pub flash_us: Us,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FadeLayout {
    pub video_us: Us,
    pub audio_us: Us,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub total_us: Us,
    pub parts: Vec<PartLayout>,
    pub joins: Vec<JoinLayout>,
    pub fade_in: FadeLayout,
    pub fade_out: FadeLayout,
}

/// Keep this much un-faded audio around speech when smoothing join padding.
const AUDIO_GUARD_TAIL_US: Us = 150_000;
const AUDIO_GUARD_LEAD_US: Us = 100_000;
const MIN_AUDIO_FADE_US: Us = 50_000;
/// Every hard cut gets at least this audio ramp on both sides so it never clicks
/// (inaudible as a fade; matters for word-level cuts in the middle of a sentence).
pub const DECLICK_US: Us = 8_000;

/// A part's effective source range plus the speech bounds inside it.
#[derive(Clone, Copy)]
struct Eff {
    i: Us,
    o: Us,
    speech: Option<(Us, Us)>,
    speed: f64,
}

impl Eff {
    /// Output length.
    fn retained(&self) -> Us {
        out_len(self.o - self.i, self.speed)
    }
    fn sped(&self) -> bool {
        self.speed > 1.0
    }
    /// Non-speech kept after the last word (0 if unknown, speech reaches the end,
    /// or the part is sped up — sped parts only join by cuts).
    fn tail(&self) -> Us {
        if self.sped() {
            return 0;
        }
        match self.speech {
            Some((_, e)) if e <= self.o => (self.o - e.max(self.i)).max(0),
            _ => 0,
        }
    }
    /// Non-speech kept before the first word.
    fn lead(&self) -> Us {
        if self.sped() {
            return 0;
        }
        match self.speech {
            Some((s, _)) if s >= self.i => (s.min(self.o) - self.i).max(0),
            _ => 0,
        }
    }
}

fn requested(j: &Join) -> Us {
    if j.kind == JoinKind::Cut { 0 } else { j.duration_us }
}

/// Longest half of an in-place dip (see `JoinLayout::flash_us`).
const MAX_FLASH_HALF_US: Us = 200_000;
const MIN_FLASH_HALF_US: Us = 40_000;

/// In-place dip length for a transition that could not overlap.
fn flash_for(j: &Join, effective: Us, a: &Eff, b: &Eff) -> Us {
    if j.kind == JoinKind::Cut || effective > 0 {
        return 0;
    }
    let half = (requested(j) / 2)
        .min(MAX_FLASH_HALF_US)
        .min(a.retained() / 4)
        .min(b.retained() / 4);
    if half < MIN_FLASH_HALF_US { 0 } else { half * 2 }
}

/// Transition length that fits inside both paddings and half of each part.
fn fit_transition(j: &Join, a: &Eff, b: &Eff) -> (Us, bool) {
    let req = requested(j);
    let limit = a.tail().min(b.lead()).min(a.retained() / 2).min(b.retained() / 2);
    let mut eff = req.min(limit);
    if eff < MIN_EFFECTIVE_TRANSITION_US {
        eff = 0;
    }
    (eff, req > limit && j.kind != JoinKind::Cut)
}

/// Shrinks the silence around one join toward `pause` (speech-to-speech gap),
/// never closer to speech than the join guards and never lengthening anything.
fn tighten(a: &mut Eff, b: &mut Eff, j: &Join, pause: Us) -> Us {
    let (Some((_, a_end)), Some((b_start, _))) = (a.speech, b.speech) else {
        return 0;
    };
    if pause <= 0 || a_end > a.o || b_start < b.i {
        return 0;
    }
    let (tail, lead) = (a.tail(), b.lead());
    let (eff, _) = fit_transition(j, a, b);
    if tail + lead - eff <= pause {
        return 0;
    }
    let req = requested(j);
    // Split the pause 55/45 (a little more breath after the last word), and
    // keep room for the transition overlap inside both paddings.
    let want_tail = (pause * 55 / 100 + req / 2).max(JOIN_GUARD_TAIL_US).min(tail);
    let want_lead = (pause * 45 / 100 + req / 2).max(JOIN_GUARD_LEAD_US).min(lead);
    let new_o = (a_end.max(a.i) + want_tail).max(a.i + MIN_PART_US).min(a.o);
    let new_i = (b_start.min(b.o) - want_lead).min(b.o - MIN_PART_US).max(b.i);
    let removed = (a.o - new_o) + (new_i - b.i);
    a.o = new_o;
    b.i = new_i;
    removed
}

pub fn compute(t: &Timeline, speech: &HashMap<String, SpeechBounds>) -> Layout {
    let mut eff: Vec<Eff> = t
        .parts
        .iter()
        .map(|p| Eff {
            i: p.source_in_us,
            o: p.source_out_us,
            speech: speech.get(&p.asset_id).map(|s| (s.start_us, s.end_us)),
            speed: p.speed.max(1.0),
        })
        .collect();
    let joins_in: Vec<Join> = (1..t.parts.len())
        .map(|i| {
            t.joins.get(i - 1).cloned().unwrap_or(Join {
                kind: JoinKind::Cut,
                duration_us: 0,
            })
        })
        .collect();
    let mut tightened = vec![0; joins_in.len()];
    for (k, j) in joins_in.iter().enumerate() {
        let (left, right) = eff.split_at_mut(k + 1);
        tightened[k] = tighten(&mut left[k], &mut right[0], j, t.join_pause_us);
    }

    let n = t.parts.len();
    let smooth = t.join_pause_us > 0;
    let mut parts = Vec::with_capacity(n);
    let mut joins = Vec::with_capacity(joins_in.len());
    let mut cursor: Us = 0;
    for (i, p) in t.parts.iter().enumerate() {
        if i > 0 {
            let (a, b) = (&eff[i - 1], &eff[i]);
            let j = &joins_in[i - 1];
            let (e, clamped) = fit_transition(j, a, b);
            cursor -= e;
            let gap = (a.speech.is_some() && b.speech.is_some()).then(|| a.tail() + b.lead() - e);
            joins.push(JoinLayout {
                kind: j.kind,
                requested_us: j.duration_us,
                effective_us: e,
                clamped,
                out_start_us: cursor,
                tightened_us: tightened[i - 1],
                speech_gap_us: gap,
                flash_us: flash_for(j, e, a, b),
            });
        }
        let ef = &eff[i];
        let fade = |pad: Us, guard: Us| {
            if smooth && pad - guard >= MIN_AUDIO_FADE_US {
                pad - guard
            } else {
                0
            }
        };
        let start = cursor;
        cursor += ef.retained();
        parts.push(PartLayout {
            part_id: p.id.clone(),
            asset_id: p.asset_id.clone(),
            source_in_us: ef.i,
            source_out_us: ef.o,
            out_start_us: start,
            out_end_us: cursor,
            speed: ef.speed,
            volume: p.volume,
            audio_lead_fade_us: if i > 0 { fade(ef.lead(), AUDIO_GUARD_LEAD_US) } else { 0 },
            audio_tail_fade_us: if i + 1 < n { fade(ef.tail(), AUDIO_GUARD_TAIL_US) } else { 0 },
        });
    }
    for (k, j) in joins.iter().enumerate() {
        if j.effective_us == 0 {
            parts[k].audio_tail_fade_us = parts[k].audio_tail_fade_us.max(DECLICK_US);
            parts[k + 1].audio_lead_fade_us = parts[k + 1].audio_lead_fade_us.max(DECLICK_US);
        }
    }
    let total = cursor.max(0);
    let (fade_in, fade_out) = match (eff.first(), eff.last()) {
        (Some(first), Some(last)) => {
            let vin = t.fade_in_us.min(first.retained() / 2).max(0);
            let vout = t.fade_out_us.min(last.retained() / 2).max(0);
            (
                FadeLayout {
                    video_us: vin,
                    audio_us: vin.min(first.lead()),
                },
                FadeLayout {
                    video_us: vout,
                    audio_us: vout.min(last.tail()),
                },
            )
        }
        _ => (FadeLayout { video_us: 0, audio_us: 0 }, FadeLayout { video_us: 0, audio_us: 0 }),
    };
    Layout {
        total_us: total,
        parts,
        joins,
        fade_in,
        fade_out,
    }
}

pub fn output_to_source(l: &Layout, out_us: Us) -> Option<(usize, Us)> {
    let idx = l.parts.iter().rposition(|p| out_us >= p.out_start_us && out_us < p.out_end_us)?;
    let p = &l.parts[idx];
    Some((idx, p.source_in_us + ((out_us - p.out_start_us) as f64 * p.speed).round() as Us))
}

/// Output time of a source instant, or None if that instant was cut out (or
/// the asset is not on the timeline). The first occurrence wins when an asset
/// is used more than once. Inverse of `output_to_source` for kept content.
pub fn source_to_output(l: &Layout, asset_id: &str, src_us: Us) -> Option<Us> {
    l.parts
        .iter()
        .find(|p| p.asset_id == asset_id && src_us >= p.source_in_us && src_us < p.source_out_us)
        .map(|p| p.out_start_us + ((src_us - p.source_in_us) as f64 / p.speed.max(1.0)).round() as Us)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn tl(parts: Vec<Part>, kind: JoinKind, dur: Us) -> Timeline {
        let n = parts.len();
        Timeline {
            parts,
            joins: vec![Join { kind, duration_us: dur }; n.saturating_sub(1)],
            fade_in_us: 1_000_000,
            fade_out_us: 1_000_000,
            overlays: vec![],
            join_pause_us: 0,
            ..Default::default()
        }
    }

    #[test]
    fn cut_join_sums_durations() {
        let t = tl(
            vec![part("p1", "a", 0, 10_000_000, 10_000_000), part("p2", "b", 0, 5_000_000, 5_000_000)],
            JoinKind::Cut,
            0,
        );
        let l = compute(&t, &HashMap::new());
        assert_eq!(l.total_us, 15_000_000);
        assert_eq!(l.parts[1].out_start_us, 10_000_000);
        assert_eq!(l.joins[0].effective_us, 0);
    }

    #[test]
    fn crossfade_without_speech_evidence_becomes_cut() {
        let t = tl(
            vec![part("p1", "a", 0, 10_000_000, 10_000_000), part("p2", "b", 0, 5_000_000, 5_000_000)],
            JoinKind::Crossfade,
            400_000,
        );
        let l = compute(&t, &HashMap::new());
        assert_eq!(l.joins[0].effective_us, 0);
        assert!(l.joins[0].clamped);
    }

    #[test]
    fn transition_without_room_plays_as_in_place_dip_without_changing_time() {
        let t = tl(
            vec![
                part("p1", "a", 0, 10_000_000, 10_000_000),
                part("p2", "a", 10_000_000, 20_000_000, 20_000_000),
            ],
            JoinKind::Zoom,
            600_000,
        );
        let l = compute(&t, &HashMap::new());
        assert_eq!(l.joins[0].effective_us, 0);
        assert_eq!(l.joins[0].flash_us, 400_000); // capped at 0.2 s per side
        assert_eq!(l.total_us, 20_000_000); // nothing overlaps or is removed
        // Hard cuts and fitted transitions never get a dip.
        let cut = compute(&tl(t.parts.clone(), JoinKind::Cut, 0), &HashMap::new());
        assert_eq!(cut.joins[0].flash_us, 0);
        // Very short parts get no dip rather than a dip that covers them.
        let tiny = tl(
            vec![part("p1", "a", 0, 100_000, 1_000_000), part("p2", "a", 100_000, 200_000, 1_000_000)],
            JoinKind::Dip,
            600_000,
        );
        assert_eq!(compute(&tiny, &HashMap::new()).joins[0].flash_us, 0);
    }

    #[test]
    fn crossfade_fits_inside_padding_and_never_overlaps_speech() {
        // Mirrors parts 12.1 -> 12.2: A tail padding 0.8 s after trim, B lead-in 0.4 s.
        let t = tl(
            vec![
                part("p1", "a", 1_350_000, 515_900_000, 516_433_333),
                part("p2", "b", 600_000, 444_000_000, 444_066_667),
            ],
            JoinKind::Crossfade,
            400_000,
        );
        let mut sp = HashMap::new();
        sp.insert(
            "a".to_string(),
            SpeechBounds {
                start_us: 1_750_000,
                end_us: 515_100_000,
            },
        );
        sp.insert(
            "b".to_string(),
            SpeechBounds {
                start_us: 1_000_000,
                end_us: 442_100_000,
            },
        );
        let l = compute(&t, &sp);
        assert_eq!(l.joins[0].effective_us, 400_000);
        // Overlap region in A's source must be after A's last speech.
        let overlap_src_a = l.parts[0].source_out_us - l.joins[0].effective_us;
        assert!(overlap_src_a >= 515_100_000);
        // Overlap region in B's source must end before B's first speech.
        assert!(l.parts[1].source_in_us + l.joins[0].effective_us <= 1_000_000);
        // Audio fade-in clamped to the 0.4 s lead-in so the first word is at full volume.
        assert_eq!(l.fade_in.video_us, 1_000_000);
        assert_eq!(l.fade_in.audio_us, 400_000);
    }

    #[test]
    fn crossfade_clamped_to_short_padding() {
        let t = tl(
            vec![
                part("p1", "a", 0, 10_000_000, 10_000_000),
                part("p2", "b", 0, 10_000_000, 10_000_000),
            ],
            JoinKind::Crossfade,
            400_000,
        );
        let mut sp = HashMap::new();
        sp.insert(
            "a".to_string(),
            SpeechBounds {
                start_us: 0,
                end_us: 9_850_000,
            },
        );
        sp.insert(
            "b".to_string(),
            SpeechBounds {
                start_us: 300_000,
                end_us: 10_000_000,
            },
        );
        let l = compute(&t, &sp);
        assert_eq!(l.joins[0].effective_us, 150_000);
        assert!(l.joins[0].clamped);
        assert_eq!(l.total_us, 20_000_000 - 150_000);
    }

    #[test]
    fn maps_output_to_source() {
        let t = tl(
            vec![
                part("p1", "a", 2_000_000, 12_000_000, 20_000_000),
                part("p2", "b", 0, 5_000_000, 5_000_000),
            ],
            JoinKind::Cut,
            0,
        );
        let l = compute(&t, &HashMap::new());
        assert_eq!(output_to_source(&l, 0), Some((0, 2_000_000)));
        assert_eq!(output_to_source(&l, 10_500_000), Some((1, 500_000)));
        assert_eq!(output_to_source(&l, 15_000_000), None);
    }

    #[test]
    fn source_to_output_round_trips_and_reports_cuts() {
        // Asset a: kept [1 s, 4 s) at 1×, then [6 s, 10 s) at 2×; asset b whole.
        let mut fast = part("p2", "a", 6_000_000, 10_000_000, 10_000_000);
        fast.speed = 2.0;
        let t = Timeline {
            parts: vec![
                part("p1", "a", 1_000_000, 4_000_000, 10_000_000),
                fast,
                part("p3", "b", 0, 5_000_000, 5_000_000),
            ],
            joins: vec![
                Join {
                    kind: JoinKind::Cut,
                    duration_us: 0,
                },
                Join {
                    kind: JoinKind::Cut,
                    duration_us: 0,
                },
            ],
            join_pause_us: 0,
            ..Default::default()
        };
        let l = compute(&t, &HashMap::new());
        assert_eq!(source_to_output(&l, "a", 1_000_000), Some(0));
        assert_eq!(source_to_output(&l, "a", 2_500_000), Some(1_500_000));
        assert_eq!(source_to_output(&l, "a", 5_000_000), None, "cut range has no output time");
        assert_eq!(
            source_to_output(&l, "a", 8_000_000),
            Some(3_000_000 + 1_000_000),
            "2× part halves offsets"
        );
        assert_eq!(source_to_output(&l, "b", 0), Some(5_000_000));
        assert_eq!(source_to_output(&l, "zzz", 0), None);
        for out in [0, 1_234_567, 3_500_000, 5_000_000, 9_999_999] {
            let (i, src) = output_to_source(&l, out).unwrap();
            let back = source_to_output(&l, &l.parts[i].asset_id, src).unwrap();
            assert!((back - out).abs() <= 1, "{out} -> {src} -> {back}");
        }
    }

    fn sp(pairs: &[(&str, Us, Us)]) -> HashMap<String, SpeechBounds> {
        pairs
            .iter()
            .map(|(a, s, e)| (a.to_string(), SpeechBounds { start_us: *s, end_us: *e }))
            .collect()
    }

    /// Lecture-12-like join: 1.3 s of silence kept between the last and next word.
    fn long_gap() -> (Timeline, HashMap<String, SpeechBounds>) {
        let mut t = tl(
            vec![
                part("p1", "a", 0, 20_000_000, 20_000_000),
                part("p2", "b", 0, 20_000_000, 20_000_000),
            ],
            JoinKind::Crossfade,
            400_000,
        );
        t.parts[0].source_out_us = 19_800_000; // speech ends 19.0 → 0.8 s tail
        t.parts[1].source_in_us = 500_000; // speech starts 1.4 → 0.9 s lead
        (t, sp(&[("a", 1_000_000, 19_000_000), ("b", 1_400_000, 18_000_000)]))
    }

    #[test]
    fn pause_off_keeps_trims_and_gap() {
        let (t, s) = long_gap();
        let l = compute(&t, &s);
        assert_eq!(l.joins[0].tightened_us, 0);
        assert_eq!(l.joins[0].speech_gap_us, Some(800_000 + 900_000 - 400_000));
        assert_eq!((l.parts[0].audio_tail_fade_us, l.parts[1].audio_lead_fade_us), (0, 0));
    }

    #[test]
    fn hard_cuts_get_declick_ramps_only_inside_the_lecture() {
        let t = tl(
            vec![
                part("p1", "a", 0, 5_000_000, 5_000_000),
                part("p2", "a", 6_000_000, 9_000_000, 9_000_000),
            ],
            JoinKind::Cut,
            0,
        );
        let l = compute(&t, &HashMap::new());
        assert_eq!(
            (l.parts[0].audio_tail_fade_us, l.parts[1].audio_lead_fade_us),
            (DECLICK_US, DECLICK_US)
        );
        assert_eq!((l.parts[0].audio_lead_fade_us, l.parts[1].audio_tail_fade_us), (0, 0));
    }

    #[test]
    fn join_pause_tightens_silence_to_target() {
        let (mut t, s) = long_gap();
        t.join_pause_us = 700_000;
        let l = compute(&t, &s);
        let j = &l.joins[0];
        assert_eq!(j.speech_gap_us, Some(700_000), "{j:?}");
        assert_eq!(j.effective_us, 400_000);
        assert!(j.tightened_us > 0);
        // Speech itself is untouched and still guarded.
        assert!(l.parts[0].source_out_us - 19_000_000 >= JOIN_GUARD_TAIL_US);
        assert!(1_400_000 - l.parts[1].source_in_us >= JOIN_GUARD_LEAD_US);
        assert_eq!(
            l.total_us,
            l.parts[0].source_out_us + (20_000_000 - l.parts[1].source_in_us) - 400_000
        );
        // Padding gets soft audio envelopes that stop short of speech.
        let (pa, pb) = (&l.parts[0], &l.parts[1]);
        assert_eq!(pa.audio_tail_fade_us, pa.source_out_us - 19_000_000 - AUDIO_GUARD_TAIL_US);
        assert_eq!(pb.audio_lead_fade_us, 1_400_000 - pb.source_in_us - AUDIO_GUARD_LEAD_US);
        // No envelope at the lecture start / end (lecture fades handle those).
        assert_eq!((pa.audio_lead_fade_us, pb.audio_tail_fade_us), (0, 0));
    }

    #[test]
    fn join_pause_never_lengthens_or_cuts_into_guards() {
        // Already-tight join: nothing to remove.
        let mut t = tl(
            vec![
                part("p1", "a", 0, 10_000_000, 10_000_000),
                part("p2", "b", 0, 10_000_000, 10_000_000),
            ],
            JoinKind::Cut,
            0,
        );
        t.join_pause_us = 700_000;
        let s = sp(&[("a", 0, 9_800_000), ("b", 100_000, 10_000_000)]);
        let l = compute(&t, &s);
        assert_eq!(l.joins[0].tightened_us, 0);
        assert_eq!(l.parts[0].source_out_us, 10_000_000);
        assert_eq!(l.parts[1].source_in_us, 0);
        // Very short pause target is still bounded by the guards.
        t.join_pause_us = 300_000;
        let s = sp(&[("a", 0, 5_000_000), ("b", 5_000_000, 10_000_000)]);
        let l = compute(&t, &s);
        assert_eq!(l.parts[0].source_out_us, 5_000_000 + JOIN_GUARD_TAIL_US);
        assert_eq!(l.parts[1].source_in_us, 5_000_000 - JOIN_GUARD_LEAD_US);
    }

    #[test]
    fn join_pause_needs_speech_evidence() {
        let (mut t, _) = long_gap();
        t.join_pause_us = 700_000;
        let l = compute(&t, &sp(&[("a", 1_000_000, 19_000_000)]));
        assert_eq!(l.joins[0].tightened_us, 0);
        assert_eq!(l.parts[1].source_in_us, 500_000);
    }
}
