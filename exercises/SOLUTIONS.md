# Reference solutions

**Read this only after you've spent real time on a drill.** The value is in the retyping, not the
reading — if you look first, copy the shape from memory afterwards with the file closed.

Every solution below was verified: `python3 verify_solutions.py` copies the crate, substitutes each
body, and runs the whole suite. Result on the authoring machine:

```
remaining todo!() count: 0
test result: ok. 58 passed; 0 failed
```

That matters because it proves the tests are *satisfiable as written*. If your implementation can't
pass a test, re-read the assertion — it usually encodes a case you skipped (empty input, cycles,
out-of-range indices, ambiguity).

---

## s01 — ownership and borrowing

```rust
// 1.1
pub fn drill_1_1_len_by_ref(s: &str) -> usize {
    s.len()
}

// 1.2  non-overlapping count; advance by needle.len() on a hit
pub fn drill_1_2_count_needle(haystack: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() || needle.len() > haystack.len() {
        return 0;
    }
    let mut count = 0;
    let mut i = 0;
    while i + needle.len() <= haystack.len() {
        if &haystack[i..i + needle.len()] == needle {
            count += 1;
            i += needle.len();
        } else {
            i += 1;
        }
    }
    count
}

// 1.3  the returned &str borrows from `raw`
pub fn drill_1_3_borrow_name(raw: &str) -> (&str, usize) {
    match raw.split_once("::") {
        Some((class, _)) => (class, class.len()),
        None => (raw, raw.len()),
    }
}
```

**Why `&str` and not `String`:** the caller keeps ownership; no allocation. rgctl's
`arc_str(value: impl AsRef<str>)` (`schema.rs:164`) is the more general version.
**The design question:** `Relation.to` is `String` because it is produced per-file and must outlive
the parse; the CSR uses `u32` because by then names are resolved into indices.

Note `needle.is_empty()` is checked **first**. `while i + 0 <= len` would loop forever with
`i += 0` — the exact class of bug the `todo!()` hint was warning about.

---

## s02 — enums, match, Option, Result

```rust
// 2.1  no `_` arm: adding a variant must break this function
pub fn rel_code(t: RelType) -> u8 {
    match t {
        RelType::Calls => 0,
        RelType::Contains => 1,
        RelType::Extends => 2,
        RelType::CoChangesWith => 7,
    }
}

// 2.2  every way a stored byte can be wrong is an explicit arm
pub fn rel_from_code(code: u8) -> Result<RelType, DecodeError> {
    Ok(match code {
        0 => RelType::Calls,
        1 => RelType::Contains,
        2 => RelType::Extends,
        3 => return Err(DecodeError::Retired(3)),
        7 => RelType::CoChangesWith,
        other => return Err(DecodeError::Unknown(other)),
    })
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Retired(c) => write!(f, "retired edge type code {c} (former Violates)"),
            DecodeError::Unknown(c) => write!(f, "unknown edge type code {c}"),
        }
    }
}

// 2.3
pub fn drill_2_3_first_duplicate<'a>(names: &[&'a str]) -> Option<&'a str> {
    let mut seen = std::collections::HashSet::new();
    for &n in names {
        if !seen.insert(n) {
            return Some(n);
        }
    }
    None
}
```

Notice `rel_from_code` hard-codes the numbers instead of calling `rel_code`. That is deliberate: the
decoder must independently pin every code, or a renumbering bug would silently round-trip. rgctl has
the same property, which is why `csr.rs` needs a test across both directions.

---

## s03 — traits, generics, Cow

```rust
impl AsRef<str> for InternedStr {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl PartialEq<str> for InternedStr {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

pub fn count_by<T>(items: &[T]) -> HashMap<T, usize>
where
    T: Eq + Hash + Clone,
{
    let mut counts = HashMap::new();
    for item in items {
        *counts.entry(item.clone()).or_insert(0) += 1;
    }
    counts
}

pub fn language_ident(name: &str) -> Cow<'static, str> {
    match name {
        "rust" => Cow::Borrowed("rust"),
        "java" => Cow::Borrowed("java"),
        "python" => Cow::Borrowed("python"),
        other => Cow::Owned(other.to_string()),
    }
}
```

