# CONSTRAINTS

These are not preferences. They derive from the environment Klew must run in, and violating any of them makes the tool undeployable for its intended users. Treat them as fixed inputs to every design decision.

---

## The environment

Clinical programming happens in locked-down conditions:

- **Citrix sessions** — shared, virtualized desktops with no local admin rights and no software installation
- **NDA-covered code** — study programs are client property; sending them anywhere is a contract breach
- **No GPU** — corporate desktops and Citrix hosts are CPU-only
- **Restricted or absent internet** — outbound connections blocked, monitored, or unavailable
- **IT security review** — anything new must pass a gate before it can be used
- **No version control in some shops** — SAS programs sitting on network drives, no git

Any design that assumes otherwise is designing for a user who doesn't exist.

---

## C1 — No network calls. Ever.

No HTTP clients, no telemetry, no analytics, no update checks, no crash reporting, no license servers, no model downloads at runtime.

**Enforcement:** networking crates (`reqwest`, `hyper`, `tokio` with net features, `ureq`) must not appear in any dependency tree. Audit transitive dependencies; if a useful crate pulls in networking, find another crate.

**Why it's absolute:** this is the single feature that makes the IT security conversation trivial. "It cannot phone home, here is the source" is a five-minute review. Anything else is a months-long review that may fail.

**No exceptions currently ship.** A loopback-only save server was built for a desktop app (D050, D051) and, with the app, torn back out (D052) — its own workflow made saving only work from inside a running Klew process, which was worse than the `file://` limit it existed to route around. Nothing in the shipped codebase binds a socket, listens, or connects anywhere. If a future desktop front end reaches for something like it again, the reasoning that made the old one defensible — loopback-only, token-gated, alive only for the life of the window, no outbound connection ever — is worth rereading in `DECISIONS.md`, but treat it as a cautionary precedent, not a template to copy.

---

## C2 — No installation, no admin rights

Ship a single self-contained binary. No installer, no runtime (no JVM, no Python, no Node), no system libraries beyond what a stock Windows/Linux desktop already has, no registry writes, no PATH modification, no service registration.

The user must be able to copy one file to their desktop and run it.

**Primary target: Windows x86_64**, since that is what Citrix serves. Linux and macOS builds for development and for shops that use them.

---

## C3 — No AI in the core

The Community codebase contains no LLM inference, no model loading, no AI-generated text in output. All analysis is parsing, graph traversal, and arithmetic.

**Why:** determinism is the product's credibility. A tool that tells a regulated industry "your lineage has a gap" must be able to prove it from the source, not assert it from a model. It also keeps the binary small, the runtime fast, and the security review simple.

If a proposed feature seems to require AI, it is out of scope for the core.

---

## C4 — Never panic

The parser will encounter: files that don't compile, half-finished edits, machine-generated code, mixed encodings, invalid UTF-8, missing `run;` statements, unbalanced quotes, nested comments, files that are actually binary, 50MB single-line files.

**Rules:**
- No `unwrap()`, `expect()`, or panicking indexing in any code path that touches user input
- Byte-oriented handling with explicit encoding fallback (Latin-1 is common in legacy SAS)
- Recursion depth limits — deeply nested macros must not blow the stack
- On any parse failure: record a diagnostic, skip to the next statement boundary, continue
- The tool must produce a partial report rather than no report

A crash on a customer's codebase is unrecoverable reputationally: they cannot send you the file that caused it.

---

## C5 — Every assertion is traceable

Every entity, edge, and finding carries a `SourceSpan` (file, line, column). A finding without a location is a bug, not a minor omission.

**Why:** in a regulated context, "trust me" is not an acceptable output. A reviewer must be able to open the file, go to the line, and verify.

---

## C6 — Honest uncertainty

SAS's macro layer means many references cannot be resolved statically. Klew never guesses to appear more capable.

Every reference is marked with its resolution level. Unresolvable references are reported as findings, not hidden. An audit that says "these twelve dataset references could not be verified" is more useful and more honest than one that silently omits them.

---

## C7 — Nothing leaves the machine

Reports are written to local disk. No upload, no sync, no cloud rendering, no external CDN or font in the HTML output — the report must render fully offline from a `file://` path.

Provide a `--no-snippets` mode that omits source text from findings, for cases where the report itself must travel under looser controls than the code it describes.

---

## C8 — Degrade gracefully

Optional inputs must be genuinely optional:
- No git repository → skip staleness/authorship metrics, don't fail
- No config file → documented defaults
- Unreadable file → diagnostic, continue with the rest
- Unknown PROC → record its name, extract nothing, don't error

---

## C9 — The JSON output is a versioned contract

`audit.json` is consumed by the HTML viewer, by future tooling, and by anything users build. It carries a `schema_version`. Breaking changes require a version bump and a `DECISIONS.md` entry.

Design it as a public API from the first commit, because that is what it is.

---

## Consequences to accept

These constraints have costs. Accept them deliberately rather than eroding them later:

- No usage analytics — you will not know how people use Klew except by asking them
- No automatic updates — users re-download manually
- No cloud dashboard — the multi-user story is on-premises only
- Larger binary — everything is statically linked
- Harder debugging — you cannot collect crash reports; the fuzzing and test discipline has to compensate
