#!/usr/bin/env bash
# Does anything `cargo audit` flags actually ship in the Windows binary?
#
# The answer has to be "no", and it has to be checkable by somebody who does
# not trust the answer — an IT security review is exactly that person. Run
# this whenever a dependency changes or `.cargo/audit.toml` grows an entry.
#
#     ./scripts/shipped-crates.sh
#
# Exits non-zero if a flagged crate is in the Windows build, which is the point
# at which the ignore list stops being defensible and the dependency has to go.
set -uo pipefail

cd "$(dirname "$0")/.."
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Every advisory in the tree, ignore list or not.
#
# Audited from a copy in a scratch directory, so `.cargo/audit.toml` is not
# picked up. Reading the ignore list here would make the check confirm itself:
# the first version did exactly that and reported one flagged crate instead of
# fourteen.
cp Cargo.lock "$work/Cargo.lock"
( cd "$work" && cargo audit --file Cargo.lock --json 2>/dev/null ) \
  | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{
      const j=JSON.parse(s);
      const from=(list)=>(list||[]).map(w=>(w.package||{}).name).filter(Boolean);
      const warns=Object.values(j.warnings||{}).flat().map(w=>(w.package||{}).name);
      const vulns=((j.vulnerabilities||{}).list||[]).map(v=>(v.package||{}).name);
      const all=[...new Set([...warns,...vulns].filter(Boolean))].sort();
      // No trailing newline when there is nothing: an empty line counts as a
      // crate, and this script reported "1 flagged" against a clean audit.
      if (all.length) console.log(all.join("\n"));
    })' > "$work/flagged.txt"

# Every crate compiled for Windows, including build scripts and proc macros.
cargo tree --workspace --target x86_64-pc-windows-msvc --edges normal,build 2>/dev/null \
  | grep -oE '[a-z0-9_-]+ v[0-9]' \
  | sed 's/ v[0-9]$//' \
  | sort -u > "$work/built.txt"

both="$(comm -12 "$work/flagged.txt" "$work/built.txt")"

printf 'flagged in Cargo.lock : %s\n' "$(wc -l < "$work/flagged.txt" | tr -d ' ')"
printf 'compiled for Windows  : %s\n' "$(wc -l < "$work/built.txt" | tr -d ' ')"

if [ -n "$both" ]; then
  printf '\nFLAGGED CRATES THAT SHIP:\n%s\n' "$both"
  exit 1
fi

printf '\nnone of the flagged crates is in the Windows build\n'
