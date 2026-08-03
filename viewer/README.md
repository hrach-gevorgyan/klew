# viewer

The report's stylesheet and script, inlined into `audit.html` by `klew-report`
at build time via `include_str!`.

**No build step, no framework, no npm.** `ARCHITECTURE.md` originally named
Svelte and D3; this is plain CSS and plain JavaScript instead, decided
deliberately. A repo whose selling point is "here is the source, it cannot
phone home" should not need a dependency tree and a bundler to produce its own
report, and a contributor should need only `cargo`. The cost is that layout is
hand-written rather than borrowed.

## The graph is layered, not force-directed

Lineage has a direction — raw feeds SDTM feeds ADaM feeds output — and a force
simulation throws that away, which is what makes those pictures unreadable at
any real size. Layers come from longest-path depth, then one barycentre sweep
orders nodes within each layer to cut crossings. On `messy_study` that is 81
nodes in 6 layers rather than a hairball.

Cycles are handled by stopping the depth recursion when it revisits a node:
circular dependencies are real, and `RISK003` reports them separately.

## What the viewer refuses to do

It checks `schema_version` and shows a refusal instead of rendering a major
version it does not understand. A report that looks right and is not is worse
than one that declines to draw.

## Verifying a change

There is no test runner for the JavaScript. After editing:

```
node --check viewer/app.js
cargo test -p klew-report
cargo run -p klew-cli --bin klew -- audit fixtures/projects/messy_study --output-dir /tmp/r
```

then open `/tmp/r/audit.html` from disk with the network off, and check the
four tabs render, the filters work, and the lineage graph draws.
