//! # mini-graph — the capstone
//!
//! Build your own code knowledge graph from **live rgctl output**, compute reverse reachability
//! (blast radius) yourself, and check your answer against rgctl's own.
//!
//! ```bash
//! cd learning/exercises/mini-graph
//! cargo run --offline                                  # default: fixtures/ecommerce-java, CartService::clearCart
//! cargo run --offline -- ../fixtures/ecommerce-java SomeClass::someMethod
//! cargo run --offline -- /path/to/any/indexed/repo 'Foo::bar'
//! ```
//!
//! The repo must already contain `.rgctl/` (run `rgctl discover .` in it first).
//!
//! ## What this program does (the whole pipeline, in one file)
//!
//! 1. shells out to `rgctl -f json relations --edge calls` and parses the JSON
//! 2. interns every node id to a dense `u32` (the stage-5 representation lesson)
//! 3. builds **forward and reverse CSR** adjacency (stage 6)
//! 4. computes reverse reachability = "what can reach this symbol" (stage 3)
//! 5. asks rgctl for the same answer and diffs them
//!
//! Step 5 is the important one: never trust your graph implementation without an oracle.
//!
//! ## Extension points
//!
//! Search for `TODO(you)` — there are four, in rough order of difficulty.

use std::collections::{HashMap, VecDeque};
use std::process::Command;

/// A CSR graph with both directions, plus the names we need for output.
struct Graph {
    /// `names[i]` is the fully-qualified name of node `i`.
    names: Vec<String>,
    /// Forward CSR: `fwd_neighbors(i)` = what node i calls.
    fwd_offsets: Vec<u32>,
    fwd_targets: Vec<u32>,
    /// Reverse CSR: `rev_neighbors(i)` = what calls node i.
    rev_offsets: Vec<u32>,
    rev_targets: Vec<u32>,
}

impl Graph {
    fn fwd_neighbors(&self, node: u32) -> &[u32] {
        let lo = self.fwd_offsets[node as usize] as usize;
        let hi = self.fwd_offsets[node as usize + 1] as usize;
        &self.fwd_targets[lo..hi]
    }

    fn rev_neighbors(&self, node: u32) -> &[u32] {
        let lo = self.rev_offsets[node as usize] as usize;
        let hi = self.rev_offsets[node as usize + 1] as usize;
        &self.rev_targets[lo..hi]
    }

