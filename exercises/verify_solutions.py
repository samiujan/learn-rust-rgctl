#!/usr/bin/env python3
"""Verify the reference solutions for rust-drills.

Copies the drills crate to a scratch dir, replaces every todo!() with its reference
implementation, and asserts that every replacement matched exactly once.
Run the result with cargo test. Used once while authoring the course; kept so the
answers in SOLUTIONS.md stay honest.
"""
import pathlib
import shutil
import subprocess
import sys

SRC = pathlib.Path(__file__).resolve().parent / "rust-drills"
DST = pathlib.Path("/tmp/drills-verify")

PAIRS = {
    "s01_ownership.rs": [
        ('todo!("return s.len()")', "s.len()"),
        (
            'todo!("advance by needle.len() on a hit, by 1 otherwise")',
            """if needle.is_empty() || needle.len() > haystack.len() {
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
    count""",
        ),
        (
            'todo!("split_once(\\"::\\") gives you the class part; return (class_slice, class_slice.len())")',
            """match raw.split_once("::") {
        Some((class, _)) => (class, class.len()),
        None => (raw, raw.len()),
    }""",
        ),
    ],
    "s02_enums.rs": [
        (
            """todo!("match every variant explicitly; do NOT use a `_` arm")""",
            """match t {
        RelType::Calls => 0,
        RelType::Contains => 1,
        RelType::Extends => 2,
        RelType::CoChangesWith => 7,
    }""",
        ),
        (
            'todo!("Ok(match code {{ ... }}) with a retired arm and a catch-all arm")',
            """Ok(match code {
        0 => RelType::Calls,
        1 => RelType::Contains,
        2 => RelType::Extends,
        3 => return Err(DecodeError::Retired(3)),
        7 => RelType::CoChangesWith,
        other => return Err(DecodeError::Unknown(other)),
    })""",
        ),
        (
            'todo!("write: retired edge type code {{code}} (former Violates) / unknown edge type code {{code}}")',
            """match self {
            DecodeError::Retired(c) => write!(f, "retired edge type code {c} (former Violates)"),
            DecodeError::Unknown(c) => write!(f, "unknown edge type code {c}"),
        }""",
        ),
        (
            'todo!("nested loop or a HashSet<&str>; return the first repeated element")',
            """let mut seen = std::collections::HashSet::new();
    for &n in names {
        if !seen.insert(n) {
            return Some(n);
        }
    }
    None""",
        ),
    ],
    "s03_traits.rs": [
        ('todo!("return &self.0")', "&self.0"),
        ('todo!("compare self.as_str() with other")', "self.as_str() == other"),
        (
            'todo!("fold over items, incrementing a HashMap entry")',
            """let mut counts = HashMap::new();
    for item in items {
        *counts.entry(item.clone()).or_insert(0) += 1;
    }
    counts""",
        ),
        (
            'todo!("match on the lowercase-ish input: Borrowed for the three known ones, Owned(otherwise)")',
            """match name {
        "rust" => Cow::Borrowed("rust"),
        "java" => Cow::Borrowed("java"),
        "python" => Cow::Borrowed("python"),
        other => Cow::Owned(other.to_string()),
    }""",
        ),
    ],
    "s04_iterators.rs": [
        (
            'todo!("edges.iter().fold(HashMap::new(), |mut acc, (t, _)| {{ ... }})")',
            """edges.iter().fold(HashMap::new(), |mut acc, (t, _)| {
        *acc.entry(*t).or_insert(0) += 1;
        acc
    })""",
        ),
        ('todo!("items.iter().map(f).collect()")', "items.iter().map(f).collect()"),
        (
            'todo!("partition / fold into two Vecs; failures hold the path")',
            """let mut ok = Vec::new();
    let mut failed = Vec::new();
    for (path, body) in files {
        if body.is_empty() {
            failed.push((*path).to_string());
        } else {
            ok.push((*path).to_string());
        }
    }
    (ok, failed)""",
        ),
        (
            'todo!("loop, call on_item(item), count")',
            """let mut n = 0;
    for item in items {
        on_item(item);
        n += 1;
    }
    n""",
        ),
    ],
    "s05_concurrency.rs": [
        (
            'todo!("lock, wait while g.len() == cap on not_full (in a while loop), then push_back + notify not_empty")',
            """let mut g = self.inner.lock().expect("queue mutex poisoned");
        while g.len() >= self.cap {
            g = self.not_full.wait(g).expect("queue mutex poisoned");
        }
        g.push_back(item);
        drop(g);
        self.not_empty.notify_one();""",
        ),
        (
            'todo!("lock, wait while empty on not_empty (while loop), pop_front, notify not_full")',
            """let mut g = self.inner.lock().expect("queue mutex poisoned");
        while g.is_empty() {
            g = self.not_empty.wait(g).expect("queue mutex poisoned");
        }
        let item = g.pop_front();
        drop(g);
        self.not_full.notify_one();
        item""",
        ),
        (
            'todo!("if full return Err(item); else push_back + notify not_empty")',
            """let mut g = self.inner.lock().expect("queue mutex poisoned");
        if g.len() >= self.cap {
            return Err(item);
        }
        g.push_back(item);
        drop(g);
        self.not_empty.notify_one();
        Ok(())""",
        ),
        (
            'todo!("Arc::new(AtomicU64::new(0)), spawn threads with move closures, join, load")',
            """let counter = Arc::new(AtomicU64::new(0));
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
    counter.load(Ordering::Relaxed)""",
        ),
    ],
    "s06_perf.rs": [
        (
            'todo!("slice self.targets[row_ptr[node] .. row_ptr[node + 1]]")',
            """let start = self.row_ptr[node as usize] as usize;
        let end = self.row_ptr[node as usize + 1] as usize;
        &self.targets[start..end]""",
        ),
        (
            'todo!("row_ptr[node+1] - row_ptr[node]")',
            "self.row_ptr[node as usize + 1] - self.row_ptr[node as usize]",
        ),
        (
            'todo!("counting sort: counts → prefix sum → place")',
            """let mut counts = vec![0u32; n];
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
    Csr { row_ptr, targets }""",
        ),
        (
            'todo!("csr.neighbors(node).iter().map(|&t| t as u64).sum()")',
            "csr.neighbors(node).iter().map(|&t| t as u64).sum()",
        ),
        (
            'todo!("out.clear(); push neighbours; sort_unstable; dedup; return out.len()")',
            """out.clear();
    out.extend_from_slice(csr.neighbors(node));
    out.sort_unstable();
    out.dedup();
    out.len()""",
        ),
    ],
    "kg01_degree.rs": [
        (
            'todo!("two counters per valid edge")',
            """let mut out = vec![0u32; n];
    let mut inc = vec![0u32; n];
    for &(f, t) in edges {
        if (f as usize) < n && (t as usize) < n {
            out[f as usize] += 1;
            inc[t as usize] += 1;
        }
    }
    (out, inc)""",
        ),
        (
            'todo!("filter by from == node && allowed.contains(&ty), collect, sort, dedup")',
            """let mut v: Vec<u32> = edges
        .iter()
        .filter(|(f, _, ty)| *f == node && allowed.contains(ty))
        .map(|(_, t, _)| *t)
        .collect();
    v.sort_unstable();
    v.dedup();
    v""",
        ),
        (
            'todo!("build (idx, deg) pairs, filter deg>0, sort by (-deg, idx), take k")',
            """let mut pairs: Vec<(u32, u32)> = in_degree
        .iter()
        .enumerate()
        .filter(|(_, d)| **d > 0)
        .map(|(i, d)| (i as u32, *d))
        .collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    pairs.truncate(k);
    pairs""",
        ),
        (
            'todo!("reuse drill_kg_1_1_degrees, then fold")',
            """let (out, inc) = drill_kg_1_1_degrees(n, edges);
    let valid = edges
        .iter()
        .filter(|(f, t)| (*f as usize) < n && (*t as usize) < n)
        .count();
    let max_out = out.iter().copied().max().unwrap_or(0);
    let isolated = (0..n).filter(|&i| out[i] == 0 && inc[i] == 0).count();
    (n, valid, max_out, isolated)""",
        ),
    ],
    "kg02_schema.rs": [
        (
            'todo!("match 0/1/3/4 → Some, everything else → None (no panic)")',
            """match code {
        0 => Some(DepKind::Calls),
        1 => Some(DepKind::Extends),
        3 => Some(DepKind::Implements),
        4 => Some(DepKind::Contains),
        _ => None,
    }""",
        ),
        (
            'todo!("fold links; unknown codes go to a BTreeSet/Vec that you sort + dedup")',
            """let mut counts: HashMap<DepKind, usize> = HashMap::new();
    let mut unknown: Vec<u8> = Vec::new();
    for l in links {
        match dep_kind(l.kind_code) {
            Some(k) => *counts.entry(k).or_insert(0) += 1,
            None => unknown.push(l.kind_code),
        }
    }
    unknown.sort_unstable();
    unknown.dedup();
    (counts, unknown)""",
        ),
        (
            'todo!("filter from/kind, then merge occurrences per target, then sort by target")',
            """let mut merged: HashMap<u32, u32> = HashMap::new();
    for l in links {
        if l.from != from {
            continue;
        }
        let Some(k) = dep_kind(l.kind_code) else {
            continue;
        };
        if !allowed.contains(&k) {
            continue;
        }
        *merged.entry(l.to).or_insert(0) += l.occurrences;
    }
    let mut out: Vec<(u32, u32)> = merged.into_iter().collect();
    out.sort_unstable_by_key(|(t, _)| *t);
    out""",
        ),
        (
            'todo!("Contains → false, everything else → true")',
            "!matches!(kind, DepKind::Contains)",
        ),
    ],
    "kg03_reachability.rs": [
        (
            'todo!("VecDeque frontier + HashSet visited; sort the result")',
            """if (start as usize) >= n {
        return Vec::new();
    }
    let mut adj: Vec<Vec<u32>> = vec![Vec::new(); n];
    for &(f, t) in edges {
        if (f as usize) < n && (t as usize) < n {
            adj[f as usize].push(t);
        }
    }
    let mut seen = HashSet::new();
    let mut q = VecDeque::new();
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
    v""",
        ),
        (
            'todo!("build reverse adjacency; iterative DFS twice")',
            """let mut adj: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut radj: Vec<Vec<u32>> = vec![Vec::new(); n];
    for &(f, t) in edges {
        if (f as usize) < n && (t as usize) < n {
            adj[f as usize].push(t);
            radj[t as usize].push(f);
        }
    }
    // Pass 1: iterative DFS, record finish order.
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
    comps""",
        ),
        (
            'todo!("SCCs → condensation → reverse BFS over components → expand members → sort")',
            """if (target as usize) >= n {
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
    // Condensation: dedup inter-component edges, then reverse it for ancestor search.
    let mut dag_rev: Vec<Vec<usize>> = vec![Vec::new(); comps.len()];
    let mut seen_edge: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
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
    let mut q = VecDeque::new();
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
    result""",
        ),
    ],
    "kg04_resolution.rs": [
        (
            'todo!("build fqn→id map and bare-name→Vec<id> map, then apply rules 1-4 in order")',
            """let mut by_fqn: HashMap<&str, u32> = HashMap::new();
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
    (resolved, unresolved)""",
        ),
        (
            'todo!("loop up the chain with a visited set; check methods at each step")',
            """let mut current: &str = class;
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
    }""",
        ),
    ],
    "kg05_storage.rs": [
        (
            'todo!("build_csr(n, edges) and build_csr(n, reversed)")',
            """let fwd = build_csr(n, edges);
    let reversed: Vec<(u32, u32)> = edges.iter().map(|&(f, t)| (t, f)).collect();
    let rev = build_csr(n, &reversed);
    BiCsr { fwd, rev }""",
        ),
        (
            'todo!("u32::to_le_bytes / from_le_bytes into the documented offsets")',
            """let mut row = [0u8; NODE_ROW_BYTES];
    row[0..4].copy_from_slice(&id.to_le_bytes());
    row[4] = node_type;
    row[5..9].copy_from_slice(&file_id.to_le_bytes());
    row[9..13].copy_from_slice(&line.to_le_bytes());
    row""",
        ),
        (
            'todo!("read the little-endian fields back out")',
            """let id = u32::from_le_bytes([row[0], row[1], row[2], row[3]]);
    let node_type = row[4];
    let file_id = u32::from_le_bytes([row[5], row[6], row[7], row[8]]);
    let line = u32::from_le_bytes([row[9], row[10], row[11], row[12]]);
    (id, node_type, file_id, line)""",
        ),
        ('todo!("table.get(idx)")', "table.get(idx)"),
    ],
    "kg06_cfg.rs": [
        (
            'todo!("match on instrs.get(pc); filter targets by < instrs.len()")',
            """let Some(instr) = instrs.get(pc) else {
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
    out""",
        ),
        (
            'todo!("BFS over successors; sort the result")',
            """if entry >= instrs.len() {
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
    out""",
        ),
        (
            'todo!("0..len minus reachable")',
            """let reachable: std::collections::HashSet<usize> =
        drill_kg_6_2_reachable(instrs, entry).into_iter().collect();
    (0..instrs.len()).filter(|i| !reachable.contains(i)).collect()""",
        ),
    ],
}


def main() -> int:
    if DST.exists():
        shutil.rmtree(DST)
    shutil.copytree(SRC, DST, ignore=shutil.ignore_patterns("target"))
    problems = []
    for filename, pairs in PAIRS.items():
        path = DST / "src" / filename
        text = path.read_text()
        for old, new in pairs:
            n = text.count(old)
            if n != 1:
                problems.append(f"{filename}: anchor matched {n}x (expected 1): {old[:70]!r}")
                continue
            text = text.replace(old, new)
        path.write_text(text)
    leftover = 0
    for p in (DST / "src").glob("*.rs"):
        for line in p.read_text().splitlines():
            stripped = line.strip()
            if "todo!(" in stripped and not stripped.startswith("//"):
                leftover += 1
    print(f"remaining todo!() count: {leftover}")
    if leftover:
        problems.append(f"{leftover} todo!() left unreplaced")
    for p in problems:
        print("PROBLEM:", p)
    if problems:
        return 1
    print("all anchors replaced exactly once; running cargo test...")
    return subprocess.call(["cargo", "test", "--offline"], cwd=DST)


if __name__ == "__main__":
    sys.exit(main())
