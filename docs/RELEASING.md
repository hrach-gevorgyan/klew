# RELEASING

How a version of Klew gets from this repository to somebody else's machine.

> Klew is a draft. Nothing is released yet.

---

## In one sentence

Pushing a tag `vX.Y.Z` runs every check, builds Klew for Windows, Linux and
macOS, tries each built file on the sample study, and prepares a **draft**
release. **Nothing is public until you open the draft on GitHub and press
Publish.**

## Two version numbers

| | Lives in | Means |
|---|---|---|
| **Release version** | `Cargo.toml`, and the tag `vX.Y.Z` | Which build of `klew` this is |
| **`schema_version`** | `audit.json`, set in `klew-model` | What shape the JSON has. Changing it needs a `DECISIONS.md` entry |

They move separately.

## Choosing the number

- **Patch** (`0.2.0` → `0.2.1`): fixes only.
- **Minor** (`0.2.0` → `0.3.0`): anything else.
- **`1.0.0`** waits for everything under "Before 1.0" in [ROADMAP.md](ROADMAP.md).

`0.1.0` was used for a private build, so the first public release is `0.2.0`.
Never use a number twice.

## Releasing

1. In `CHANGELOG.md`, rename `## Unreleased` to `## 0.2.0`. That text becomes the
   release notes, so write it for users.
2. Set the same version in `Cargo.toml`, and run `cargo build` so `Cargo.lock`
   follows.
3. Check that they agree, commit and push:
   ```bash
   node scripts/release.mjs check v0.2.0
   git commit -am "Release 0.2.0"
   git push origin main
   ```
4. Wait for CI to pass on `main`, then tag:
   ```bash
   git tag -a v0.2.0 -m "Klew 0.2.0"
   git push origin v0.2.0
   ```
5. When the Release workflow finishes, open the draft on the Releases page.
   Download at least the Windows file and run it on a study. A green build is not
   the same claim as a working download.
6. Press **Publish**.

The draft holds one archive per system, each with the license, the README and the
notices of the libraries inside, plus `SHA256SUMS.txt`.

## When something goes wrong

- **A check failed before the draft:** fix it, delete the tag
  (`git push origin :refs/tags/v0.2.0`, `git tag -d v0.2.0`), and tag again.
- **The draft is wrong:** delete the draft and the tag, and start again. Nobody
  has seen it.
- **It is already published:** leave it, and release the next patch version. Two
  different files must never share a version number.

## The workflows

| Workflow | Runs | Does |
|---|---|---|
| `ci.yml` | Every push to `main` and every pull request | Format, clippy, tests, the networking ban, every report screen, and the oldest supported Rust |
| `audit.yml` | Mondays, and when a lockfile changes | Known security advisories in dependencies |
| `codeql.yml` | Changes to code, and Mondays | GitHub's own code scanning. Public repositories only |
| `fuzz.yml` | Every night | Ten minutes of random input against the lexer and the parser |
| `release.yml` | A `vX.Y.Z` tag, or by hand to rehearse | The above, then a draft release |
| Dependabot | Monthly | One grouped pull request for updates |

To rehearse a release without a tag: **Actions → Release → Run workflow**. It
builds and tests all three systems and stops before the draft.

## For an AI agent reading this

Preparing a release is fine. **Never push a tag or publish a draft unless the
user has confirmed that exact version number in that session.**
