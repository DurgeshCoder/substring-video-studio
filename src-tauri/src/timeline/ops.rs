//! Validated edit operations. Every operation produces a new immutable
//! timeline; invalid operations are rejected without side effects.

use super::model::*;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Op {
    AddParts {
        parts: Vec<Part>,
        join: Join,
    },
    SetTrim {
        part_id: String,
        source_in_us: Us,
        source_out_us: Us,
    },
    SetJoin {
        index: usize,
        kind: JoinKind,
        duration_us: Us,
    },
    SetAllJoins {
        kind: JoinKind,
        duration_us: Us,
    },
    SetFades {
        fade_in_us: Us,
        fade_out_us: Us,
    },
    SetJoinPause {
        pause_us: Us,
    },
    SplitPart {
        part_id: String,
        at_source_us: Us,
        new_part_id: String,
    },
    DeletePart {
        part_id: String,
    },
    ReorderParts {
        part_ids: Vec<String>,
    },
    AddOverlay {
        overlay: Overlay,
    },
    UpdateOverlay {
        overlay: Overlay,
    },
    RemoveOverlay {
        id: String,
    },
    Batch {
        ops: Vec<Op>,
        label: String,
    },
}

impl Op {
    pub fn label(&self) -> String {
        match self {
            Op::AddParts { parts, .. } => format!("Import {} part(s)", parts.len()),
            Op::SetTrim { .. } => "Trim part".into(),
            Op::SetJoin { .. } => "Change transition".into(),
            Op::SetAllJoins { .. } => "Change all transitions".into(),
            Op::SetFades { .. } => "Change lecture fades".into(),
            Op::SetJoinPause { .. } => "Change pause between parts".into(),
            Op::SplitPart { .. } => "Split part".into(),
            Op::DeletePart { .. } => "Delete part".into(),
            Op::ReorderParts { .. } => "Reorder parts".into(),
            Op::AddOverlay { overlay } => format!("Add {}", overlay.name),
            Op::UpdateOverlay { overlay } => format!("Edit {}", overlay.name),
            Op::RemoveOverlay { .. } => "Remove overlay".into(),
            Op::Batch { label, .. } => label.clone(),
        }
    }
}

fn part_index(t: &Timeline, id: &str) -> AppResult<usize> {
    t.parts
        .iter()
        .position(|p| p.id == id)
        .ok_or_else(|| AppError::NotFound(format!("Part {id} not found")))
}

fn validate_part(p: &Part) -> AppResult<()> {
    if p.source_in_us < 0 || p.source_out_us > p.asset_duration_us || p.source_out_us - p.source_in_us < MIN_PART_US {
        return Err(AppError::InvalidRange(format!(
            "Part range must stay inside the source and be at least {} ms long",
            MIN_PART_US / 1000
        )));
    }
    Ok(())
}

fn validate_join(kind: JoinKind, d: Us) -> AppResult<Join> {
    if !(0..=MAX_TRANSITION_US).contains(&d) {
        return Err(AppError::InvalidRange("Transition duration must be 0–2 s".into()));
    }
    Ok(Join {
        kind,
        duration_us: if kind == JoinKind::Cut { 0 } else { d },
    })
}

fn validate_overlay(o: &Overlay) -> AppResult<()> {
    let finite = [o.x, o.y, o.w, o.h, o.opacity].iter().all(|v| v.is_finite());
    if !finite || o.start_us < 0 || o.end_us <= o.start_us {
        return Err(AppError::InvalidRange("Overlay needs a positive time range".into()));
    }
    if o.w <= 0.0 || o.h <= 0.0 || o.w > 4.0 || o.h > 4.0 || !(-2.0..=2.0).contains(&o.x) || !(-2.0..=2.0).contains(&o.y) {
        return Err(AppError::InvalidRange("Overlay position/size out of bounds".into()));
    }
    if !(0.0..=1.0).contains(&o.opacity) {
        return Err(AppError::InvalidRange("Opacity must be 0–1".into()));
    }
    let span = o.end_us - o.start_us;
    if o.anim_in.duration_us < 0 || o.anim_out.duration_us < 0 || o.anim_in.duration_us + o.anim_out.duration_us > span {
        return Err(AppError::InvalidRange(
            "Animation durations must fit inside the overlay duration".into(),
        ));
    }
    match o.kind {
        OverlayKind::Image if o.image_path.as_deref().unwrap_or("").is_empty() => {
            Err(AppError::Invalid("Image overlay needs an image file".into()))
        }
        _ => Ok(()),
    }
}

