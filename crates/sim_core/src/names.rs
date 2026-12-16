//! Name generation from `[[name_pool]]` patterns.

use crate::content::{NamePoolDef, pattern_placeholders};
use crate::rng::SimRng;
use bevy_ecs::prelude::*;

/// Dedicated RNG stream for names, so naming never perturbs combat or spawning.
#[derive(Resource, Debug, Clone)]
pub struct NameRng(pub SimRng);

/// Generate one name. Content validation guarantees every placeholder resolves.
pub fn generate(pool: &NamePoolDef, rng: &mut SimRng) -> String {
    let Some(pattern) = rng.pick_weighted(&pool.patterns, |_| 1) else { return String::new() };
    let mut out = String::new();
    let mut rest = pattern.as_str();
    let placeholders = pattern_placeholders(pattern).unwrap_or_default();
    for (key, cap) in placeholders {
        let open = rest.find('{').expect("validated pattern");
        out.push_str(&rest[..open]);
        let close = rest[open..].find('}').expect("validated pattern") + open;
        rest = &rest[close + 1..];
        let part = pool.parts.get(&key).and_then(|list| rng.pick_weighted(list, |_| 1)).cloned().unwrap_or_default();
        if cap {
            let mut chars = part.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
        } else {
            out.push_str(&part);
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::streams;
    use std::collections::{BTreeMap, BTreeSet};

    fn pool() -> NamePoolDef {
        let mut parts = BTreeMap::new();
        parts.insert("family".to_string(), vec!["lin".to_string(), "bai".to_string()]);
        parts.insert("given".to_string(), vec!["yun".to_string(), "feng".to_string(), "xue".to_string()]);
        NamePoolDef {
            id: "test".into(),
            patterns: vec!["{family^} {given^}{given}".into(), "Elder {family^}".into()],
            parts,
            source: String::new(),
        }
    }

    #[test]
    fn patterns_expand_with_capitalisation() {
        let mut rng = SimRng::derive(1, streams::NAMES);
        let mut seen_patterns = BTreeSet::new();
        for _ in 0..200 {
            let name = generate(&pool(), &mut rng);
            assert!(!name.contains('{') && !name.contains('}'), "{name}");
            assert!(name.chars().next().unwrap().is_uppercase(), "{name}");
            seen_patterns.insert(name.starts_with("Elder "));
            if !name.starts_with("Elder ") {
                let given = name.split(' ').nth(1).unwrap();
                assert!(given.chars().next().unwrap().is_uppercase());
                assert!(given[1..].chars().all(|c| c.is_lowercase()), "{name}");
            }
        }
        assert_eq!(seen_patterns.len(), 2, "both patterns get used");
    }

    #[test]
    fn same_seed_same_names() {
        let names = |seed| {
            let mut rng = SimRng::derive(seed, streams::NAMES);
            (0..20).map(|_| generate(&pool(), &mut rng)).collect::<Vec<_>>()
        };
        assert_eq!(names(9), names(9));
        assert_ne!(names(9), names(10));
    }

    #[test]
    fn literal_text_is_preserved() {
        let mut p = pool();
        p.patterns = vec!["Hall of {family^}'s Sorrow".into()];
        let name = generate(&p, &mut SimRng::derive(3, streams::NAMES));
        assert!(name.starts_with("Hall of ") && name.ends_with("'s Sorrow"), "{name}");
    }
}
