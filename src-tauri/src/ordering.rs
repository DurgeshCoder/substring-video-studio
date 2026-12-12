//! Numeric file-name ordering of lecture parts (PRD FR-21).
//! "12.2" sorts before "12.10"; ambiguity (missing numbers, duplicates, gaps)
//! is reported so the UI asks the creator to confirm.

use serde::Serialize;

/// Leading numeric key of a file stem: "12.1 BeansScope Masterclass" -> [12, 1].
pub fn numeric_key(stem: &str) -> Option<Vec<u64>> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    for ch in stem.trim().chars() {
        if ch.is_ascii_digit() {
            cur.push(ch);
        } else if (ch == '.' || ch == '_' || ch == '-') && !cur.is_empty() {
            parts.push(cur.parse().ok()?);
            cur.clear();
        } else {
            break;
        }
    }
    if !cur.is_empty() {
        parts.push(cur.parse().ok()?);
    }
    (!parts.is_empty()).then_some(parts)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OrderingResult {
    /// Indices into the input, in proposed order.
    pub order: Vec<usize>,
    pub ambiguous: bool,
    pub reasons: Vec<String>,
}

/// Proposes an order for file stems. Stems without a number keep their relative
/// input order and are placed after numbered ones.
pub fn propose(stems: &[String]) -> OrderingResult {
    let keys: Vec<Option<Vec<u64>>> = stems.iter().map(|s| numeric_key(s)).collect();
    let mut idx: Vec<usize> = (0..stems.len()).collect();
    idx.sort_by(|&a, &b| match (&keys[a], &keys[b]) {
        (Some(x), Some(y)) => x.cmp(y).then(a.cmp(&b)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.cmp(&b),
    });
    let mut reasons = Vec::new();
    let missing: Vec<&String> = stems.iter().zip(&keys).filter(|(_, k)| k.is_none()).map(|(s, _)| s).collect();
    if !missing.is_empty() && stems.len() > 1 {
        reasons.push(format!(
            "No part number in: {}",
            missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
        ));
    }
    let numbered: Vec<&Vec<u64>> = idx.iter().filter_map(|&i| keys[i].as_ref()).collect();
    for w in numbered.windows(2) {
        if w[0] == w[1] {
            reasons.push(format!("Duplicate part number {}", fmt_key(w[0])));
        } else if w[0].len() == w[1].len()
            && w[0].len() >= 2
            && w[0][..w[0].len() - 1] == w[1][..w[1].len() - 1]
            && w[1][w[1].len() - 1] > w[0][w[0].len() - 1] + 1
        {
            reasons.push(format!("Gap between part {} and {}", fmt_key(w[0]), fmt_key(w[1])));
        }
    }
    if numbered
        .windows(2)
        .any(|w| w[0].len() >= 2 && w[1].len() >= 2 && w[0][0] != w[1][0])
    {
        reasons.push("Parts come from different lecture numbers".into());
    }
    OrderingResult {
        order: idx,
        ambiguous: !reasons.is_empty(),
        reasons,
    }
}

fn fmt_key(k: &[u64]) -> String {
    k.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(".")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn numeric_keys() {
        assert_eq!(numeric_key("12.1 BeansScope Masterclass"), Some(vec![12, 1]));
        assert_eq!(numeric_key("12.10"), Some(vec![12, 10]));
        assert_eq!(numeric_key("Intro"), None);
    }

    #[test]
    fn orders_numerically_not_lexically() {
        let r = propose(&s(&[
            "12.10",
            "12.2",
            "12.1 BeansScope Masterclass",
            "12.3",
            "12.4",
            "12.5",
            "12.6",
            "12.7",
            "12.8",
            "12.9",
        ]));
        assert_eq!(r.order[0], 2);
        assert_eq!(r.order[1], 1);
        assert_eq!(*r.order.last().unwrap(), 0);
        assert!(!r.ambiguous, "{:?}", r.reasons);
    }

    #[test]
    fn real_lecture_names_are_unambiguous() {
        let r = propose(&s(&["12.3", "12.1 BeansScope Masterclass", "12.2"]));
        assert_eq!(r.order, vec![1, 2, 0]);
        assert!(!r.ambiguous);
    }

    #[test]
    fn flags_gaps_duplicates_and_missing() {
        assert!(propose(&s(&["12.1", "12.3"])).ambiguous);
        assert!(propose(&s(&["12.1", "12.1 copy"])).ambiguous);
        assert!(propose(&s(&["12.1", "intro"])).ambiguous);
        assert!(!propose(&s(&["intro"])).ambiguous);
    }
}