    /// Everything that transitively reaches `start` (including `start` itself).
    ///
    /// This is `blast-radius`. Note the visited set: real code graphs have cycles, and rgctl's
    /// own fixture reports 22 circular dependencies — BFS without dedup would never terminate.
    fn ancestors(&self, start: u32) -> Vec<u32> {
        let mut seen = vec![false; self.names.len()];
        let mut queue = VecDeque::new();
        seen[start as usize] = true;
        queue.push_back(start);
        let mut out = Vec::new();
        while let Some(node) = queue.pop_front() {
            out.push(node);
            for &pred in self.rev_neighbors(node) {
                if !seen[pred as usize] {
                    seen[pred as usize] = true;
                    queue.push_back(pred);
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// Nodes sorted by in-degree, descending. High in-degree = "many things call this".
    fn top_hubs(&self, k: usize) -> Vec<(u32, u32)> {
        let mut degrees: Vec<(u32, u32)> = (0..self.names.len() as u32)
            .map(|n| {
                let lo = self.rev_offsets[n as usize];
                let hi = self.rev_offsets[n as usize + 1];
                (n, hi - lo)
            })
            .filter(|(_, d)| *d > 0)
            .collect();
        degrees.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        degrees.truncate(k);
        degrees
    }
}

/// Build a CSR from `(from, to)` pairs, in `O(V + E)` with counting sort.
///
/// This is `build_csr` from drill 6.1, inlined so the capstone stands alone.
fn csr(n: usize, edges: &[(u32, u32)]) -> (Vec<u32>, Vec<u32>) {
    let mut counts = vec![0u32; n];
    for &(from, _) in edges {
        counts[from as usize] += 1;
    }
    let mut offsets = vec![0u32; n + 1];
    for i in 0..n {
        offsets[i + 1] = offsets[i] + counts[i];
    }
    let mut cursor = offsets[..n].to_vec();
    let mut targets = vec![0u32; edges.len()];
    for &(from, to) in edges {
        let slot = cursor[from as usize] as usize;
        targets[slot] = to;
        cursor[from as usize] += 1;
    }
    (offsets, targets)
}

fn run_rgctl(repo: &str, args: &[&str]) -> Result<String, Box<dyn std::error::Error>> {
    let output = Command::new("rgctl").args(args).current_dir(repo).output()?;
    if !output.status.success() {
        return Err(format!(
            "rgctl {} failed ({}):\n{}",
            args.join(" "),
            output.status,
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let repo = args
        .next()
        .unwrap_or_else(|| "../../fixtures/ecommerce-java".to_string());
    let symbol = args
        .next()
        .unwrap_or_else(|| "CartService::clearCart".to_string());

    if !std::path::Path::new(&repo).join(".rgctl").is_dir() {
        return Err(format!(
            "no .rgctl/ index under `{repo}`.\n\
             Run `rgctl discover .` there first, or pass a path to an indexed repo:\n\
             cargo run --offline -- /path/to/repo 'Foo::bar'"
        )
        .into());
    }

    println!("repo:   {repo}");
    println!("symbol: {symbol}\n");

    // ---------------------------------------------------------------- 1. fetch real edges
    //
    // `--limit` is not optional here. A seedless `relations` query truncates by default (you will
    // see `returned` < `total`), and building a graph from a truncated edge list silently produces
    // a wrong blast radius. Always compare the two numbers before trusting an answer — that is the
    // habit this line exists to teach.
    let raw = run_rgctl(
        &repo,
        &["-f", "json", "relations", "--edge", "calls", "--limit", "100000"],
    )?;
    let doc: serde_json::Value = serde_json::from_str(&raw)?;

    let edges_json = doc["edges"]
        .as_array()
        .ok_or("unexpected JSON: no `edges` array")?;
    let total = doc["total"].as_u64().unwrap_or(0);
    println!(
        "rgctl relations --edge calls → {} aggregated call edges (total reported: {total})",
        edges_json.len()
    );
    if (edges_json.len() as u64) < total {
        println!(
            "  WARNING: truncated ({}/{total}) — raise --limit or every answer below is wrong",
            edges_json.len()
        );
    }
    println!();

    // ---------------------------------------------------------------- 2. intern ids → u32
    let mut names: Vec<String> = Vec::new();
    let mut index: HashMap<String, u32> = HashMap::new();
    let mut intern = |id: &str, name: &str| -> u32 {
        *index.entry(id.to_string()).or_insert_with(|| {
            names.push(name.to_string());
            (names.len() - 1) as u32
        })
    };

    let mut edges: Vec<(u32, u32)> = Vec::with_capacity(edges_json.len());
    for e in edges_json {
        let src = &e["source"];
        let dst = &e["target"];
        let (Some(sid), Some(sname)) = (src["id"].as_str(), src["qualified_name"].as_str()) else {
            continue;
        };
        let (Some(tid), Some(tname)) = (dst["id"].as_str(), dst["qualified_name"].as_str()) else {
            continue;
        };
        let from = intern(sid, sname);
        let to = intern(tid, tname);
        edges.push((from, to));
    }
    drop(intern);

    // ---------------------------------------------------------------- 3. build CSR both ways
    let n = names.len();
    let reversed: Vec<(u32, u32)> = edges.iter().map(|&(f, t)| (t, f)).collect();
    let (fwd_offsets, fwd_targets) = csr(n, &edges);
    let (rev_offsets, rev_targets) = csr(n, &reversed);
    let graph = Graph {
        names,
        fwd_offsets,
        fwd_targets,
        rev_offsets,
        rev_targets,
    };
    println!(
        "your graph: {n} nodes, {} directed call edges ({} bytes of CSR row data)\n",
        edges.len(),
        (graph.fwd_offsets.len() + graph.fwd_targets.len() + graph.rev_offsets.len()
            + graph.rev_targets.len())
            * 4
    );

    // ---------------------------------------------------------------- 4. resolve the symbol
    // rgctl reports `Class::method`; the graph stores `pkg.Class.method`. Match on the suffix.
    let wanted = symbol.replace("::", ".");
    let seed = graph
        .names
        .iter()
        .position(|name| name == &wanted || name.ends_with(&format!(".{wanted}")))
        .ok_or_else(|| {
            format!("symbol `{symbol}` not found among {} nodes", graph.names.len())
        })? as u32;
    println!("seed: node {seed} = {}\n", graph.names[seed as usize]);

    // Forward direction: what the seed calls. Worth printing once so you see that the two
    // directions really are different — `callers` and `callees` are not the same query.
    let callees = graph.fwd_neighbors(seed);
    println!("direct callees of the seed: {}", callees.len());
    for &node in callees {
        println!("  → {}", graph.names[node as usize]);
    }
    println!();

    // ---------------------------------------------------------------- 5. your answer
    let mine = graph.ancestors(seed);
    println!("=== your blast radius ===");
    println!("impact zone: {} node(s)", mine.len());
    for &node in &mine {
        let mark = if node == seed { " (target)" } else { "" };
        println!("  - {}{mark}", graph.names[node as usize]);
    }

    // ---------------------------------------------------------------- 6. rgctl's answer
    println!("\n=== rgctl blast-radius ===");
    let raw = run_rgctl(&repo, &["-f", "json", "blast-radius", &symbol])?;
    let theirs: serde_json::Value = serde_json::from_str(&raw)?;
    let metrics = &theirs["metrics"];
    let their_zone = theirs["topology"]["impact_zone"]
        .as_array()
        .map(|a| a.len())
        .unwrap_or(0);
    println!(
        "score: {}  direct_callers: {}  impact_zone: {}",
        metrics["score"], metrics["direct_callers_count"], their_zone
    );

    // ---------------------------------------------------------------- 7. diff
    println!("\n=== verdict ===");
    // rgctl's zone counts callers; ours includes the target itself.
    let mine_without_target = mine.len().saturating_sub(1);
    if mine_without_target == their_zone {
        println!(
            "MATCH: both agree {} symbol(s) transitively depend on `{}`.",
            their_zone, symbol
        );
    } else {
        println!(
            "DIFF: you found {mine_without_target}, rgctl found {their_zone}.\n\
             Usual causes: (a) rgctl's blast engine follows more edge kinds than `calls`,\n\
             (b) it collapses SCCs, (c) it resolves overloads you did not see.\n\
             Investigate before assuming either side is right."
        );
    }

    // ---------------------------------------------------------------- 8. a little analytics
    println!("\n=== top hubs by in-degree (most-called functions) ===");
    for (node, degree) in graph.top_hubs(5) {
        println!("  {degree:>4}  {}", graph.names[node as usize]);
    }

    // ---------------------------------------------------------------- TODO(you)
    //
    // TODO(you) 1 — Direct vs transitive.
    //   Print only the *direct* callers (rev_neighbors(seed)) and compare with
    //   `rgctl -f json callers <name> --class <Class> --depth 1`.
    //
    // TODO(you) 2 — Cycles.
    //   Implement `find_sccs` (drill kg3.2) over this graph and print how many components have
    //   size > 1. `rgctl discover` claims "22 circular dependencies" on this fixture. Can you
    //   reproduce a comparable number? What does rgctl count that you don't?
    //
    // TODO(you) 3 — Depth limit.
    //   Add a `--depth N` argument to `ancestors` (stop expanding past N hops) and explain why
    //   rgctl's `BlastRadiusAnalyzer` uses a default depth of 10 (`blast_radius.rs:7`).
    //
    // TODO(you) 4 — Other edge kinds.
    //   Re-run with `--edge extends` and `--edge implements`. Then decide what "blast radius"
    //   should mean for a change to a class vs a change to a method, and write down your answer.
    //   (This is the schema-design question from knowledge-graphs/02.)

    Ok(())
}
