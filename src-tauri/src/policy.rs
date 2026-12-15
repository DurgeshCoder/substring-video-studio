//! Safety policy shared by every path that applies a suggestion (AGENTS rule 4,
//! master prompt §18/§26): active protected ranges always win over automatic
//! cut/trim suggestions. Manual edits by the creator are not blocked here.

use crate::timeline::{Layout, Us};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Protection {
    pub id: String,
    pub asset_id: String,
    /// Source-time half-open range [start, end).
    pub start_us: Us,
    pub end_us: Us,
    pub reason: String,
    /// user | analysis
    pub origin: String,
    pub created_at: String,
}

/// The first active protection that intersects source range [start, end) of `asset_id`.
pub fn overlapping<'a>(prots: &'a [Protection], asset_id: &str, start: Us, end: Us) -> Option<&'a Protection> {
    prots
        .iter()
        .find(|p| p.asset_id == asset_id && p.start_us < end && start < p.end_us)
}

/// Maps an output-time range to the source ranges it shows, per asset, merged.
/// Crossfades show two sources at once; both are included.
pub fn output_range_to_source(l: &Layout, start: Us, end: Us) -> Vec<(String, Us, Us)> {
    let mut out: Vec<(String, Us, Us)> = Vec::new();
    for p in &l.parts {
        let a = start.max(p.out_start_us);
        let b = end.min(p.out_end_us);
        if b <= a {
            continue;
        }
        let map = |t: Us| p.source_in_us + ((t - p.out_start_us) as f64 * p.speed.max(1.0)).round() as Us;
        let (s, e) = (map(a), map(b).min(p.source_out_us));
        if e > s {
            out.push((p.asset_id.clone(), s, e));
        }
    }
    out.sort_by(|x, y| (&x.0, x.1).cmp(&(&y.0, y.1)));
    let mut merged: Vec<(String, Us, Us)> = Vec::new();
    for r in out {
        match merged.last_mut() {
            Some(m) if m.0 == r.0 && r.1 <= m.2 => m.2 = m.2.max(r.2),
            _ => merged.push(r),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::*;
    use std::collections::HashMap;

    fn prot(asset: &str, s: Us, e: Us) -> Protection {
        Protection {
            id: format!("{asset}{s}"),
            asset_id: asset.into(),
            start_us: s,
            end_us: e,
            reason: "coding".into(),
            origin: "user".into(),
            created_at: String::new(),
        }
    }

    #[test]
    fn half_open_overlap() {
        let ps = [prot("a", 10, 20)];
        assert!(overlapping(&ps, "a", 0, 10).is_none(), "touching end is not overlap");
        assert!(overlapping(&ps, "a", 20, 30).is_none());
        assert!(overlapping(&ps, "a", 19, 30).is_some());
        assert!(overlapping(&ps, "a", 0, 100).is_some(), "containing");
        assert!(overlapping(&ps, "b", 0, 100).is_none(), "other asset");
    }

    #[test]
    fn output_range_maps_across_parts_speed_and_crossfade() {
        let p2 = Part {
            id: "p2".into(),
            asset_id: "a".into(),
            source_in_us: 10_000_000,
            source_out_us: 20_000_000,
            asset_duration_us: 20_000_000,
            speed: 2.0,
            volume: 1.0,
        };
        let p1 = Part {
            id: "p1".into(),
            speed: 1.0,
            volume: 1.0,
            source_in_us: 0,
            source_out_us: 5_000_000,
            ..p2.clone()
        };
        let p3 = Part {
            id: "p3".into(),
            asset_id: "b".into(),
            speed: 1.0,
            volume: 1.0,
            source_in_us: 0,
            source_out_us: 8_000_000,
            asset_duration_us: 8_000_000,
        };
        let t = Timeline {
            parts: vec![p1, p2, p3],
            joins: vec![
                Join {
                    kind: JoinKind::Cut,
                    duration_us: 0
                };
                2
            ],
            join_pause_us: 0,
            ..Default::default()
        };
        let l = compute_layout(&t, &HashMap::new());
        // Output: a[0,5) | a[10,20)@2× → 5 s | b[0,8)
        let r = output_range_to_source(&l, 4_000_000, 11_000_000);
        assert_eq!(
            r,
            vec![
                ("a".into(), 4_000_000, 5_000_000),
                ("a".into(), 10_000_000, 20_000_000),
                ("b".into(), 0, 1_000_000)
            ]
        );
        assert!(output_range_to_source(&l, 30_000_000, 40_000_000).is_empty());
    }
}