`Cow::Borrowed` here points at a `&'static str` literal — no allocation. Only the unknown case pays.
At rgctl's scale that is the difference between ~1M allocations and a handful.

---

## s04 — iterators, closures, partial failure

```rust
// 4.1
pub fn drill_4_1_count_edges_by_type(edges: &[(u8, u64)]) -> HashMap<u8, usize> {
    edges.iter().fold(HashMap::new(), |mut acc, (t, _)| {
        *acc.entry(*t).or_insert(0) += 1;
        acc
    })
}

// 4.2  the sequential twin of par_map
pub fn map_seq<T, R, F>(items: &[T], f: F) -> Vec<R>
where
    F: Fn(&T) -> R,
{
    items.iter().map(f).collect()
}

// 4.3  failures are values, not panics
pub fn drill_4_3_collect_partial(files: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
    let mut ok = Vec::new();
    let mut failed = Vec::new();
    for (path, body) in files {
        if body.is_empty() {
            failed.push((*path).to_string());
        } else {
            ok.push((*path).to_string());
        }
    }
    (ok, failed)
}

// 4.4
pub fn drill_4_4_for_each<T, F>(items: &[T], on_item: F) -> usize
where
    F: Fn(&T) + Send + Sync,
{
    let mut n = 0;
    for item in items {
        on_item(item);
        n += 1;
    }
    n
}
```

**The question in 4.2:** to turn `map_seq` into `par_iter`, add `T: Sync` (items are read from
several threads) and `R: Send` (results travel back), and tighten `F` to `Fn(&T) -> R + Sync + Send`.
That is exactly `par_map` (`parallel.rs:114`).

---

## s05 — bounded queue and atomics

```rust
pub fn push(&self, item: T) {
    let mut g = self.inner.lock().expect("queue mutex poisoned");
    while g.len() >= self.cap {
        g = self.not_full.wait(g).expect("queue mutex poisoned");
    }
    g.push_back(item);
    drop(g);
    self.not_empty.notify_one();
}

pub fn pop(&self) -> Option<T> {
    let mut g = self.inner.lock().expect("queue mutex poisoned");
    while g.is_empty() {
        g = self.not_empty.wait(g).expect("queue mutex poisoned");
    }
    let item = g.pop_front();
    drop(g);
    self.not_full.notify_one();
    item
}

pub fn try_push(&self, item: T) -> Result<(), T> {
    let mut g = self.inner.lock().expect("queue mutex poisoned");
    if g.len() >= self.cap {
        return Err(item);
    }
    g.push_back(item);
    drop(g);
    self.not_empty.notify_one();
    Ok(())
}

pub fn drill_5_2_parallel_sum(threads: usize, per_thread: u64) -> u64 {
    let counter = Arc::new(AtomicU64::new(0));
    let mut handles = Vec::new();
    for _ in 0..threads {
        let c = Arc::clone(&counter);
        handles.push(std::thread::spawn(move || {
            for _ in 0..per_thread {
                c.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }
    for h in handles {
        h.join().expect("worker thread panicked");
    }
    counter.load(Ordering::Relaxed)
}
```

Three details that make or break this:

1. **`while`, not `if`, around `wait`.** A `Condvar` may wake spuriously, and another thread may
   grab the slot first. Re-checking in a loop is mandatory.
2. **`wait(g)` returns the guard** — you must reassign it (`g = ...wait(g)`), because the lock was
   released while waiting.
3. **`drop(g)` before `notify_one`.** Notifying while holding the lock causes the woken thread to
   immediately block again on the mutex — a real (if minor) thundering-herd cost.

`Relaxed` is correct for the counter: nothing else is published through it, so no ordering between
this counter and other memory is needed. This is the same reasoning as `stream.rs:69`.

---

## s06 — CSR and zero-allocation traversal