pub fn apply(t: &Timeline, op: &Op) -> AppResult<Timeline> {
    let mut n = t.clone();
    match op {
        Op::AddParts { parts, join } => {
            let join = validate_join(join.kind, join.duration_us)?;
            for p in parts {
                validate_part(p)?;
                if n.parts.iter().any(|q| q.id == p.id) {
                    return Err(AppError::Invalid("Duplicate part id".into()));
                }
                if !n.parts.is_empty() {
                    n.joins.push(join.clone());
                }
                n.parts.push(p.clone());
            }
        }
        Op::SetTrim {
            part_id,
            source_in_us,
            source_out_us,
        } => {
            let i = part_index(&n, part_id)?;
            let p = &mut n.parts[i];
            p.source_in_us = *source_in_us;
            p.source_out_us = *source_out_us;
            validate_part(p)?;
        }
        Op::SetJoin { index, kind, duration_us } => {
            let j = validate_join(*kind, *duration_us)?;
            *n.joins.get_mut(*index).ok_or_else(|| AppError::NotFound("Join not found".into()))? = j;
        }
        Op::SetAllJoins { kind, duration_us } => {
            let j = validate_join(*kind, *duration_us)?;
            n.joins.iter_mut().for_each(|x| *x = j.clone());
        }
        Op::SetFades { fade_in_us, fade_out_us } => {
            if !(0..=MAX_FADE_US).contains(fade_in_us) || !(0..=MAX_FADE_US).contains(fade_out_us) {
                return Err(AppError::InvalidRange("Fades must be 0–5 s".into()));
            }
            n.fade_in_us = *fade_in_us;
            n.fade_out_us = *fade_out_us;
        }
        Op::SetJoinPause { pause_us } => {
            if *pause_us != 0 && !(MIN_JOIN_PAUSE_US..=MAX_JOIN_PAUSE_US).contains(pause_us) {
                return Err(AppError::InvalidRange("Pause between parts must be off or 0.3–2 s".into()));
            }
            n.join_pause_us = *pause_us;
        }
        Op::SplitPart {
            part_id,
            at_source_us,
            new_part_id,
        } => {
            let i = part_index(&n, part_id)?;
            let p = n.parts[i].clone();
            if *at_source_us - p.source_in_us < MIN_PART_US || p.source_out_us - *at_source_us < MIN_PART_US {
                return Err(AppError::InvalidRange("Split point too close to the part edge".into()));
            }
            if n.parts.iter().any(|q| &q.id == new_part_id) || new_part_id.is_empty() {
                return Err(AppError::Invalid("Invalid new part id".into()));
            }
            let right = Part {
                id: new_part_id.clone(),
                source_in_us: *at_source_us,
                ..p.clone()
            };
            n.parts[i].source_out_us = *at_source_us;
            n.parts.insert(i + 1, right);
            n.joins.insert(
                i,
                Join {
                    kind: JoinKind::Cut,
                    duration_us: 0,
                },
            );
        }
        Op::DeletePart { part_id } => {
            let i = part_index(&n, part_id)?;
            if n.parts.len() == 1 {
                return Err(AppError::Invalid("A lecture needs at least one part".into()));
            }
            n.parts.remove(i);
            let ji = if i == 0 { 0 } else { i - 1 };
            if ji < n.joins.len() {
                n.joins.remove(ji);
            }
        }
        Op::ReorderParts { part_ids } => {
            if part_ids.len() != n.parts.len() {
                return Err(AppError::Invalid("Reorder must list every part exactly once".into()));
            }
            let mut out = Vec::with_capacity(part_ids.len());
            for id in part_ids {
                let p = n
                    .parts
                    .iter()
                    .find(|p| &p.id == id)
                    .ok_or_else(|| AppError::NotFound(format!("Part {id} not found")))?;
                if out.iter().any(|q: &Part| &q.id == id) {
                    return Err(AppError::Invalid("Duplicate part in reorder".into()));
                }
                out.push(p.clone());
            }
            n.parts = out;
        }
        Op::AddOverlay { overlay } => {
            validate_overlay(overlay)?;
            if n.overlays.iter().any(|o| o.id == overlay.id) {
                return Err(AppError::Invalid("Duplicate overlay id".into()));
            }
            n.overlays.push(overlay.clone());
        }
        Op::UpdateOverlay { overlay } => {
            validate_overlay(overlay)?;
            let slot = n
                .overlays
                .iter_mut()
                .find(|o| o.id == overlay.id)
                .ok_or_else(|| AppError::NotFound("Overlay not found".into()))?;
            *slot = overlay.clone();
        }
        Op::RemoveOverlay { id } => {
            let before = n.overlays.len();
            n.overlays.retain(|o| &o.id != id);
            if n.overlays.len() == before {
                return Err(AppError::NotFound("Overlay not found".into()));
            }
        }
        Op::Batch { ops, .. } => {
            for o in ops {
                if matches!(o, Op::Batch { .. }) {
                    return Err(AppError::Invalid("Nested batches are not allowed".into()));
                }
                n = apply(&n, o)?;
            }
        }
    }
    debug_assert_eq!(n.joins.len(), n.parts.len().saturating_sub(1));
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn base() -> Timeline {
        let parts = vec![
            Part {
                id: "p1".into(),
                asset_id: "a".into(),
                source_in_us: 0,
                source_out_us: 10_000_000,
                asset_duration_us: 10_000_000,
            },
            Part {
                id: "p2".into(),
                asset_id: "b".into(),
                source_in_us: 0,
                source_out_us: 8_000_000,
                asset_duration_us: 8_000_000,
            },
        ];
        apply(
            &Timeline::default(),
            &Op::AddParts {
                parts,
                join: Join {
                    kind: JoinKind::Crossfade,
                    duration_us: 400_000,
                },
            },
        )
        .unwrap()
    }

    #[test]
    fn add_parts_creates_joins() {
        let t = base();
        assert_eq!(t.parts.len(), 2);
        assert_eq!(t.joins.len(), 1);
    }

    #[test]
    fn trim_validates_bounds() {
        let t = base();
        assert!(
            apply(
                &t,
                &Op::SetTrim {
                    part_id: "p1".into(),
                    source_in_us: 1_000_000,
                    source_out_us: 9_000_000
                }
            )
            .is_ok()
        );
        assert!(
            apply(
                &t,
                &Op::SetTrim {
                    part_id: "p1".into(),
                    source_in_us: -1,
                    source_out_us: 9_000_000
                }
            )
            .is_err()
        );
        assert!(
            apply(
                &t,
                &Op::SetTrim {
                    part_id: "p1".into(),
                    source_in_us: 0,
                    source_out_us: 11_000_000
                }
            )
            .is_err()
        );
        assert!(
            apply(
                &t,
                &Op::SetTrim {
                    part_id: "p1".into(),
                    source_in_us: 5_000_000,
                    source_out_us: 5_100_000
                }
            )
            .is_err()
        );
    }

    #[test]
    fn split_then_delete_keeps_invariants() {
        let t = base();
        let s = apply(
            &t,
            &Op::SplitPart {
                part_id: "p1".into(),
                at_source_us: 4_000_000,
                new_part_id: "p1b".into(),
            },
        )
        .unwrap();
        assert_eq!(s.parts.len(), 3);
        assert_eq!(s.joins[0].kind, JoinKind::Cut);
        assert_eq!(s.parts[0].source_out_us, 4_000_000);
        assert_eq!(s.parts[1].source_in_us, 4_000_000);
        let d = apply(&s, &Op::DeletePart { part_id: "p1b".into() }).unwrap();
        assert_eq!(d.parts.len(), 2);
        assert_eq!(d.joins.len(), 1);
    }

    #[test]
    fn batch_is_atomic() {
        let t = base();
        let bad = Op::Batch {
            ops: vec![
                Op::SetFades {
                    fade_in_us: 500_000,
                    fade_out_us: 500_000,
                },
                Op::SetTrim {
                    part_id: "missing".into(),
                    source_in_us: 0,
                    source_out_us: 1_000_000,
                },
            ],
            label: "x".into(),
        };
        assert!(apply(&t, &bad).is_err());
        assert_eq!(t.fade_in_us, base().fade_in_us);
    }

    #[test]
    fn source_ranges_are_never_widened_beyond_asset() {
        let t = base();
        let r = apply(
            &t,
            &Op::SplitPart {
                part_id: "p2".into(),
                at_source_us: 100_000,
                new_part_id: "x".into(),
            },
        );
        assert!(r.is_err());
    }

    proptest! {
        #[test]
        fn random_edits_preserve_invariants(ops in prop::collection::vec((0u8..5, 0i64..10_000_000, 0i64..10_000_000), 1..40)) {
            let mut t = base();
            let mut counter = 0;
            for (kind, a, b) in ops {
                let ids: Vec<String> = t.parts.iter().map(|p| p.id.clone()).collect();
                let id = ids[(a as usize) % ids.len()].clone();
                let op = match kind {
                    0 => Op::SetTrim { part_id: id, source_in_us: a.min(b), source_out_us: a.max(b) },
                    1 => { counter += 1; Op::SplitPart { part_id: id, at_source_us: b, new_part_id: format!("s{counter}") } }
                    2 => Op::DeletePart { part_id: id },
                    3 => Op::SetJoin { index: (b as usize) % t.joins.len().max(1), kind: JoinKind::Crossfade, duration_us: a % 2_000_000 },
                    _ => Op::SetFades { fade_in_us: a % 5_000_000, fade_out_us: b % 5_000_000 },
                };
                if let Ok(n) = apply(&t, &op) { t = n; }
                prop_assert_eq!(t.joins.len(), t.parts.len().saturating_sub(1));
                prop_assert!(!t.parts.is_empty());
                for p in &t.parts {
                    prop_assert!(p.source_in_us >= 0 && p.source_out_us <= p.asset_duration_us);
                    prop_assert!(p.retained_us() >= MIN_PART_US);
                }
                let l = super::super::layout::compute(&t, &Default::default());
                let sum: i64 = t.parts.iter().map(|p| p.retained_us()).sum();
                prop_assert_eq!(l.total_us, sum); // no speech evidence -> all cuts
            }
        }
    }
}
