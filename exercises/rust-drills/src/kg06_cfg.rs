//! KG stage 6 — control flow: successors, reachability, dead code.
//!
//! Read `knowledge-graphs/06-cpg-dataflow.md` first.
//! Real anchors: `rgctl/crates/rgctl-analysis/src/cfg.rs:323` (`reachable_blocks`), `:355`
//! (`prune_unreachable_blocks`), `:440` (`has_cycle`), `cfg_builder.rs:320`.
//!
//! This is an **instruction-level** control-flow graph — a basic-block CFG groups straight-line
//! instructions together for efficiency, but the reachability logic is identical.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instr {
    /// Plain statement: falls through to the next instruction.
    Assign,
    /// Conditional branch: falls through *and* can jump.
    CondJump(usize),
    /// Unconditional branch: only jumps.
    Jump(usize),
    /// Function exit: no successors.
    Return,
}

/// Drill KG-6.1 — successors of the instruction at `pc`.
///
/// Rules:
/// * `Assign` → `[pc + 1]` if that index is in range
/// * `CondJump(t)` → `[pc + 1, t]` (both, deduplicated, sorted, in range only)
/// * `Jump(t)` → `[t]` if in range, else `[]`
/// * `Return` → `[]`
/// * `pc >= instrs.len()` → `[]`
///
/// Out-of-range jump targets are **silently dropped**, not panicked on: a real CFG builder sees
/// malformed input (`cfg_builder.rs` prefers bounded degradation over a crash).
pub fn drill_kg_6_1_successors(instrs: &[Instr], pc: usize) -> Vec<usize> {
    todo!("match on instrs.get(pc); filter targets by < instrs.len()")
}

/// Drill KG-6.2 — reachable instructions from `entry`, sorted ascending.
///
/// Use a `VecDeque` + visited `HashSet` (or `Vec<bool>`) — and note that a loop makes this a cycle,
/// so dedup is mandatory.
pub fn drill_kg_6_2_reachable(instrs: &[Instr], entry: usize) -> Vec<usize> {
    todo!("BFS over successors; sort the result")
}

/// Drill KG-6.3 — dead code: instructions reachable from the entry at all.
///
/// Return the sorted complement of `drill_kg_6_2_reachable`. This is intra-function dead-code
/// detection — something a call graph can never see, because both branches live in the same function.
pub fn drill_kg_6_3_unreachable(instrs: &[Instr], entry: usize) -> Vec<usize> {
    todo!("0..len minus reachable")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// pc: 0 Assign, 1 CondJump(4), 2 Assign, 3 Jump(0), 4 Assign, 5 Return, 6 Assign (dead)
    fn program() -> Vec<Instr> {
        vec![
            Instr::Assign,
            Instr::CondJump(4),
            Instr::Assign,
            Instr::Jump(0),
            Instr::Assign,
            Instr::Return,
            Instr::Assign,
        ]
    }

    #[test]
    fn kg6_1_successors() {
        let p = program();
        assert_eq!(drill_kg_6_1_successors(&p, 0), vec![1]);
        assert_eq!(drill_kg_6_1_successors(&p, 1), vec![2, 4]);
        assert_eq!(drill_kg_6_1_successors(&p, 3), vec![0], "loop back edge");
        assert_eq!(drill_kg_6_1_successors(&p, 5), Vec::<usize>::new(), "Return has none");
        assert_eq!(drill_kg_6_1_successors(&p, 99), Vec::<usize>::new());
    }

    #[test]
    fn kg6_1_condjump_to_self_dedups() {
        // CondJump(len-1) at the last index: fall-through is out of range, jump is in range.
        let p = vec![Instr::CondJump(0)];
        assert_eq!(drill_kg_6_1_successors(&p, 0), vec![0]);
    }

    #[test]
    fn kg6_1_out_of_range_jump_dropped() {
        let p = vec![Instr::Jump(42)];
        assert_eq!(drill_kg_6_1_successors(&p, 0), Vec::<usize>::new());
    }

    #[test]
    fn kg6_2_reachable_with_loop() {
        let r = drill_kg_6_2_reachable(&program(), 0);
        assert_eq!(r, vec![0, 1, 2, 3, 4, 5], "6 is unreachable, 0..=5 is the loop body");
    }

    #[test]
    fn kg6_3_unreachable_is_dead_code() {
        assert_eq!(drill_kg_6_3_unreachable(&program(), 0), vec![6]);
        assert_eq!(
            drill_kg_6_3_unreachable(&[Instr::Return, Instr::Assign, Instr::Assign], 0),
            vec![1, 2]
        );
        assert_eq!(drill_kg_6_3_unreachable(&[], 0), Vec::<usize>::new());
    }
}