```rust
impl Csr {
    pub fn neighbors(&self, node: u32) -> &[u32] {
        let start = self.row_ptr[node as usize] as usize;
        let end = self.row_ptr[node as usize + 1] as usize;
        &self.targets[start..end]
    }

    pub fn out_degree(&self, node: u32) -> u32 {
        self.row_ptr[node as usize + 1] - self.row_ptr[node as usize]
    }
}

pub fn build_csr(n: usize, edges: &[(u32, u32)]) -> Csr {
    let mut counts = vec![0u32; n];
    let mut valid: Vec<(u32, u32)> = Vec::with_capacity(edges.len());
    for &(from, to) in edges {
        if (from as usize) < n && (to as usize) < n {
            counts[from as usize] += 1;
            valid.push((from, to));
        }
    }
    let mut row_ptr = vec![0u32; n + 1];
    for i in 0..n {
        row_ptr[i + 1] = row_ptr[i] + counts[i];
    }
    let mut cursor: Vec<u32> = row_ptr[..n].to_vec();
    let mut targets = vec![0u32; valid.len()];
    for (from, to) in valid {
        let slot = cursor[from as usize] as usize;
        targets[slot] = to;
        cursor[from as usize] += 1;
    }
    Csr { row_ptr, targets }
}

pub fn sum_neighbors(csr: &Csr, node: u32) -> u64 {
    csr.neighbors(node).iter().map(|&t| t as u64).sum()
}

pub fn dedup_neighbors_into(csr: &Csr, node: u32, out: &mut Vec<u32>) -> usize {
    out.clear();
    out.extend_from_slice(csr.neighbors(node));
    out.sort_unstable();
    out.dedup();
    out.len()
}
```

**The point of the counting sort:** no sorting (O(E log E)), no `Vec<Vec<u32>>`. Two passes over the
edges and one over the node count. `out_degree` reads only `row_ptr`, which is why the
struct-of-arrays split is worth it.

`out.clear()` keeps the allocation; `Vec::new()` would not. That's the `SegmentedSpill` pattern.

---

## kg01 — degree, typed neighbours, hubs

```rust
pub fn drill_kg_1_1_degrees(n: usize, edges: &[(u32, u32)]) -> (Vec<u32>, Vec<u32>) {
    let mut out = vec![0u32; n];
    let mut inc = vec![0u32; n];
    for &(f, t) in edges {
        if (f as usize) < n && (t as usize) < n {
            out[f as usize] += 1;
            inc[t as usize] += 1;
        }
    }
    (out, inc)
}

pub fn drill_kg_1_2_neighbors_of_type(edges: &[(u32, u32, u8)], node: u32, allowed: &[u8]) -> Vec<u32> {
    let mut v: Vec<u32> = edges
        .iter()
        .filter(|(f, _, ty)| *f == node && allowed.contains(ty))
        .map(|(_, t, _)| *t)
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

pub fn drill_kg_1_3_hubs(in_degree: &[u32], k: usize) -> Vec<(u32, u32)> {
    let mut pairs: Vec<(u32, u32)> = in_degree
        .iter()
        .enumerate()
        .filter(|(_, d)| **d > 0)
        .map(|(i, d)| (i as u32, *d))
        .collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    pairs.truncate(k);
    pairs
}

pub fn drill_kg_1_4_summary(n: usize, edges: &[(u32, u32)]) -> (usize, usize, u32, usize) {
    let (out, inc) = drill_kg_1_1_degrees(n, edges);
    let valid = edges
        .iter()
        .filter(|(f, t)| (*f as usize) < n && (*t as usize) < n)
        .count();
    let max_out = out.iter().copied().max().unwrap_or(0);
    let isolated = (0..n).filter(|&i| out[i] == 0 && inc[i] == 0).count();
    (n, valid, max_out, isolated)
}
```

The tie-break in 1.3 (`then(a.0.cmp(&b.0))`) is not cosmetic: rgctl's artifacts must be identical
across runs, so every ordering needs a deterministic tiebreak.

---

## kg02 — schema decoding

