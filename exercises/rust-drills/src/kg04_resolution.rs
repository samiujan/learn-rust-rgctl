//! KG stage 4 — extraction and two-pass resolution.
//!
//! Read `knowledge-graphs/05-from-source-code-to-graph.md` first.
//! Real anchors: `rgctl-plugin-api/src/lib.rs:502` (`Relation` with `to` + `to_qualified_hint`),
//! `rgctl/crates/rgctl-extraction/src/extractor.rs:420` (`populate_pass2`),
//! `:443-454` (inheritance resolved first).

use std::collections::HashMap;

/// A raw fact as pass 1 emits it: names, not ids. This is `Relation` shrunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawFact {
    /// Fully-qualified name of the caller — resolvable already, because it's in this file.
    pub from: String,
    /// Bare target name, e.g. `clearCart`.
    pub to: String,
    /// Pass 1's best-effort guess, e.g. `CartService.clearCart`. May be wrong; may be `None`.
    pub hint: Option<String>,
}

/// A resolved symbol definition, as pass 2 sees it after pass 1 committed all nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Def {
    pub fqn: String,
    pub id: u32,
}

/// Drill KG-4.1 — two-pass resolution.
///
/// Return `(resolved, unresolved)`:
/// * `resolved` — `(from_id, to_id)` pairs
/// * `unresolved` — a human-readable `"{from} -> {to}"` for every fact you could not resolve
///
/// Resolution rules (in order):
/// 1. The **caller** must resolve, by exact `fqn`; no caller → unresolved.
/// 2. If `hint` is `Some(h)` and exactly one `Def` has that `fqn` → that one wins.
/// 3. Otherwise, match the **bare name**: the last `::`-separated segment of each `fqn` (or the whole
///    `fqn` if it has no `::`). If **exactly one** def matches → use it.
/// 4. Otherwise (no match, or ambiguous) → **unresolved**.
///
/// Rule 4 is the important one: rgctl does not invent an edge when it is unsure. An ambiguous
/// `save()` with 3 candidates must stay unresolved (or carry `candidates` for the caller to pick),
/// never silently pick the first.
pub fn drill_kg_4_1_resolve(facts: &[RawFact], defs: &[Def]) -> (Vec<(u32, u32)>, Vec<String>) {
    todo!("build fqn→id map and bare-name→Vec<id> map, then apply rules 1-4 in order")
}

/// Drill KG-4.2 — why inheritance must be resolved before calls.
///
/// Walk `class` up its parent chain (given as `(child, parent)` pairs) looking for a definition of
/// `method` in `methods` (`(class, method)` pairs). Return `"DefiningClass::method"` for the first
/// class in the chain that defines it, else `None`.
///
/// Start at `class` itself (a class can define the method it's asked about).
///
/// **Must terminate on a cyclic hierarchy** (`CartService extends Base` + `Base extends CartService`)
/// — return `None` rather than looping forever. This is why `populate_pass2` resolves
/// `Extends`/`Implements` before the parallel call-resolution batch (`extractor.rs:443`): method
/// lookup needs the hierarchy, so the hierarchy must be resolved first.
pub fn drill_kg_4_2_resolve_inherited(
    parents: &[(&str, &str)],
    methods: &[(&str, &str)],
    class: &str,
    method: &str,
) -> Option<String> {
    todo!("loop up the chain with a visited set; check methods at each step")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defs() -> Vec<Def> {
        vec![
            Def { fqn: "CartService.clearCart".into(), id: 1 },
            Def { fqn: "CartService.addItem".into(), id: 2 },
            Def { fqn: "OrderService.clearCart".into(), id: 3 },
            Def { fqn: "OrderService.checkout".into(), id: 4 },
            Def { fqn: "product".into(), id: 5 },
        ]
    }

    #[test]
    fn kg4_1_resolves_hint_and_bare_name() {
        let facts = vec![
            // hint disambiguates the two clearCarts
            RawFact { from: "OrderService.checkout".into(), to: "clearCart".into(), hint: Some("CartService.clearCart".into()) },
            // unique bare name, no hint needed
            RawFact { from: "CartService.addItem".into(), to: "product".into(), hint: None },
        ];
        let (resolved, unresolved) = drill_kg_4_1_resolve(&facts, &defs());
        assert_eq!(resolved, vec![(4, 1), (2, 5)]);
        assert!(unresolved.is_empty());
    }

    #[test]
    fn kg4_1_ambiguous_stays_unresolved() {
        // No hint, and two defs named clearCart → must NOT pick one.
        let facts = vec![RawFact {
            from: "OrderService.checkout".into(),
            to: "clearCart".into(),
            hint: None,
        }];
        let (resolved, unresolved) = drill_kg_4_1_resolve(&facts, &defs());
        assert!(resolved.is_empty(), "ambiguous names must not be guessed");
        assert_eq!(unresolved, vec!["OrderService.checkout -> clearCart".to_string()]);
    }

    #[test]
    fn kg4_1_bad_hint_falls_back_to_bare_name() {
        // A wrong hint must not poison a uniquely-resolvable name.
        let facts = vec![RawFact {
            from: "CartService.addItem".into(),
            to: "product".into(),
            hint: Some("Nope.nothere".into()),
        }];
        let (resolved, _) = drill_kg_4_1_resolve(&facts, &defs());
        assert_eq!(resolved, vec![(2, 5)]);
    }

    #[test]
    fn kg4_1_unknown_caller_is_unresolved() {
        let facts = vec![RawFact {
            from: "Ghost.method".into(),
            to: "product".into(),
            hint: None,
        }];
        let (resolved, unresolved) = drill_kg_4_1_resolve(&facts, &defs());
        assert!(resolved.is_empty());
        assert_eq!(unresolved.len(), 1);
    }

    #[test]
    fn kg4_2_inherited_lookup() {
        let parents = [("CartService", "BaseService"), ("BaseService", "AbstractRepo")];
        let methods = [("AbstractRepo", "save"), ("CartService", "addItem")];

        // defined on the class itself
        assert_eq!(
            drill_kg_4_2_resolve_inherited(&parents, &methods, "CartService", "addItem"),
            Some("CartService::addItem".to_string())
        );
        // inherited two levels up
        assert_eq!(
            drill_kg_4_2_resolve_inherited(&parents, &methods, "CartService", "save"),
            Some("AbstractRepo::save".to_string())
        );
        // not in the chain
        assert_eq!(drill_kg_4_2_resolve_inherited(&parents, &methods, "CartService", "delete"), None);
    }

    #[test]
    fn kg4_2_cyclic_hierarchy_terminates() {
        let parents = [("A", "B"), ("B", "A")];
        let methods = [("C", "save")];
        assert_eq!(drill_kg_4_2_resolve_inherited(&parents, &methods, "A", "save"), None);
    }
}
