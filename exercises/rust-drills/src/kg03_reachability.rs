//! KG stage 3 — reachability, SCC, and the condensation.
//!
//! Read `knowledge-graphs/03-reachability-and-scc.md` first.
//! Real anchors: `rgctl/crates/rgctl-analysis/src/structural_topology.rs:181` (iterative Kosaraju),
//! `blast_radius_scc.rs:217-232` (bitset closure over the condensation DAG),
//! `blast_radius.rs:143` (depth-capped BFS — the cheap alternative).

use std::collections::{HashSet, VecDeque};

/// Drill KG-3.1 — forward reachability from `start`, via BFS.
///
/// Return **sorted**, deduplicated, and **including `start` itself** (a node can reach itself by
/// walking zero edges — for impact analysis you always include the target).
/// Ignore edges with endpoints `>= n`, and `start >= n` → empty result.
///
/// The `HashSet` of visited nodes is not optional: rgctl's fixture has 22 circular dependencies,
/// so any real graph has cycles, and BFS without dedup never terminates.
pub fn drill_kg_3_1_bfs_reach(n: usize, edges: &[(u32, u32)], start: u32) -> Vec<u32> {
    todo!("VecDeque frontier + HashSet visited; sort the result")
}

/// Drill KG-3.2 — strongly connected components, Kosaraju–Sharir.
///
/// Return one sorted `Vec<u32>` per component, with components ordered by their smallest member.
/// Every node appears in exactly one component; a node with no cycle is a component of one.
///
/// Implement **iteratively** (explicit `Vec` stack) — recursive DFS overflows on deep call chains,
/// which is exactly why rgctl's implementation is iterative (`structural_topology.rs:181`).
///
/// Kosaraju: (1) DFS on the graph pushing nodes by finish time; (2) pop in reverse finish order and
/// DFS on the *reverse* graph; each such DFS is one SCC.
pub fn drill_kg_3_2_find_sccs(n: usize, edges: &[(u32, u32)]) -> Vec<Vec<u32>> {
    todo!("build reverse adjacency; iterative DFS twice")
}

/// Drill KG-3.3 — the payoff: reachability through the condensation DAG.
///
/// Return every node that can reach `target` (transitively, including `target`), computed as:
/// 1. compute SCCs (reuse `drill_kg_3_2_find_sccs`)
/// 2. build the condensation DAG (one node per SCC, edges between different SCCs, deduplicated)
/// 3. reverse-BFS on the **DAG** to find all ancestor components of `target`'s component
/// 4. expand those components back to their member node ids
///
/// The test compares your answer against a naive reverse BFS, so correctness is checked against the
/// slow-but-obvious implementation. That is how you should verify any optimized algorithm.
pub fn drill_kg_3_3_ancestors_via_scc(n: usize, edges: &[(u32, u32)], target: u32) -> Vec<u32> {
    todo!("SCCs → condensation → reverse BFS over components → expand members → sort")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The obvious, obviously-correct implementation: reverse BFS. Test-local on purpose —
    /// you must not reuse it inside the drills.
    fn naive_ancestors(n: usize, edges: &[(u32, u32)], target: u32) -> Vec<u32> {
        let mut rev: Vec<Vec<u32>> = vec![Vec::new(); n];
        for &(f, t) in edges {
            if (f as usize) < n && (t as usize) < n {
                rev[t as usize].push(f);
            }
        }
        let mut seen = HashSet::new();
        let mut q = VecDeque::new();
        if (target as usize) < n {
            seen.insert(target);
            q.push_back(target);
        }
        while let Some(x) = q.pop_front() {
            for &p in &rev[x as usize] {
                if seen.insert(p) {
                    q.push_back(p);
                }
            }
        }
        let mut v: Vec<u32> = seen.into_iter().collect();
        v.sort_unstable();
        v
    }

    // 0 → 1 → 2 → 0  (a cycle), 3 → 1,  4 isolated
    fn cyclic() -> Vec<(u32, u32)> {
        vec![(0, 1), (1, 2), (2, 0), (3, 1)]
    }

    #[test]
    fn kg3_1_bfs_reach_handles_cycles() {
        let r = drill_kg_3_1_bfs_reach(5, &cyclic(), 0);
        assert_eq!(r, vec![0, 1, 2], "must terminate on a cycle and include start");
        assert_eq!(drill_kg_3_1_bfs_reach(5, &cyclic(), 3), vec![0, 1, 2, 3]);
        assert_eq!(drill_kg_3_1_bfs_reach(5, &cyclic(), 4), vec![4]);
        assert_eq!(drill_kg_3_1_bfs_reach(5, &cyclic(), 99), Vec::<u32>::new());
    }

    #[test]
    fn kg3_2_find_sccs() {
        let sccs = drill_kg_3_2_find_sccs(5, &cyclic());
        assert_eq!(sccs, vec![vec![0, 1, 2], vec![3], vec![4]]);
    }

    #[test]
    fn kg3_2_find_sccs_chain_is_all_singletons() {
        // A DAG: no component has more than one node.
        let dag = vec![(0, 1), (1, 2), (0, 2)];
        let sccs = drill_kg_3_2_find_sccs(3, &dag);
        assert_eq!(sccs, vec![vec![0], vec![1], vec![2]]);
    }

    #[test]
    fn kg3_2_find_sccs_empty_and_isolated() {
        assert_eq!(drill_kg_3_2_find_sccs(0, &[]), Vec::<Vec<u32>>::new());
        assert_eq!(drill_kg_3_2_find_sccs(2, &[]), vec![vec![0], vec![1]]);
    }

    #[test]
    fn kg3_3_matches_naive() {
        let graphs: Vec<(usize, Vec<(u32, u32)>)> = vec![
            (5, cyclic()),
            (6, vec![(0, 1), (2, 3), (1, 2), (3, 4), (4, 2)]),
            (4, vec![(0, 0)]), // self loop
            (3, vec![]),
        ];
        for (n, e) in graphs {
            for target in 0..(n as u32) {
                assert_eq!(
                    drill_kg_3_3_ancestors_via_scc(n, &e, target),
                    naive_ancestors(n, &e, target),
                    "mismatch for n={n} target={target} edges={e:?}"
                );
            }
        }
    }

    #[test]
    fn kg3_3_cycle_members_are_mutual_ancestors() {
        // 0,1,2 are one SCC: each reaches the others.
        assert_eq!(drill_kg_3_3_ancestors_via_scc(5, &cyclic(), 1), vec![0, 1, 2, 3]);
    }
}