```rust
pub fn dep_kind(code: u8) -> Option<DepKind> {
    match code {
        0 => Some(DepKind::Calls),
        1 => Some(DepKind::Extends),
        3 => Some(DepKind::Implements),
        4 => Some(DepKind::Contains),
        _ => None,
    }
}

pub fn drill_kg_2_1_count_kinds(links: &[Link]) -> (HashMap<DepKind, usize>, Vec<u8>) {
    let mut counts: HashMap<DepKind, usize> = HashMap::new();
    let mut unknown: Vec<u8> = Vec::new();
    for l in links {
        match dep_kind(l.kind_code) {
            Some(k) => *counts.entry(k).or_insert(0) += 1,
            None => unknown.push(l.kind_code),
        }
    }
    unknown.sort_unstable();
    unknown.dedup();
    (counts, unknown)
}

pub fn drill_kg_2_2_weighted_neighbors(links: &[Link], from: u32, allowed: &[DepKind]) -> Vec<(u32, u32)> {
    let mut merged: HashMap<u32, u32> = HashMap::new();
    for l in links {
        if l.from != from {
            continue;
        }
        let Some(k) = dep_kind(l.kind_code) else { continue };
        if !allowed.contains(&k) {
            continue;
        }
        *merged.entry(l.to).or_insert(0) += l.occurrences;
    }
    let mut out: Vec<(u32, u32)> = merged.into_iter().collect();
    out.sort_unstable_by_key(|(t, _)| *t);
    out
}

pub fn drill_kg_2_3_is_impact_edge(kind: DepKind) -> bool {
    !matches!(kind, DepKind::Contains)
}
```

Reporting unknown codes *and* continuing is the whole point of 2.1. A newer rgctl writing a new edge
type should not make your tool crash — it should make it say "I ignored code 9".

---

## kg03 — reachability, SCC, condensation

```rust
pub fn drill_kg_3_1_bfs_reach(n: usize, edges: &[(u32, u32)], start: u32) -> Vec<u32> {
    if (start as usize) >= n {
        return Vec::new();
    }
    let mut adj: Vec<Vec<u32>> = vec![Vec::new(); n];
    for &(f, t) in edges {
        if (f as usize) < n && (t as usize) < n {
            adj[f as usize].push(t);
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut q = std::collections::VecDeque::new();
    seen.insert(start);
    q.push_back(start);
    while let Some(x) = q.pop_front() {
        for &y in &adj[x as usize] {
            if seen.insert(y) {
                q.push_back(y);
            }
        }
    }
    let mut v: Vec<u32> = seen.into_iter().collect();
    v.sort_unstable();
    v
}

pub fn drill_kg_3_2_find_sccs(n: usize, edges: &[(u32, u32)]) -> Vec<Vec<u32>> {
    let mut adj: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut radj: Vec<Vec<u32>> = vec![Vec::new(); n];
    for &(f, t) in edges {
        if (f as usize) < n && (t as usize) < n {
            adj[f as usize].push(t);
            radj[t as usize].push(f);
        }
    }
    // Pass 1: iterative DFS recording finish order.
    let mut visited = vec![false; n];
    let mut order: Vec<u32> = Vec::with_capacity(n);
    for s in 0..n {
        if visited[s] {
            continue;
        }
        visited[s] = true;
        let mut stack: Vec<(u32, usize)> = vec![(s as u32, 0)];
        while let Some((node, idx)) = stack.pop() {
            if idx < adj[node as usize].len() {
                stack.push((node, idx + 1));
                let next = adj[node as usize][idx];
                if !visited[next as usize] {
                    visited[next as usize] = true;
                    stack.push((next, 0));
                }
            } else {
                order.push(node);
            }
        }
    }
    // Pass 2: DFS on the reverse graph in reverse finish order.
    let mut comp = vec![usize::MAX; n];
    let mut comps: Vec<Vec<u32>> = Vec::new();
    for &s in order.iter().rev() {
        if comp[s as usize] != usize::MAX {
            continue;
        }
        let id = comps.len();
        let mut members: Vec<u32> = Vec::new();
        let mut stack = vec![s];
        comp[s as usize] = id;
        while let Some(node) = stack.pop() {
            members.push(node);
            for &p in &radj[node as usize] {
                if comp[p as usize] == usize::MAX {
                    comp[p as usize] = id;
                    stack.push(p);
                }
            }
        }
        members.sort_unstable();
        comps.push(members);
    }
    comps.sort_unstable_by_key(|c| c.first().copied().unwrap_or(u32::MAX));
    comps
}

pub fn drill_kg_3_3_ancestors_via_scc(n: usize, edges: &[(u32, u32)], target: u32) -> Vec<u32> {
    if (target as usize) >= n {
        return Vec::new();
    }
    let comps = drill_kg_3_2_find_sccs(n, edges);
    if comps.is_empty() {
        return Vec::new();
    }
    let mut comp_of = vec![usize::MAX; n];
    for (i, members) in comps.iter().enumerate() {
        for &m in members {
            comp_of[m as usize] = i;
        }
    }
    // Condensation: dedup inter-component edges, reversed for ancestor search.
    let mut dag_rev: Vec<Vec<usize>> = vec![Vec::new(); comps.len()];
    let mut seen_edge = std::collections::HashSet::new();
    for &(f, t) in edges {
        if (f as usize) >= n || (t as usize) >= n {
            continue;
        }
        let (cf, ct) = (comp_of[f as usize], comp_of[t as usize]);
        if cf != ct && seen_edge.insert((cf, ct)) {
            dag_rev[ct].push(cf);
        }
    }
    let start = comp_of[target as usize];
    let mut seen = vec![false; comps.len()];
    let mut q = std::collections::VecDeque::new();
    seen[start] = true;
    q.push_back(start);
    let mut result: Vec<u32> = Vec::new();
    while let Some(c) = q.pop_front() {
        result.extend(comps[c].iter().copied());
        for &p in &dag_rev[c] {
            if !seen[p] {
                seen[p] = true;
                q.push_back(p);
            }
        }
    }
    result.sort_unstable();
    result
}
```

