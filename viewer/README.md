# viewer

The report's stylesheet and script, inlined into `audit.html` by `klew-report`
at build time via `include_str!`.

**No build step, no framework, no npm.** `ARCHITECTURE.md` originally named
Svelte and D3; this is plain CSS and plain JavaScript instead, decided
deliberately. A repo whose selling point is "here is the source, it cannot
phone home" should not need a dependency tree and a bundler to produce its own
report, and a contributor should need only `cargo`. The cost is that layout is
hand-written rather than borrowed.

## The pipeline is drawn in columns

Data moves one way — collected, SDTM, ADaM, results — so the diagram has one
column per stage and the position says the stage. A few barycentre sweeps order
each column to reduce crossing lines. It is inline SVG written by hand, because
the report must open with the network off.

## What the viewer refuses to do

It checks `schema_version` and shows a refusal instead of rendering a major
version it does not understand. A report that looks right and is not is worse
than one that declines to draw.

## Verifying a change

```bash
cargo run -p klew-cli -- audit fixtures/projects/tuv001_study \
  --logs fixtures/projects/tuv001_study/output/logs --output-dir klew-report
node viewer/smoke.mjs klew-report/audit.json
```

`smoke.mjs` renders every menu under a stub DOM and fails on anything that
throws, links to the wrong code, or contradicts the data. It needs Node and
nothing else. Run it on `clean_study` and `broken_study` too; they exercise the
empty and degraded paths.

**Then open the report and look at it.** The harness cannot see overlapping text
or a column that is cut off, and those have shipped before.
