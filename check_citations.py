#!/usr/bin/env python3
"""Audit every `path:line` citation in the course against the real rgctl checkout.

Bare filenames (e.g. `csr.rs:105`) are resolved by basename; ambiguous basenames are reported so
they can be disambiguated by hand. A citation is BAD when the file is not found, the line is past
EOF, or the target line is blank (which almost always means the number drifted).
"""
import pathlib
import re
import sys

LEARNING = pathlib.Path(__file__).resolve().parent
RGCTL = LEARNING.parent / "rgctl"

CITE = re.compile(r"(?:[\w./-]*/)?([\w-]+\.(?:rs|toml|md|sh|py)):(\d+)")
SKIP_DIRS = {"fixtures", "target"}


def build_index() -> dict[str, list[pathlib.Path]]:
    index: dict[str, list[pathlib.Path]] = {}
    for p in RGCTL.rglob("*"):
        if not p.is_file():
            continue
        if "target" in p.parts or "node_modules" in p.parts:
            continue
        index.setdefault(p.name, []).append(p)
    return index


def main() -> int:
    index = build_index()
    bad, ambiguous, total = [], [], 0
    for md in sorted(LEARNING.rglob("*.md")):
        if SKIP_DIRS & set(md.parts):
            continue
        for lineno, line in enumerate(md.read_text().splitlines(), 1):
            for m in CITE.finditer(line):
                name, num = m.group(1), int(m.group(2))
                total += 1
                candidates = index.get(name, [])
                if not candidates:
                    bad.append(f"{md.relative_to(LEARNING)}:{lineno}  no such file: {name}")
                    continue
                if len(candidates) > 1:
                    # keep the ambiguity note short: only report if none of them has that line
                    ok = any(
                        len(c.read_text().splitlines()) >= num
                        and c.read_text().splitlines()[num - 1].strip()
                        for c in candidates
                    )
                    if not ok:
                        ambiguous.append(
                            f"{md.relative_to(LEARNING)}:{lineno}  {name}:{num} matches nothing in "
                            f"{len(candidates)} candidates"
                        )
                    continue
                f = candidates[0]
                lines = f.read_text().splitlines()
                if num > len(lines):
                    bad.append(f"{md.relative_to(LEARNING)}:{lineno}  {name}:{num} past EOF ({len(lines)})")
                elif not lines[num - 1].strip():
                    bad.append(f"{md.relative_to(LEARNING)}:{lineno}  {name}:{num} is a BLANK line")
    print(f"citations checked: {total}")
    print(f"problems: {len(bad) + len(ambiguous)}")
    for b in bad:
        print("  BAD ", b)
    for a in ambiguous:
        print("  AMBIG", a)
    return 1 if bad or ambiguous else 0


if __name__ == "__main__":
    sys.exit(main())