The interesting part is the **gap between 3.2 and rgctl's version**. This is `O(V+E)` per query; rgctl
precomputes the closure at discover time and answers in `O(1)` from a bitset. Both are "correct"; they
differ in where the cost is paid (`blast_radius_scc.rs:9-12`).

---

## kg04 — two-pass resolution

```rust
pub fn drill_kg_4_1_resolve(facts: &[RawFact], defs: &[Def]) -> (Vec<(u32, u32)>, Vec<String>) {
    let mut by_fqn: HashMap<&str, u32> = HashMap::new();
    let mut by_bare: HashMap<&str, Vec<u32>> = HashMap::new();
    for d in defs {
        by_fqn.insert(d.fqn.as_str(), d.id);
        let bare = d.fqn.rsplit("::").next().unwrap_or(d.fqn.as_str());
        by_bare.entry(bare).or_default().push(d.id);
    }
    let mut resolved: Vec<(u32, u32)> = Vec::new();
    let mut unresolved: Vec<String> = Vec::new();
    for fact in facts {
        let label = || format!("{} -> {}", fact.from, fact.to);
        let Some(&from_id) = by_fqn.get(fact.from.as_str()) else {
            unresolved.push(label());
            continue;
        };
        let mut target: Option<u32> = None;
        if let Some(hint) = fact.hint.as_deref() {
            target = by_fqn.get(hint).copied();
        }
        if target.is_none() {
            if let Some(ids) = by_bare.get(fact.to.as_str()) {
                if ids.len() == 1 {
                    target = Some(ids[0]);
                }
            }
        }
        match target {
            Some(to_id) => resolved.push((from_id, to_id)),
            None => unresolved.push(label()),
        }
    }
    (resolved, unresolved)
}

pub fn drill_kg_4_2_resolve_inherited(
    parents: &[(&str, &str)],
    methods: &[(&str, &str)],
    class: &str,
    method: &str,
) -> Option<String> {
    let mut current: &str = class;
    let mut visited = std::collections::HashSet::new();
    loop {
        if !visited.insert(current) {
            return None;
        }
        if methods.iter().any(|&(c, m)| c == current && m == method) {
            return Some(format!("{current}::{method}"));
        }
        match parents.iter().find(|(child, _)| *child == current) {
            Some((_, parent)) => current = *parent,
            None => return None,
        }
    }
}
```

`ids.len() == 1` is the line that matters. Two candidates → unresolved. An earlier rgctl-era habit of
"take the first match" turns ambiguous dispatch into confidently wrong edges, and a wrong edge in a
call graph is worse than a missing one for review purposes.

---

## kg05 — bidirectional CSR and fixed-width rows

