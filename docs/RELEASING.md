# RELEASING

> Klew is a draft. No version is published, and nothing should be tagged until
> that changes.

How a version of `klew` gets from this repo onto someone else's machine.
Written for whoever does this next — a human, or an AI agent picking up the
task in a session that has no memory of this one. Follow it exactly; do not
improvise the tag format or skip the checklist because the diff looks small.

---

## The whole mechanism, in one sentence

Pushing a git tag matching `v*` to `origin` is the release. Nothing else is a
release step — no manual upload, no draft to approve, no separate "publish"
click. `.github/workflows/release.yml` builds `klew-cli` for Windows, Linux
and macOS the moment that tag lands on GitHub, and attaches all three
binaries to a GitHub Release named after the tag, automatically, via
`softprops/action-gh-release`.

This means the tag push is **irreversible in effect** even though the tag
itself can be deleted afterward: for however long it's up, anyone can
download that release. Treat pushing a `v*` tag with the same weight as
publishing something, because it is one.

---

## Two version numbers that are not the same thing

Easy to conflate, and conflating them has caused real confusion in this
project before.

| | Lives in | Means | Bump rule |
|---|---|---|---|
| **Release version** | `Cargo.toml`'s `[workspace.package].version`, matched by the tag `vX.Y.Z` | What build of the `klew` binary this is | This document |
| **`schema_version`** | `audit.json`, defined in `klew-model` | What shape `audit.json` is in | `CONSTRAINTS.md` C9 / `docs/DECISIONS.md` — a breaking change needs its own decision entry (`CLAUDE.md` hard rule 8) |

A release can ship with an unchanged `schema_version` (bug fixes, new rules,
CLI polish) or bump both at once (a breaking `audit.json` change always ships
*in* a release, obviously — but not every release changes the schema). They
are independent counters. Do not bump one because you bumped the other.

---

## Versioning the release itself

Pre-1.0, following semver's own pre-1.0 caveat with a house rule that keeps
it meaningful rather than arbitrary:

- **Patch** (`0.1.0` → `0.1.1`) — bug fixes only, no behavior change a user
  would notice.
- **Minor** (`0.1.0` → `0.2.0`) — anything else worth shipping: new rules,
  CLI flags, output changes, dependency bumps.
- **`1.0.0`** is not the next number after a string of minors. It is reserved
  for the moment `ROADMAP.md`'s Phase 8 gate is actually met — all four
  criteria, not just "the code compiles":
  - Klew has been run against a genuine study and produced a report you'd
    show a colleague without apologizing for it
  - **Someone other than the maintainer has run it successfully with no
    help** — this is not a code checklist item, it needs an actual other
    person, and it is usually the last box checked
  - It surfaced at least one real thing about that project that wasn't
    already known
  - Zero crashes across every fixture and every real project tested

  Tagging `v1.0.0` before that gate is met makes the version number a lie
  about how finished the tool is. Ship `0.x.0` releases in the meantime —
  that's what they're for.

---

## Before tagging — the checklist

Every item, every time, no exceptions for a release that "should" be fine:

```bash
cargo clippy --workspace -- -D warnings
cargo fmt --check
cargo test --workspace
cargo tree --workspace --target all | grep -iE "reqwest|hyper|ureq|tokio" || echo "network clean"
cargo audit
./scripts/shipped-crates.sh
git status                      # must be clean
git rev-parse --abbrev-ref HEAD # must be main
git fetch origin && git log origin/main..HEAD  # must be empty — up to date
```

Also confirm `Cargo.toml`'s `[workspace.package].version` already equals the
version you're about to tag. The workflow does not read or check this for
you — a mismatched tag and `Cargo.toml` version is a release that lies about
its own number, and nothing catches that but this checklist.

---

## Cutting the release

1. Run the checklist above. Fix anything red before continuing.
2. If `Cargo.toml`'s version needs to change, change it (one field, workspace-wide) and commit that on its own:
   ```bash
   git commit -am "Bump to 0.2.0"
   git push origin main
   ```
3. Tag, annotated, message states what the release is:
   ```bash
   git tag -a v0.2.0 -m "klew v0.2.0"
   git push origin v0.2.0
   ```
4. Watch it build: `github.com/hrach-gevorgyan/klew/actions/workflows/release.yml`.
   Three platform jobs. All three must go green — a partial release (two
   platforms up, one silently failed) is worse than no release, because
   nothing about the Release page says a platform is missing.
5. Confirm the Release page (`github.com/hrach-gevorgyan/klew/releases/tag/vX.Y.Z`)
   shows all three binaries attached — `klew-windows.exe`, `klew-linux`,
   `klew-macos` — named by plain OS, not target triple, and a release body
   with per-platform run instructions. Both come from
   `.github/workflows/release.yml`; if either is missing, the workflow
   change didn't do what it was supposed to.
6. Download at least one binary and actually run it —
   `klew audit fixtures/projects/tuv001_study` — before calling the release
   done. A build succeeding in CI is not the same claim as the artifact
   working; this project's whole testing philosophy (`CLAUDE.md`) is that a
   thing is verified by running it for real, not by trusting the step before
   it succeeded.

---

## Dry-running the pipeline without tagging anything

The workflow also accepts `workflow_dispatch` — a manual run from the
Actions tab (`Run workflow`, branch `main`) that builds all three platforms
and uploads them as ordinary workflow artifacts, but tags nothing and
publishes no Release (`softprops/action-gh-release` only runs
`if: startsWith(github.ref, 'refs/tags/v')`). Use this whenever the pipeline
itself is in doubt — a workflow file change, a new target, an MSRV bump —
so the pipeline is proven before it's ever tied to something public.

---

## Rolling back a bad release

Mistakes here are visible, so fix them in the open rather than pretending
they didn't happen:

```bash
gh release delete vX.Y.Z --yes     # or: delete it from the Releases page
git push origin :refs/tags/vX.Y.Z  # remove the remote tag
git tag -d vX.Y.Z                  # remove it locally
```

**Never reuse a version number for different content.** If `v0.2.0` shipped
broken, the fix is `v0.2.1`, not a re-pushed `v0.2.0` — someone may already
have downloaded the first one, and a version number that can point at two
different binaries over time is exactly the kind of untraceable state this
project exists to argue against in the code it analyzes. Don't do it in the
release process either.

---

## For an AI agent reading this in a future session

- Running the checklist, drafting the tag command, and updating this
  document are all safe to do without asking.
- **Never run `git push origin vX.Y.Z` — or `git tag` followed by a push —
  without the user explicitly confirming that exact version number in that
  session.** A tag push publishes a public GitHub Release the moment it
  lands; there is no draft state and no undo that doesn't leave a trace.
  "Cut a release" is not confirmation of which number; ask.
- If the checklist fails on anything, stop and report it plainly. Do not
  fix a failing test by loosening the assertion to make the release
  checklist pass — that is exactly the failure mode `CLAUDE.md`'s testing
  section warns about, applied to a different kind of test.