```rust
pub fn drill_kg_5_1_build_bidirectional(n: usize, edges: &[(u32, u32)]) -> BiCsr {
    let fwd = build_csr(n, edges);
    let reversed: Vec<(u32, u32)> = edges.iter().map(|&(f, t)| (t, f)).collect();
    let rev = build_csr(n, &reversed);
    BiCsr { fwd, rev }
}

pub fn drill_kg_5_2_encode_node_row(id: u32, node_type: u8, file_id: u32, line: u32) -> [u8; NODE_ROW_BYTES] {
    let mut row = [0u8; NODE_ROW_BYTES];
    row[0..4].copy_from_slice(&id.to_le_bytes());
    row[4] = node_type;
    row[5..9].copy_from_slice(&file_id.to_le_bytes());
    row[9..13].copy_from_slice(&line.to_le_bytes());
    row
}

pub fn drill_kg_5_2_decode_node_row(row: &[u8; NODE_ROW_BYTES]) -> (u32, u8, u32, u32) {
    let id = u32::from_le_bytes([row[0], row[1], row[2], row[3]]);
    let node_type = row[4];
    let file_id = u32::from_le_bytes([row[5], row[6], row[7], row[8]]);
    let line = u32::from_le_bytes([row[9], row[10], row[11], row[12]]);
    (id, node_type, file_id, line)
}

pub fn drill_kg_5_3_row(table: &[[u8; NODE_ROW_BYTES]], idx: usize) -> Option<&[u8; NODE_ROW_BYTES]> {
    table.get(idx)
}
```

Little-endian because rgctl's format is read on any platform — the byte order must be pinned by the
format, never by the CPU. (Field-real `NodeRow` is 64 bytes with a compile-time size assertion, so a
future field addition can't silently shift every row.)

---

## kg06 — control flow and dead code

```rust
pub fn drill_kg_6_1_successors(instrs: &[Instr], pc: usize) -> Vec<usize> {
    let Some(instr) = instrs.get(pc) else {
        return Vec::new();
    };
    let mut out: Vec<usize> = match *instr {
        Instr::Assign => vec![pc + 1],
        Instr::CondJump(t) => vec![pc + 1, t],
        Instr::Jump(t) => vec![t],
        Instr::Return => Vec::new(),
    };
    out.retain(|&t| t < instrs.len());
    out.sort_unstable();
    out.dedup();
    out
}

pub fn drill_kg_6_2_reachable(instrs: &[Instr], entry: usize) -> Vec<usize> {
    if entry >= instrs.len() {
        return Vec::new();
    }
    let mut seen = vec![false; instrs.len()];
    let mut q = std::collections::VecDeque::new();
    seen[entry] = true;
    q.push_back(entry);
    let mut out = Vec::new();
    while let Some(pc) = q.pop_front() {
        out.push(pc);
        for s in drill_kg_6_1_successors(instrs, pc) {
            if !seen[s] {
                seen[s] = true;
                q.push_back(s);
            }
        }
    }
    out.sort_unstable();
    out
}

pub fn drill_kg_6_3_unreachable(instrs: &[Instr], entry: usize) -> Vec<usize> {
    let reachable: std::collections::HashSet<usize> =
        drill_kg_6_2_reachable(instrs, entry).into_iter().collect();
    (0..instrs.len()).filter(|i| !reachable.contains(i)).collect()
}
```

`retain` before `sort`/`dedup` is the "bounded degradation" choice: a malformed jump target is
dropped, not panicked on. rgctl's CFG builder makes the same trade (`cfg.rs:323`).

---

## The capstone

`exercises/mini-graph/src/main.rs` is already complete — run it, read it, then do the four
`TODO(you)` items. Its verified output on the fixture:

```
rgctl relations --edge calls → 290 aggregated call edges (total reported: 290)
your graph: 218 nodes, 290 directed call edges (4072 bytes of CSR row data)
seed: node 58 = com.example.ecommerce.service.CartService.clearCart

=== your blast radius ===
impact zone: 2 node(s)
  - com.example.ecommerce.service.OrderService.checkout
  - com.example.ecommerce.service.CartService.clearCart (target)

=== rgctl blast-radius ===
score: 25.05  direct_callers: 1  impact_zone: 1

=== verdict ===
MATCH: both agree 1 symbol(s) transitively depend on `CartService::clearCart`.
```

Two numbers to notice. **290 edges but only 218 nodes** — most nodes are call *targets* never seen as
sources, which is exactly why interning must happen from both endpoints. And **your zone is 2 because
it includes the target**, while rgctl's `impact_zone` is callers only. Getting the off-by-one *wrong*
in your favour is the classic way to "match" a tool while computing something else.
