/* Klew report viewer.
 *
 * One run, one report. There is no history, no comparison and no changelog —
 * you run Klew, you read this, you fix things, you run it again.
 *
 * Five views, because a menu longer than five is a menu people scan instead
 * of read:
 *
 *   Overview   should I worry, and about what
 *   Pipeline   inputs -> SDTM -> ADaM -> outputs, and what breaks the chain
 *   Code       the macros, formats and programs the study is built from
 *   Issues     everything the checks found
 *   Impact     what has to be re-run if X changes
 *
 * Plain ES5-era JavaScript on purpose: no build step, no framework, no
 * dependency. The whole thing is inlined into a single HTML file that has to
 * open from a network-isolated machine six months from now.
 */
(function () {
  "use strict";

  var DATA = window.KLEW_DATA || {};

  /* The schema this viewer was written against. A report from a future Klew
   * may have moved a field or changed what one means, and a viewer that
   * quietly renders it anyway produces a document that looks authoritative
   * and is wrong — the one outcome this project treats as worse than an
   * error. Bump only alongside a DECISIONS.md entry. */
  var SUPPORTED_MAJOR = 0;

  function schemaMajor() {
    return parseInt(String(DATA.schema_version || "0").split(".")[0], 10) || 0;
  }

  // ------------------------------------------------------------------ dom

  function el(tag, attrs, children) {
    var node = document.createElement(tag);
    if (attrs) {
      Object.keys(attrs).forEach(function (key) {
        if (key === "class") node.className = attrs[key];
        else if (key === "text") node.textContent = attrs[key];
        else node.setAttribute(key, attrs[key]);
      });
    }
    (children || []).forEach(function (child) {
      if (child) node.appendChild(child);
    });
    return node;
  }

  function frag(children) {
    var host = el("div");
    (children || []).forEach(function (c) { if (c) host.appendChild(c); });
    return host;
  }

  /* A table from a header row and an array of cell arrays. Cells may be
   * strings or nodes; a string starting with the private marker is rendered
   * right-aligned as a number. */
  function table(headers, rows) {
    var head = el("thead", {}, [
      el(
        "tr",
        {},
        headers.map(function (h) {
          return el("th", { text: h });
        })
      ),
    ]);
    var body = el("tbody");
    rows.forEach(function (cells) {
      body.appendChild(
        el(
          "tr",
          {},
          cells.map(function (cell) {
            if (cell && cell.nodeType) return el("td", {}, [cell]);
            return el("td", { text: cell === null || cell === undefined ? "" : String(cell) });
          })
        )
      );
    });
    return el("table", {}, [head, body]);
  }

  /* A two-column list with no header. For label/value pairs, where a header
   * row would be two empty cells above a rule. */
  function plainRows(rows) {
    var body = el("tbody");
    rows.forEach(function (cells) {
      body.appendChild(
        el("tr", {}, cells.map(function (cell) {
          if (cell && cell.nodeType) return el("td", {}, [cell]);
          return el("td", { text: String(cell) });
        }))
      );
    });
    return el("table", {}, [body]);
  }

  function plural(n, one, many) {
    return n + " " + (n === 1 ? one : many || one + "s");
  }

  // --------------------------------------------------------------- lookups

  var byId = {};
  (DATA.entities || []).forEach(function (e) { byId[e.id] = e; });

  var fileById = {};
  (DATA.files || []).forEach(function (f) { fileById[f.id] = f.path; });

  function where(span) {
    if (!span) return "";
    return (fileById[span.file] || "?") + ":" + span.line_start;
  }

  function verified(resolution) {
    var kind = resolution && resolution.kind;
    return kind === "Literal" || kind === "ResolvedMacroVar";
  }

  function baseName(path) {
    var parts = String(path).split("/");
    return parts[parts.length - 1];
  }

  /* The name to show, as opposed to the one used for matching.
   *
   * `name` is normalised and uppercased so `Work.ADSL` and `work.adsl` are one
   * node. Right for the graph, wrong on a page — nobody writes
   * `PROGRAMS/01_SDTM_DM.SAS`. Paths come back as typed; dataset names stay
   * normalised, because `ADAM.ADSL` is how a dataset is written in a spec. */
  function label(entity) {
    if (!entity) return "?";
    if (entity.kind === "Program") return baseName(entity.raw_name || entity.name);
    if (entity.kind === "ExternalFile") return entity.raw_name || entity.name;
    if (entity.kind === "Output") return entity.name;
    return verified(entity.resolution) ? entity.name : entity.raw_name;
  }

  function entitiesOf(kind) {
    return (DATA.entities || []).filter(function (e) { return e.kind === kind; });
  }

  /* Datasets a person would count: no `WORK` scratch, and none of the
   * placeholders Klew invents for a reference it could not follow. */
  function realDatasets() {
    return entitiesOf("Dataset").filter(function (e) {
      return !e.is_synthetic && String(e.name).indexOf("WORK.") !== 0;
    });
  }

  function inLibrary(prefix) {
    return realDatasets().filter(function (e) {
      return String(e.name).indexOf(prefix + ".") === 0;
    });
  }

  var edgesFrom = {};
  var edgesTo = {};
  (DATA.edges || []).forEach(function (e) {
    (edgesFrom[e.from] || (edgesFrom[e.from] = [])).push(e);
    (edgesTo[e.to] || (edgesTo[e.to] = [])).push(e);
  });

  function writersOf(id) {
    return (edgesTo[id] || [])
      .filter(function (e) { return e.kind === "Writes"; })
      .map(function (e) { return byId[e.from]; })
      .filter(Boolean);
  }

  // Findings, split once. Everything below reads from these.
  var FINDINGS = DATA.findings || [];
  var PROBLEMS = FINDINGS.filter(function (f) {
    return f.kind !== "Limitation" && f.status !== "Accepted";
  });
  var LIMITS = FINDINGS.filter(function (f) { return f.kind === "Limitation"; });

  // ---------------------------------------------------------------- charts

  var SEVERITIES = ["Critical", "High", "Medium", "Low", "Info"];
  var SEV_STEP = { Critical: 5, High: 4, Medium: 3, Low: 2, Info: 1 };

  function severityDot(severity) {
    var dot = el("span", { class: "dot" });
    dot.style.background = "var(--sev-" + (SEV_STEP[severity] || 1) + ")";
    return dot;
  }

  /* A ratio and its denominator. The fraction is spelled out beneath, so the
   * bar re-states a number that is already legible rather than being the only
   * way to read it. */
  function meter(name, of, ratio) {
    if (ratio === null) {
      // Nothing measured draws no track: an empty bar reads as zero percent,
      // and "no logs were given" is not "every log failed".
      return el("div", { class: "meter" }, [
        el("b", { text: name }),
        el("span", { class: "pct dim", text: "—" }),
        el("span", { class: "of", text: of }),
      ]);
    }
    var pct = Math.round(ratio * 100);
    var fill = el("span", { class: "fill" + (ratio < 0.5 ? " low" : "") });
    fill.style.width = pct + "%";
    return el("div", { class: "meter" }, [
      el("b", { text: name }),
      el("span", { class: "pct", text: pct + "%" }),
      el("span", { class: "track" }, [fill]),
      el("span", { class: "of", text: of }),
    ]);
  }

  /* Magnitude, one hue, largest first. `rows` is [label, value]. */
  function bars(rows) {
    var max = rows.reduce(function (m, r) { return Math.max(m, r[1]); }, 0) || 1;
    return el(
      "div",
      { class: "bars" },
      rows.map(function (row) {
        var fill = el("span", { class: "fill" });
        fill.style.width = Math.max(1, Math.round((row[1] / max) * 100)) + "%";
        return el("div", { class: "bar" }, [
          el("span", { class: "lab", text: row[0] }),
          el("span", { class: "track" }, [fill]),
          el("span", { class: "val", text: String(row[1]) }),
        ]);
      })
    );
  }

  function severityStrip(findings) {
    var counts = {};
    findings.forEach(function (f) { counts[f.severity] = (counts[f.severity] || 0) + 1; });
    var present = SEVERITIES.filter(function (s) { return counts[s]; });
    if (!present.length) return null;

    var total = present.reduce(function (n, s) { return n + counts[s]; }, 0);
    var strip = el("div", { class: "strip" });
    var key = el("div", { class: "strip-key" });

    present.forEach(function (severity) {
      var seg = el("span", {});
      seg.style.width = (counts[severity] / total) * 100 + "%";
      seg.style.background = "var(--sev-" + SEV_STEP[severity] + ")";
      strip.appendChild(seg);

      var swatch = el("i", {});
      swatch.style.background = "var(--sev-" + SEV_STEP[severity] + ")";
      key.appendChild(el("span", {}, [swatch, el("span", { text: severity + " " + counts[severity] })]));
    });

    return frag([strip, key]);
  }

  // -------------------------------------------------------------- verdict

  var REASON = {
    RuntimeMacroVariable: "the source dataset name is built while the job runs",
    UnknownMacroVariable: "the source dataset name comes from a macro variable Klew never sees set",
    CallSymput: "the source dataset name is set by CALL SYMPUT while the job runs",
    SysfuncComputed: "the source dataset name is computed by %sysfunc",
    ConditionalAssignment: "the source dataset name depends on which branch runs",
    PartiallyResolved: "part of the file name is assembled while the job runs",
  };

  function breakCause(deliverable) {
    var r = deliverable.worst_resolution || {};
    return REASON[r.reason || r.kind] || "a name on the chain could not be followed";
  }

  /* Every sentence is a template over a number already in audit.json. No
   * prose is generated, and a claim is only made where the data supports it:
   * "far beyond the rest" appears when the top program genuinely is, not when
   * it merely sorts first. */
  function verdict() {
    var lines = [];
    var m = DATA.metrics || {};

    if (typeof m.resolution_coverage === "number") {
      lines.push("Klew verified " + Math.round(m.resolution_coverage * 100) + "% of dataset references.");
    }

    var shipped = DATA.deliverables || [];
    var traced = shipped.filter(function (d) { return d.traceable; });
    if (shipped.length) {
      lines.push(
        traced.length + " of " + plural(shipped.length, "thing") + " this study produces " +
        (shipped.length === 1 ? "traces" : "trace") + " cleanly to raw data."
      );
      var byCause = {};
      shipped.filter(function (d) { return !d.traceable; }).forEach(function (d) {
        var cause = breakCause(d);
        (byCause[cause] || (byCause[cause] = [])).push(label(byId[d.output]));
      });
      Object.keys(byCause).sort().forEach(function (cause) {
        var names = byCause[cause].sort();
        lines.push(
          (names.length === 1 ? names[0] + " does not" : names.join(", ") + " do not") +
          " — " + cause + "."
        );
      });
    }

    var host = el("div", { class: "verdict" });
    lines.forEach(function (line) { host.appendChild(el("p", { text: line })); });

    var urgent = [];
    var programs = entitiesOf("Program")
      .filter(function (e) { return e.metrics; })
      .sort(function (a, b) { return b.metrics.risk.total - a.metrics.risk.total; });
    if (programs.length > 1 && programs[0].metrics.risk.total > programs[1].metrics.risk.total * 1.4) {
      var top = programs[0];
      urgent.push(
        label(top) + " (" + plural(top.metrics.loc, "line") + ", complexity " +
        top.metrics.cyclomatic_complexity + ", " + plural(top.metrics.fan_in, "dependent") +
        ") is far beyond the rest of this codebase"
      );
    }
    var unchecked = (DATA.qc_coverage || []).filter(function (c) { return !c.qc_programs.length; });
    if (unchecked.length) {
      urgent.push(plural(unchecked.length, "analysis dataset") + " have no independent check");
    }
    if (urgent.length) {
      host.appendChild(el("p", { class: "urgent", text: "Most urgent: " + urgent.join(", and ") + "." }));
    }

    return host;
  }

  // ------------------------------------------------------------- overview

  function qcdOutputs() {
    var qc = {};
    entitiesOf("Program").forEach(function (e) { if (e.role === "QC") qc[e.id] = true; });
    return (DATA.deliverables || []).filter(function (d) {
      var e = byId[d.output];
      return e && e.kind === "Output" && (d.programs || []).some(function (p) { return qc[p]; });
    }).length;
  }

  function health() {
    var rows = [];
    var shipped = DATA.deliverables || [];
    if (shipped.length) {
      var traced = shipped.filter(function (d) { return d.traceable; }).length;
      rows.push(["Traceability", traced + " of " + shipped.length + " outputs trace to source data", traced / shipped.length]);
    }
    var qc = DATA.qc_coverage || [];
    if (qc.length) {
      var ok = qc.filter(function (c) { return c.qc_programs.length; }).length;
      rows.push(["Dataset QC", ok + " of " + qc.length + " analysis datasets validated", ok / qc.length]);
    }
    var outs = shipped.filter(function (d) {
      var e = byId[d.output];
      return e && e.kind === "Output";
    });
    if (outs.length) {
      rows.push(["Output QC", qcdOutputs() + " of " + outs.length + " outputs validated", qcdOutputs() / outs.length]);
    }
    var checks = (DATA.checks || []).filter(function (c) { return c.ran; });
    if (checks.length) {
      var passed = checks.filter(function (c) { return c.instances === 0; }).length;
      rows.push(["Practices", passed + " of " + checks.length + " checks passed", passed / checks.length]);
    }
    // Logs are optional input. Given none, the row says so and draws no
    // track — an empty bar reads as zero percent, and "not measured" is not
    // "everything failed".
    var logs = DATA.logs || [];
    if (logs.length) {
      var clean = logs.filter(function (l) { return !l.unreadable && !l.errors && !l.warnings; }).length;
      rows.push(["Logs", clean + " of " + logs.length + " run logs are clean", clean / logs.length]);
    } else {
      rows.push(["Logs", "no .log files were given to Klew", null]);
    }
    return rows;
  }

  /* The dashboard.
   *
   * Everything here is laid out across the width rather than stacked, because
   * a page of full-width rows reads as a list and the question this view
   * answers is not a list — it is "should I worry, and about what".
   *
   * Scale carries the hierarchy: the two numbers that decide the answer are
   * set large, the supporting fractions are small, and nothing is decorated
   * to make it look important. */
  function viewOverview(root) {
    root.appendChild(heroRow());

    root.appendChild(el("h3", { text: "Health" }));
    root.appendChild(
      el(
        "div",
        { class: "health" },
        health().map(function (r) { return meter(r[0], r[1], r[2]); })
      )
    );

    var problems = PROBLEMS.slice().sort(function (a, b) {
      return SEV_STEP[b.severity] - SEV_STEP[a.severity];
    });
    if (problems.length) {
      root.appendChild(el("h3", { text: "Worth doing first" }));
      root.appendChild(topFindings(problems.slice(0, 4)));
    }

    root.appendChild(el("h3", { text: "What the checks found" }));
    root.appendChild(foundRow());

    root.appendChild(el("h3", { text: "This study" }));
    root.appendChild(kpiRow());
  }

  /* The two figures that answer the question, side by side and large. */
  function heroRow() {
    var shipped = DATA.deliverables || [];
    var traced = shipped.filter(function (d) { return d.traceable; }).length;
    var serious = PROBLEMS.filter(function (f) {
      return f.severity === "Critical" || f.severity === "High";
    });

    var host = el("div", { class: "hero" });

    host.appendChild(
      el("div", { class: "hero-cell" }, [
        // Ink unless it is actually bad. Colouring "6 of 7" red because it
        // is not 7 of 7 overstates the news; the line naming what broke is
        // where the warning belongs.
        el("div", {
          class: "hero-n" + (traced === shipped.length ? " goodish" : ""),
          text: traced + " of " + shipped.length,
        }),
        el("div", { class: "hero-what", text: "things this study produces trace cleanly to raw data" }),
        el("div", {
          class: "hero-sub" + (traced < shipped.length ? " warnish" : ""),
          text: brokenLine(shipped),
        }),
      ])
    );

    host.appendChild(
      el("div", { class: "hero-cell" }, [
        el("div", {
          class: "hero-n" + (serious.length ? " warnish" : " goodish"),
          text: String(serious.length),
        }),
        el("div", {
          class: "hero-what",
          text: serious.length === 1 ? "serious problem" : "serious problems",
        }),
        el("div", {
          class: "hero-sub",
          text: serious.length
            ? serious[0].rule + " — " + serious[0].title
            : "nothing at Critical or High",
        }),
      ])
    );

    var m = DATA.metrics || {};
    host.appendChild(
      el("div", { class: "hero-cell" }, [
        el("div", {
          class: "hero-n",
          text: Math.round((m.resolution_coverage || 0) * 100) + "%",
        }),
        el("div", { class: "hero-what", text: "of dataset references Klew could verify" }),
        el("div", {
          class: "hero-sub",
          text: plural(LIMITS.length, "limit") + " on what it could see",
        }),
      ])
    );

    return host;
  }

  function brokenLine(shipped) {
    var broken = shipped.filter(function (d) { return !d.traceable; });
    if (!broken.length) return "every chain resolved end to end";
    return broken
      .map(function (d) { return label(byId[d.output]); })
      .sort()
      .join(", ") + " does not";
  }

  /* The severity split, as a strip with its counts beside it rather than
   * beneath. Colour repeats what each word already says. */
  function foundRow() {
    var host = el("div", { class: "found" });
    var strip = severityStrip(PROBLEMS);
    host.appendChild(strip || el("p", { class: "state ok-strong", text: "Nothing was found." }));

    var ran = (DATA.checks || []).filter(function (c) { return c.ran; });
    var clear = ran.filter(function (c) { return c.instances === 0; }).length;
    host.appendChild(
      el("p", { class: "note" }, [
        el("b", { class: "ok-strong", text: clear + " of " + ran.length + " checks passed" }),
        el("span", { text: "  ·  " + plural(LIMITS.length, "thing") + " Klew could not follow" }),
      ])
    );
    return host;
  }

  /* What the study is made of, as tiles. A five-row two-column table was
   * accurate and looked like a receipt. */
  function kpiRow() {
    var m = DATA.metrics || {};
    var libs = entitiesOf("Program").filter(function (e) { return e.role === "MacroLibrary"; }).length;

    var tiles = [
      [m.program_count || 0, "programs", plural(m.total_loc || 0, "line")],
      [m.macro_count || 0, "macros", "in " + plural(libs, "file")],
      [m.permanent_dataset_count || 0, "datasets", m.work_dataset_count + " more in WORK"],
      [entitiesOf("Output").length, "outputs", "tables, listings, transfers"],
      [entitiesOf("Format").length, "formats", "defined here"],
      [entitiesOf("Library").length, "libraries", "assigned by libname"],
    ];

    return el(
      "div",
      { class: "kpis" },
      tiles.map(function (t) {
        return el("div", { class: "kpi" }, [
          el("div", { class: "kpi-n", text: String(t[0]) }),
          el("div", { class: "kpi-what", text: t[1] }),
          el("div", { class: "kpi-sub", text: t[2] }),
        ]);
      })
    );
  }

  /* The handful worth opening first, each one a link into its own detail. */
  function topFindings(list) {
    var host = el("div", { class: "top-findings" });
    list.forEach(function (f) {
      var row = el("div", { class: "top-find" }, [
        el("div", { class: "top-sev" }, [
          severityDot(f.severity),
          el("span", { class: "sev-word", text: f.severity.toLowerCase() }),
        ]),
        el("div", {}, [
          el("div", { class: "top-title", text: f.title }),
          el("div", { class: "top-fix", text: f.remedy || f.detail }),
        ]),
        el("div", { class: "top-rule", text: f.rule }),
      ]);
      host.appendChild(row);
    });
    return host;
  }

  // -------------------------------------------------------------- pipeline

  /* The four stages a clinical study moves through. Klew reports them in this
   * order because it is the order the industry thinks in, and because a flat
   * lineage table makes a reader do the grouping in their head every time. */
  var STAGES = [
    { key: "inputs", label: "Inputs" },
    { key: "SDTM", label: "SDTM" },
    { key: "ADAM", label: "ADaM" },
    { key: "outputs", label: "Outputs" },
  ];

  function studyInputs() {
    var written = {};
    (DATA.edges || []).forEach(function (e) { if (e.kind === "Writes") written[e.to] = true; });
    return realDatasets().filter(function (e) {
      return !written[e.id] && verified(e.resolution);
    });
  }

  function stageMembers(key) {
    if (key === "inputs") return studyInputs();
    if (key === "outputs") return entitiesOf("Output");
    return inLibrary(key);
  }

  // ------------------------------------------------------- dependency graph

  function svg(tag, attrs) {
    var node = document.createElementNS("http://www.w3.org/2000/svg", tag);
    Object.keys(attrs || {}).forEach(function (k) { node.setAttribute(k, attrs[k]); });
    return node;
  }

  /* Which stage a dataset belongs to. Position in the diagram *is* the stage,
   * so nothing needs to be colour-coded to say so. */
  function stageOf(entity) {
    if (!entity) return -1;
    if (entity.kind === "Output") return 3;
    var name = String(entity.name);
    if (name.indexOf("ADAM.") === 0) return 2;
    if (name.indexOf("SDTM.") === 0) return 1;
    var written = (edgesTo[entity.id] || []).some(function (e) { return e.kind === "Writes"; });
    return written ? -1 : 0;
  }

  /* Dataset-to-dataset dependencies, with the program as the transformation.
   *
   * Everything a program reads is linked to everything it writes. That is the
   * right granularity: the WORK datasets in between are how one milestone
   * becomes the next, not steps anyone traces. */
  function dependencyEdges() {
    var links = {};
    entitiesOf("Program").forEach(function (program) {
      var reads = [], writes = [];
      (edgesFrom[program.id] || []).forEach(function (e) {
        var target = byId[e.to];
        if (!target || target.is_synthetic) return;
        if (target.kind !== "Dataset" && target.kind !== "Output") return;
        if (target.kind === "Dataset" && String(target.name).indexOf("WORK.") === 0) return;
        if (e.kind === "Reads") reads.push(target);
        if (e.kind === "Writes") writes.push(target);
      });
      reads.forEach(function (from) {
        writes.forEach(function (to) {
          if (from.id === to.id) return;
          var key = from.id + ">" + to.id;
          if (!links[key]) links[key] = { from: from, to: to, via: program, broken: false };
          if (!verified(from.resolution) || !verified(to.resolution)) links[key].broken = true;
        });
      });
    });
    return Object.keys(links).map(function (k) { return links[k]; });
  }

  /* The pipeline as a layered graph.
   *
   * Columns are stages, so left-to-right is the direction data moves and no
   * colour is needed to say which stage a node is in. Only a link Klew could
   * not verify is drawn differently — dashed and in the warn ink — because
   * that is the one distinction a reader has to act on. */
  /* Dims everything not touching the given id. Passing null clears it. */
  function highlight(root, id) {
    var links = root.querySelectorAll(".g-link");
    var groups = root.querySelectorAll(".g-group");
    var lit = {};

    for (var i = 0; i < links.length; i += 1) {
      var link = links[i];
      var from = link.getAttribute("data-from");
      var to = link.getAttribute("data-to");
      var touches = id !== null && (from === String(id) || to === String(id));
      var base = (link.getAttribute("class") || "").replace(/ (lit|dim)/g, "");
      link.setAttribute("class", base + (id === null ? "" : touches ? " lit" : " dim"));
      if (touches) {
        lit[from] = true;
        lit[to] = true;
      }
    }

    for (var j = 0; j < groups.length; j += 1) {
      var group = groups[j];
      var own = group.getAttribute("data-id");
      group.setAttribute("class", "g-group" + (id === null ? "" : lit[own] ? " lit" : " dim"));
    }
  }

  function dependencyGraph() {
    var links = dependencyEdges();
    var columns = [[], [], [], []];

    var placed = {};
    function place(entity) {
      if (!entity || placed[entity.id]) return;
      var stage = stageOf(entity);
      if (stage < 0) return;
      placed[entity.id] = true;
      columns[stage].push(entity);
    }
    STAGES.forEach(function (stage, index) {
      stageMembers(stage.key).forEach(function (e) {
        if (stageOf(e) === index) place(e);
      });
    });
    links.forEach(function (l) { place(l.from); place(l.to); });

    columns.forEach(function (col) {
      col.sort(function (a, b) { return label(a).localeCompare(label(b)); });
    });

    /* Order each column so its links cross as little as possible.
     *
     * Alphabetical order looks tidy and draws badly: RAW.VITALS at the bottom
     * of the inputs feeding SDTM.VS at the bottom of the next column is one
     * clean line, but sorted alphabetically they end up at opposite ends and
     * the line sweeps across every other edge.
     *
     * This is the barycentre heuristic from Sugiyama layering: repeatedly put
     * each node at the average height of the things it connects to, sweeping
     * forwards then backwards. Four passes is well past the point where the
     * ordering stops changing on a graph this size. */
    function order(byRow) {
      var mean = {};
      columns.forEach(function (col, ci) {
        col.forEach(function (entity, ri) { mean[entity.id] = ri; });
        void ci;
      });

      function sweep(indices) {
        indices.forEach(function (ci) {
          var scores = {};
          columns[ci].forEach(function (entity, ri) {
            var neighbours = links
              .filter(function (l) {
                return byRow
                  ? l.to.id === entity.id && at2(l.from) === ci - 1
                  : l.from.id === entity.id && at2(l.to) === ci + 1;
              })
              .map(function (l) { return mean[byRow ? l.from.id : l.to.id]; })
              .filter(function (v) { return v !== undefined; });
            scores[entity.id] = neighbours.length
              ? neighbours.reduce(function (a, b) { return a + b; }, 0) / neighbours.length
              : ri;
          });
          columns[ci].sort(function (a, b) { return scores[a.id] - scores[b.id]; });
          columns[ci].forEach(function (entity, ri) { mean[entity.id] = ri; });
        });
      }

      function at2(entity) {
        for (var i = 0; i < columns.length; i += 1) {
          if (columns[i].indexOf(entity) !== -1) return i;
        }
        return -1;
      }

      sweep(byRow ? [1, 2, 3] : [2, 1, 0]);
    }

    for (var pass = 0; pass < 4; pass += 1) {
      order(true);
      order(false);
    }

    var ROW_H = 26;
    var PAD_Y = 28;
    var GUTTER = 96;

    /* Column widths from the longest name actually in them, so links start
     * clear of the text instead of running through it. The old fixed 150px
     * put edges underneath `REF.ENDPOINT_CONTROL`. */
    var CHAR_W = 6.35;
    var widths = columns.map(function (col) {
      return col.reduce(function (m, e) {
        return Math.max(m, Math.min(label(e).length, 22) * CHAR_W);
      }, 40);
    });
    var lefts = [];
    var x = 0;
    widths.forEach(function (w, i) {
      lefts[i] = x;
      x += w + GUTTER;
    });

    var tallest = columns.reduce(function (m, c) { return Math.max(m, c.length); }, 0);
    var width = x - GUTTER + 8;
    var height = PAD_Y + tallest * ROW_H + 14;

    var at = {};
    columns.forEach(function (col, ci) {
      col.forEach(function (entity, ri) {
        at[entity.id] = {
          x: lefts[ci],
          right: lefts[ci] + widths[ci],
          y: PAD_Y + ri * ROW_H + 8,
          col: ci,
        };
      });
    });

    var root = svg("svg", {
      viewBox: "0 0 " + width + " " + height,
      width: "100%",
      role: "img",
      "aria-label": "Dependency graph from study inputs through SDTM and ADaM to outputs",
    });
    // No max width. The diagram is what this view is for, so it takes the
    // width it is given and the viewBox scales the labels up with it — pinning
    // it to its intrinsic size left it small on every screen worth using.
    root.style.overflow = "visible";

    STAGES.forEach(function (stage, index) {
      var head = svg("text", { x: lefts[index] || 0, y: 12, class: "g-head" });
      head.textContent = stage.label.toUpperCase();
      root.appendChild(head);
    });

    // Links first, so labels always sit above the lines.
    var lines = svg("g", {});
    links.forEach(function (link) {
      var a = at[link.from.id], b = at[link.to.id];
      if (!a || !b) return;
      // Anchored to the measured right edge of the column, so a link leaves
      // after the longest name in it rather than through the middle of one.
      var x1 = a.right + 5;
      var y1 = a.y - 3.5;
      var x2 = b.x - 5;
      var y2 = b.y - 3.5;
      var path;
      if (b.col === a.col) {
        // Same stage — ADSL feeding ADAE. Bowed out to the left so it does
        // not sit under the column it belongs to.
        path = "M" + (a.x - 5) + "," + y1 + " C" + (a.x - 26) + "," + y1 +
          " " + (a.x - 26) + "," + y2 + " " + (b.x - 5) + "," + y2;
      } else {
        var mid = (x1 + x2) / 2;
        path = "M" + x1 + "," + y1 + " C" + mid + "," + y1 + " " + mid + "," + y2 + " " + x2 + "," + y2;
      }
      lines.appendChild(
        svg("path", {
          d: path,
          class: "g-link" + (link.broken ? " broken" : ""),
          fill: "none",
          // Both ends, so hovering either can light this line.
          "data-from": String(link.from.id),
          "data-to": String(link.to.id),
        })
      );
    });
    root.appendChild(lines);

    columns.forEach(function (col) {
      col.forEach(function (entity) {
        var pos = at[entity.id];
        var group = svg("g", {});
        var text = svg("text", { x: pos.x, y: pos.y, class: "g-node" });
        var name = label(entity);
        text.textContent = name.length > 22 ? name.slice(0, 21) + "…" : name;
        if (!verified(entity.resolution)) text.setAttribute("class", "g-node broken");

        var title = svg("title", {});
        var feeds = links
          .filter(function (l) { return l.from.id === entity.id; })
          .map(function (l) { return label(l.to); });
        title.textContent =
          name + (feeds.length ? "\nfeeds " + feeds.join(", ") : "\nnothing downstream");

        /* Hovering a name lights its own lines and dims the rest. Without
         * this the picture answers "how tangled is this study" rather than
         * "where does this one thing go", which is the question people
         * actually arrive with. */
        group.setAttribute("class", "g-group");
        group.setAttribute("tabindex", "0");
        group.setAttribute("data-id", String(entity.id));
        group.addEventListener("mouseenter", function () { highlight(root, entity.id); });
        group.addEventListener("mouseleave", function () { highlight(root, null); });
        group.addEventListener("focus", function () { highlight(root, entity.id); });
        group.addEventListener("blur", function () { highlight(root, null); });
        group.addEventListener("click", function () { openDetail(entity.id); });

        group.appendChild(title);
        group.appendChild(text);
        root.appendChild(group);
      });
    });

    var host = el("div", { class: "graph" });
    host.appendChild(root);

    var broken = links.filter(function (l) { return l.broken; }).length;
    host.appendChild(
      el("p", {
        class: "note",
        text:
          plural(links.length, "dependency", "dependencies") + " between " +
          plural(Object.keys(at).length, "dataset") + ". " +
          (broken
            ? plural(broken, "link") + " dashed — Klew could not verify the name at one end."
            : "Every link resolved."),
      })
    );
    return host;
  }

  /* One stage: what each dataset here is built from, and whether Klew could
   * follow it. */
  function stageTable(library) {
    var rows = inLibrary(library)
      .sort(function (a, b) { return a.name.localeCompare(b.name); })
      .map(function (target) {
        var by = writersOf(target.id);
        var sources = {};
        by.forEach(function (program) {
          (edgesFrom[program.id] || []).forEach(function (e) {
            if (e.kind !== "Reads") return;
            var src = byId[e.to];
            if (!src || src.kind !== "Dataset" || src.is_synthetic) return;
            if (String(src.name).indexOf("WORK.") === 0 || src.id === target.id) return;
            sources[src.name] = true;
          });
        });
        var names = Object.keys(sources).sort();
        var broken = !names.length || !verified(target.resolution);
        return [
          entityLink(target),
          by.length ? linkRow(by) : "—",
          names.join(", ") || "nothing Klew could follow",
          el("span", { class: "state " + (broken ? "bad" : "ok"), text: broken ? "not traced" : "traced" }),
        ];
      });

    if (!rows.length) {
      return el("p", { class: "empty", text: "No " + library + " datasets found." });
    }
    return table(["dataset", "built by", "from", ""], rows);
  }

  function chains() {
    var host = el("div");
    (DATA.deliverables || []).forEach(function (d) {
      var out = byId[d.output];
      if (!out) return;

      var depths = [];
      (d.chain || []).forEach(function (link) {
        (depths[link.depth] || (depths[link.depth] = [])).push(byId[link.entity]);
      });

      var path = el("div", { class: "path" });
      depths.filter(Boolean).forEach(function (group, index) {
        if (index) path.appendChild(el("span", { class: "arrow", text: "←" }));
        path.appendChild(
          el("span", {
            text: group.filter(Boolean).map(label).sort().join(", "),
          })
        );
      });

      var node = el("div", { class: "chain" }, [
        el("div", {}, [
          entityLink(out, label(out)),
          el("span", {
            class: "state " + (d.traceable ? "ok" : "bad"),
            text: "  " + (d.traceable ? "traced to source" : "not traceable"),
          }),
        ]),
        path,
      ]);
      if (!d.traceable && d.break_point) {
        node.appendChild(el("div", { class: "stop", text: "chain stops at " + where(d.break_point) }));
      }
      host.appendChild(node);
    });
    return host;
  }

  function runOrder() {
    var order = DATA.run_order || { waves: [], undetermined: [] };
    var lines = [];

    function band(role) {
      return entitiesOf("Program")
        .filter(function (e) { return e.role === role; })
        .map(label)
        .sort();
    }
    function push(name, names) {
      if (!names.length) return;
      lines.push([name, names.join("   ")]);
    }

    push("Setup", band("Setup"));
    var libs = band("MacroLibrary");
    if (libs.length) {
      lines.push(["Macro library", plural(libs.length, "file") + ", " + plural(entitiesOf("Macro").filter(function (e) { return !e.is_external; }).length, "macro")]);
    }

    var wave = 0;
    (order.waves || []).forEach(function (members) {
      var production = members
        .filter(function (id) { return byId[id] && byId[id].role === "Production"; })
        .map(function (id) { return label(byId[id]); })
        .sort();
      if (!production.length) return;
      wave += 1;
      push("Wave " + wave, production);
    });

    push("Outputs", band("Output"));
    push("QC", band("QC"));

    entitiesOf("Program").filter(function (e) { return e.role === "Driver"; }).forEach(function (driver) {
      var runs = {};
      (edgesFrom[driver.id] || []).forEach(function (e) {
        if (byId[e.to] && byId[e.to].kind === "Program") runs[e.to] = true;
      });
      var total = entitiesOf("Program").filter(function (e) {
        return e.role !== "Driver" && e.role !== "MacroLibrary";
      }).length;
      lines.push(["Driver", label(driver) + " — runs " + Object.keys(runs).length + " of the " + total + " above"]);
    });

    push("Not reached", band("Adhoc"));

    return table(["", ""], lines.map(function (l) {
      return [l[0], el("span", { class: "key", text: l[1] })];
    }));
  }

  function viewPipeline(root) {
    parts(root, [
      {
        label: "Flow",
        build: function (body) {
          body.appendChild(el("p", { class: "lede", text: "What this study takes in, what it derives, and what it ships. Left to right is the direction the data moves." }));
          body.appendChild(dependencyGraph());
        },
      },
      {
        label: "Chains",
        build: function (body) {
          body.appendChild(el("p", { class: "lede", text: "Every deliverable, all the way back to the study's inputs." }));
          body.appendChild(chains());
        },
      },
      {
        // SDTM and ADaM are the same question one layer apart, so they are
        // one part rather than two. Six items in a menu is one too many, and
        // the split bought nothing.
        label: "Stages",
        build: function (body) {
          body.appendChild(el("h3", { text: "SDTM — built from raw data" }));
          body.appendChild(stageTable("SDTM"));
          body.appendChild(el("h3", { text: "ADaM — derived from SDTM" }));
          body.appendChild(stageTable("ADAM"));
        },
      },
      {
        label: "QC",
        build: function (body) {
          body.appendChild(el("p", { class: "lede", text: "A dataset counts as checked when a QC program builds its own version. Reading it is not checking it." }));
          body.appendChild(qcTable());
        },
      },
      {
        label: "Run order",
        build: function (body) {
          body.appendChild(el("p", { class: "lede", text: "Worked out from which program writes the data another reads. Programs in one wave do not depend on each other." }));
          body.appendChild(runOrder());
        },
      },
    ]);
  }


  /* One row per log. Only where logs were given — the section is absent
   * otherwise rather than showing an empty table, which would read as a
   * clean run. */
  function logTable() {
    var logs = DATA.logs || [];
    if (!logs.length) return el("span", {});

    var host = el("div");
    host.appendChild(el("h3", { text: "Run logs" }));
    host.appendChild(
      el("p", {
        class: "note",
        text:
          "From a real run. Klew counts four SAS notes as errors — a variable " +
          "read before it was set, a value that changed type, a many-to-many " +
          "merge, a step that stopped — because those finish green and give a " +
          "wrong answer.",
      })
    );
    host.appendChild(
      table(
        ["log", "program", "errors", "warnings", "notes", ""],
        logs.map(function (l) {
          var bad = l.unreadable || l.errors > 0;
          return [
            el("span", { class: "key", text: l.path }),
            l.program ? baseName(l.program) : "—",
            el("span", { class: "num", text: String(l.errors) }),
            el("span", { class: "num", text: String(l.warnings) }),
            el("span", { class: "num", text: String(l.notes) }),
            el("span", {
              class: "state " + (bad ? "bad" : "ok"),
              text: l.unreadable ? "could not read" : bad ? "failed" : "clean",
            }),
          ];
        })
      )
    );
    return host;
  }

  function qcTable() {
    var host = el("div");
    var rows = (DATA.qc_coverage || []).map(function (c) {
      var by = c.qc_programs.map(function (id) { return label(byId[id]); }).join(", ");
      return [
        entityLink(byId[c.dataset]),
        c.qc_programs.length ? linkRow(c.qc_programs.map(function (id) { return byId[id]; })) : "—",
        el("span", { class: "state " + (by ? "ok" : "bad"), text: by ? "validated" : "not validated" }),
      ];
    });
    host.appendChild(rows.length ? table(["dataset", "checked by", ""], rows) : el("p", { class: "empty", text: "No analysis datasets found." }));

    var qc = {};
    entitiesOf("Program").forEach(function (e) { if (e.role === "QC") qc[e.id] = true; });
    var outs = (DATA.deliverables || []).filter(function (d) {
      var e = byId[d.output];
      return e && e.kind === "Output";
    });
    if (outs.length) {
      host.appendChild(el("h3", { text: "Outputs" }));
      host.appendChild(
        table(
          ["output", "produced by", ""],
          outs.map(function (d) {
            var checked = (d.programs || []).filter(function (p) { return qc[p]; });
            return [
              entityLink(byId[d.output]),
              linkRow((d.programs || []).map(function (p) { return byId[p]; })),
              el("span", {
                class: "state " + (checked.length ? "ok" : "bad"),
                text: checked.length ? "validated" : "not validated",
              }),
            ];
          })
        )
      );
    }
    return host;
  }

  // ------------------------------------------------------------------ code

  function programsTable() {
    var rows = entitiesOf("Program")
      .sort(function (a, b) { return label(a).localeCompare(label(b)); })
      .map(function (p) {
        var m = p.metrics || {};
        return [
          entityLink(p),
          (p.role || "—").replace(/([a-z])([A-Z])/g, "$1 $2").toLowerCase(),
          el("span", { class: "num", text: String(m.loc === undefined ? "" : m.loc) }),
          el("span", { class: "num", text: String(m.cyclomatic_complexity === undefined ? "" : m.cyclomatic_complexity) }),
          el("span", { class: "num", text: String(m.fan_in === undefined ? "" : m.fan_in) }),
        ];
      });
    return table(["program", "role", "lines", "complexity", "used by"], rows);
  }

  function macrosTable() {
    var calls = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind === "Calls") calls[e.to] = (calls[e.to] || 0) + 1;
    });
    var rows = entitiesOf("Macro")
      .filter(function (e) { return !e.is_external; })
      .sort(function (a, b) { return a.name.localeCompare(b.name); })
      .map(function (m) {
        var metrics = m.metrics || {};
        return [
          entityLink(m, "%" + m.name),
          m.defined_at ? whereLink(m.defined_at) : el("span", { class: "dim", text: "—" }),
          el("span", { class: "num", text: String(metrics.macro_param_count === null || metrics.macro_param_count === undefined ? "" : metrics.macro_param_count) }),
          el("span", { class: "num", text: String(metrics.loc === undefined ? "" : metrics.loc) }),
          el("span", { class: "num", text: String(calls[m.id] || 0) }),
        ];
      });
    return table(["macro", "defined at", "args", "lines", "called"], rows);
  }

  function callSites() {
    var rows = (DATA.edges || [])
      .filter(function (e) { return e.kind === "Calls"; })
      .sort(function (a, b) {
        var an = byId[a.to], bn = byId[b.to];
        return (an ? an.name : "").localeCompare(bn ? bn.name : "");
      })
      .map(function (e) {
        return [
          entityLink(byId[e.to], "%" + ((byId[e.to] || {}).name || "?")),
          entityLink(byId[e.from]),
          whereLink(e.at),
        ];
      });
    return rows.length ? table(["macro", "called from", "at"], rows) : el("p", { class: "empty", text: "No macro calls found." });
  }

  function formatsTable() {
    var uses = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind === "UsesFormat") uses[e.to] = (uses[e.to] || 0) + 1;
    });
    var rows = entitiesOf("Format")
      .sort(function (a, b) { return a.name.localeCompare(b.name); })
      .map(function (f) {
        return [
          entityLink(f),
          f.defined_at ? whereLink(f.defined_at) : el("span", { class: "dim", text: "not defined here" }),
          el("span", { class: "num", text: String(uses[f.id] || 0) }),
        ];
      });
    return rows.length ? table(["format", "defined at", "used"], rows) : el("p", { class: "empty", text: "No formats found." });
  }

  function librariesTable() {
    var used = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind !== "Reads" && e.kind !== "Writes") return;
      var target = byId[e.to];
      if (!target || target.kind !== "Dataset" || target.is_synthetic) return;
      var lib = String(target.name).split(".")[0];
      (used[lib] || (used[lib] = {}))[e.to] = true;
    });

    var rows = entitiesOf("Library")
      .sort(function (a, b) { return a.name.localeCompare(b.name); })
      .map(function (lib) {
        // The fact captures the statement tail, so `access=readonly` rides
        // along with the quoted path. Split them for reading.
        var raw = String(lib.raw_name || "");
        var quoted = raw.match(/"([^"]*)"|'([^']*)'/);
        var path = quoted ? quoted[1] || quoted[2] : raw.trim();
        var notes = [];
        if (/access\s*=\s*readonly/i.test(raw)) notes.push("readonly");
        if (/^[a-z]:[\\/]users[\\/]/i.test(path) || /[\\/]home[\\/]/i.test(path)) notes.push("personal path");
        if (!verified(lib.resolution)) notes.push("built at run time");
        return [
          entityLink(lib),
          el("span", { class: "where", text: path }),
          el("span", { class: "num", text: String(Object.keys(used[lib.name] || {}).length) }),
          notes.join(", "),
        ];
      });
    return rows.length ? table(["libref", "path", "datasets", ""], rows) : el("p", { class: "empty", text: "No libname statements found." });
  }

  function stepCensus() {
    var census = (DATA.metrics || {}).step_census || {};
    var entries = Object.keys(census)
      .map(function (k) { return [k, census[k]]; })
      .sort(function (a, b) { return b[1] - a[1] || a[0].localeCompare(b[0]); });
    if (!entries.length) return el("p", { class: "empty", text: "No steps were counted." });
    return frag([
      el("p", {
        class: "note",
        text: plural(entries.reduce(function (n, r) { return n + r[1]; }, 0), "step") +
          " across " + plural(entries.length, "kind") + ".",
      }),
      bars(entries),
    ]);
  }

  function viewCode(root) {
    parts(root, [
      { label: "Programs", build: function (b) { b.appendChild(programsTable()); } },
      { label: "Macros", build: function (b) { b.appendChild(macrosTable()); b.appendChild(el("h3", { text: "Call sites" })); b.appendChild(callSites()); } },
      { label: "Formats", build: function (b) { b.appendChild(formatsTable()); } },
      { label: "Libraries", build: function (b) { b.appendChild(librariesTable()); } },
      { label: "Steps", build: function (b) { b.appendChild(stepCensus()); } },
    ]);
  }

  // ---------------------------------------------------------------- issues

  function findingNode(f) {
    var node = el("div", { class: "finding" }, [
      el("div", { class: "top" }, [
        severityDot(f.severity),
        el("span", { class: "sev-word", text: f.severity.toLowerCase() }),
        el("span", { class: "id", text: f.rule }),
        el("span", { class: "title", text: f.title }),
      ]),
      el("p", { class: "why", text: f.detail }),
    ]);

    var instances = f.instances || [];
    if (instances.length > 1) {
      var rows = el("div", { class: "rows" });
      instances.forEach(function (i) {
        rows.appendChild(
          el("div", { class: "row" }, [
            el("span", { text: i.label || "" }),
            el("span", { class: "where", text: where(i.at) }),
          ])
        );
      });
      node.appendChild(rows);
    } else if (f.locations && f.locations.length) {
      node.appendChild(el("p", {}, [whereLink(f.locations[0])]));
    }

    if (f.summary) node.appendChild(el("p", { class: "concl", text: f.summary }));
    if (f.remedy) {
      node.appendChild(el("p", { class: "fix" }, [
        el("b", { text: "Fix  " }),
        el("span", { text: f.remedy }),
      ]));
    }
    return node;
  }

  function viewIssues(root) {
    /* The balance first. A report that opens on a list of problems reads as
     * an accusation, and gives no way to see the twenty-one checks that
     * looked at this study and found nothing — which is most of the evidence
     * that it is in good shape. */
    var ran = (DATA.checks || []).filter(function (c) { return c.ran; });
    var clear = ran.filter(function (c) { return c.instances === 0; }).length;

    root.appendChild(
      el("p", { class: "lede" }, [
        el("b", { class: "ok-strong", text: clear + " of " + ran.length + " checks passed" }),
        el("span", {
          text: PROBLEMS.length
            ? ".  The other " + PROBLEMS.length + " found something, grouped by family below."
            : ".  Nothing to fix.",
        }),
      ])
    );

    if (!PROBLEMS.length) {
      root.appendChild(
        el("p", { class: "state ok-strong", text: "Every check that ran found nothing." })
      );
    }

    var families = {};
    PROBLEMS.forEach(function (f) {
      var family = String(f.rule).replace(/[0-9]+$/, "");
      (families[family] || (families[family] = [])).push(f);
    });

    Object.keys(families).sort().forEach(function (family) {
      var members = families[family];
      root.appendChild(el("h3", { text: family + " — " + plural(members.length, "finding") }));
      members
        .sort(function (a, b) { return SEV_STEP[b.severity] - SEV_STEP[a.severity]; })
        .forEach(function (f) { root.appendChild(findingNode(f)); });
    });

    /* What passed, shown as plainly as what did not. A report that only
     * lists problems reads as a list of accusations, and a reader has no way
     * to see the twenty-one checks that looked at their study and found
     * nothing — which is most of the evidence that it is in good shape. */
    var checks = DATA.checks || [];
    if (checks.length) {
      var passed = checks.filter(function (c) { return c.ran && c.instances === 0; });
      var skipped = checks.filter(function (c) { return !c.ran; });

      root.appendChild(el("h3", { text: "Passed — " + plural(passed.length, "check") + " found nothing" }));
      var grid = el("div", { class: "passed" });
      passed
        .slice()
        .sort(function (a, b) { return a.rule.localeCompare(b.rule); })
        .forEach(function (c) {
          grid.appendChild(
            el("span", { class: "pass" }, [
              el("span", { class: "tick", text: "✓" }),
              el("span", { class: "key", text: c.rule }),
            ])
          );
        });
      root.appendChild(grid);

      if (skipped.length) {
        root.appendChild(
          el("p", {
            class: "note",
            text:
              plural(skipped.length, "check") + " did not run: " +
              skipped.map(function (c) { return c.rule; }).join(", ") +
              ". Neither a pass nor a failure.",
          })
        );
      }
    }

    if (LIMITS.length) {
      root.appendChild(el("h3", { text: "What Klew could not follow" }));
      root.appendChild(
        el("p", {
          class: "note",
          text: "Not defects. The data flow is real; static analysis cannot prove it from the source alone.",
        })
      );
      LIMITS.forEach(function (f) { root.appendChild(findingNode(f)); });
    }
  }

  // ---------------------------------------------------------------- impact

  function viewImpact(root) {
    root.appendChild(
      el("p", {
        class: "lede",
        text: "Pick a dataset, output or program. Klew follows the dependencies forward and lists what has to be re-run.",
      })
    );

    var choices = (DATA.entities || [])
      .filter(function (e) {
        if (e.is_synthetic) return false;
        return e.kind === "Output" || e.kind === "Program" ||
          (e.kind === "Dataset" && String(e.name).indexOf("WORK.") !== 0);
      })
      .sort(function (a, b) { return label(a).localeCompare(label(b)); });

    var picker = el("select");
    picker.appendChild(el("option", { value: "", text: "Choose…" }));
    choices.forEach(function (e) {
      picker.appendChild(el("option", { value: String(e.id), text: label(e) }));
    });

    root.appendChild(el("div", { class: "controls" }, [picker]));
    var out = el("div");
    root.appendChild(out);

    function draw() {
      out.textContent = "";
      var id = Number(picker.value);
      if (!picker.value) return;

      var seen = {};
      var queue = [id];
      seen[id] = true;
      var programs = {}, outputs = {}, datasets = {};

      while (queue.length) {
        var current = queue.pop();
        (edgesFrom[current] || []).forEach(function (e) {
          if (e.kind !== "Writes") return;
          if (!seen[e.to]) { seen[e.to] = true; queue.push(e.to); }
        });
        (edgesTo[current] || []).forEach(function (e) {
          if (e.kind !== "Reads") return;
          if (!seen[e.from]) { seen[e.from] = true; queue.push(e.from); }
        });
      }

      Object.keys(seen).forEach(function (key) {
        var e = byId[key];
        if (!e || Number(key) === id || e.is_synthetic) return;
        if (e.kind === "Program") programs[key] = true;
        else if (e.kind === "Output") outputs[key] = true;
        else if (e.kind === "Dataset") datasets[key] = true;
      });

      var names = function (set) {
        return Object.keys(set).map(function (k) { return label(byId[k]); }).sort();
      };

      var order = (DATA.run_order || {}).waves || [];
      var rank = {};
      order.forEach(function (wave, index) {
        wave.forEach(function (pid) { rank[pid] = index; });
      });
      var rerun = Object.keys(programs).sort(function (a, b) {
        return (rank[a] === undefined ? 99 : rank[a]) - (rank[b] === undefined ? 99 : rank[b]);
      });

      if (!rerun.length && !Object.keys(outputs).length) {
        out.appendChild(el("p", { class: "empty", text: "Nothing downstream. Either this is a final deliverable, or nothing in the scanned code reads it." }));
        return;
      }

      out.appendChild(el("h3", { text: "Re-run, in this order" }));
      out.appendChild(
        table(["", "program"], rerun.map(function (pid, index) {
          return [String(index + 1), el("span", { class: "key", text: label(byId[pid]) })];
        }))
      );

      if (Object.keys(outputs).length) {
        out.appendChild(el("h3", { text: plural(Object.keys(outputs).length, "output") + " could move" }));
        out.appendChild(el("p", { class: "key", text: names(outputs).join("   ") }));
      }
      /* Permanent datasets only. The forward walk reaches every WORK
       * intermediate on the way — 114 of them here — and listing those buries
       * the dozen names anybody would actually check. */
      var permanent = {};
      Object.keys(datasets).forEach(function (k) {
        if (String((byId[k] || {}).name).indexOf("WORK.") !== 0) permanent[k] = true;
      });
      var scratch = Object.keys(datasets).length - Object.keys(permanent).length;
      if (Object.keys(permanent).length) {
        out.appendChild(el("h3", { text: plural(Object.keys(permanent).length, "dataset") + " would be rebuilt" }));
        out.appendChild(el("p", { class: "key", text: names(permanent).join("   ") }));
        if (scratch) {
          out.appendChild(el("p", { class: "note", text: "and " + scratch + " WORK intermediates along the way." }));
        }
      }
    }

    picker.addEventListener("change", draw);
  }


  // ------------------------------------------------------------------ detail

  /* Everything in this report is a name, and every name is worth asking a
   * second question about. Clicking one opens this: what it is, where it came
   * from, what depends on it, and what the checks said about it.
   *
   * A panel rather than a new page, because the question is always "and what
   * about this one" while you are already reading something else. */
  var drawer = null;

  function closeDetail() {
    if (drawer) drawer.setAttribute("hidden", "hidden");
    document.body.classList.remove("has-detail");
  }

  function detailHost() {
    if (drawer) return drawer;
    drawer = el("aside", { id: "klew-detail", class: "detail" });
    document.body.appendChild(drawer);
    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape") closeDetail();
    });
    return drawer;
  }

  /* A clickable name. Used everywhere an entity is shown, so there is nowhere
   * in the report where a name is a dead end. */
  /* Several names in one cell, each its own link. */
  function linkRow(entities) {
    var wrap = el("span", { class: "linkrow" });
    entities.filter(Boolean).forEach(function (e) { wrap.appendChild(entityLink(e)); });
    return wrap;
  }

  function entityLink(entity, text) {
    if (!entity) return el("span", { text: text || "?" });
    var node = el("button", {
      type: "button",
      class: "elink",
      text: text || label(entity),
    });
    node.addEventListener("click", function () {
      openDetail(entity.id);
    });
    return node;
  }

  /* A clickable `file:line`. Opens the program it points into, so a location
   * behaves like every other name rather than being the one dead end. */
  function whereLink(span) {
    if (!span) return el("span", {});
    var path = fileById[span.file];
    var program = (DATA.entities || []).find(function (e) {
      return (
        e.kind === "Program" &&
        (e.raw_name === path || e.name === String(path).toUpperCase())
      );
    });
    if (!program) return el("span", { class: "where", text: where(span) });

    var node = el("button", { type: "button", class: "where elink", text: where(span) });
    node.addEventListener("click", function () {
      openDetail(program.id);
    });
    return node;
  }

  function openDetail(id) {
    var entity = byId[id];
    if (!entity) return;

    var host = detailHost();
    host.textContent = "";
    host.removeAttribute("hidden");
    document.body.classList.add("has-detail");

    var close = el("button", { type: "button", class: "detail-close", text: "Close" });
    close.addEventListener("click", closeDetail);

    host.appendChild(
      el("div", { class: "detail-head" }, [
        el("div", {}, [
          el("div", { class: "detail-kind", text: kindWord(entity) }),
          el("h2", { text: label(entity) }),
        ]),
        close,
      ])
    );

    var body = el("div", { class: "detail-body" });
    host.appendChild(body);
    safely(function (into) {
      detailFor(entity, into);
    }, body);
  }

  function kindWord(entity) {
    if (entity.kind === "Program") {
      return (entity.role || "program")
        .replace(/([a-z])([A-Z])/g, "$1 $2")
        .toLowerCase();
    }
    if (entity.kind === "Macro") return entity.is_external ? "macro, defined elsewhere" : "macro";
    if (entity.kind === "Format") return entity.is_external ? "format, defined elsewhere" : "format";
    if (entity.kind === "MacroVariable") return "macro variable";
    return entity.kind.toLowerCase();
  }

  function detailFor(entity, body) {
    if (entity.defined_at) {
      body.appendChild(el("h3", { text: "Defined at" }));
      body.appendChild(el("p", {}, [whereLink(entity.defined_at)]));
    }
    if (!verified(entity.resolution)) {
      body.appendChild(
        el("p", {
          class: "note",
          text:
            "Written in the code as " +
            (entity.raw_name || "?") +
            ". Klew could not work out what that resolves to, so what follows is what it could follow and no more.",
        })
      );
    }

    var reads = [];
    var writes = [];
    var calls = [];
    var uses = [];
    var upstream = [];

    (edgesFrom[entity.id] || []).forEach(function (e) {
      var target = byId[e.to];
      if (!target) return;
      if (e.kind === "Reads") reads.push(target);
      else if (e.kind === "Writes") writes.push(target);
      else if (e.kind === "Calls" || e.kind === "Includes") calls.push(target);
      else if (e.kind === "UsesFormat" || e.kind === "UsesMacroVar") uses.push(target);
    });
    (edgesTo[entity.id] || []).forEach(function (e) {
      var from = byId[e.from];
      if (from) upstream.push(from);
    });

    function linkList(title, list) {
      var unique = {};
      list.filter(Boolean).forEach(function (e) {
        unique[e.id] = e;
      });
      var members = Object.keys(unique).map(function (k) {
        return unique[k];
      });
      if (!members.length) return;
      body.appendChild(el("h3", { text: title }));
      var wrap = el("p", { class: "linklist" });
      members
        .sort(function (a, b) {
          return label(a).localeCompare(label(b));
        })
        .forEach(function (e) {
          wrap.appendChild(entityLink(e));
        });
      body.appendChild(wrap);
    }

    linkList("Reads", reads);
    linkList("Writes", writes);
    linkList("Calls and includes", calls);
    linkList("Uses", uses);
    linkList(entity.kind === "Program" ? "Called or included by" : "Used by", upstream);

    var m = entity.metrics;
    if (m) {
      body.appendChild(el("h3", { text: "Measured" }));
      body.appendChild(
        plainRows([
          ["Lines", String(m.loc)],
          ["Comments", m.comment_lines + " of " + m.loc + " lines"],
          ["Complexity", String(m.cyclomatic_complexity)],
          ["Deepest nesting", String(m.max_nesting_depth)],
          ["Used by", String(m.fan_in)],
        ])
      );
    }

    /* Findings that name this thing. Matched on the id where a rule carries
     * it and on the name otherwise, because not every rule records an entity
     * and a reader does not care which did. */
    var name = label(entity);
    var mine = FINDINGS.filter(function (f) {
      if ((f.entities || []).indexOf(entity.id) !== -1) return true;
      if (String(f.title).indexOf(name) !== -1) return true;
      return (f.instances || []).some(function (i) {
        return (
          String(i.label).indexOf(name) !== -1 ||
          (i.at && fileById[i.at.file] === entity.raw_name)
        );
      });
    });

    body.appendChild(el("h3", { text: "What the checks said" }));
    if (!mine.length) {
      // The good news, said out loud. A blank space here reads as "not
      // checked", which is the opposite of what it means.
      body.appendChild(
        el("p", { class: "state ok-strong", text: "Nothing to fix — every check that looked at this passed." })
      );
    } else {
      mine.forEach(function (f) {
        body.appendChild(
          el("div", { class: "detail-finding" }, [
            el("div", { class: "top" }, [
              severityDot(f.severity),
              el("span", { class: "sev-word", text: f.severity.toLowerCase() }),
              el("span", { class: "id", text: f.rule }),
            ]),
            el("p", { class: "title", text: f.title }),
            f.remedy ? el("p", { class: "why", text: f.remedy }) : null,
          ])
        );
      });
    }

    var impact = (DATA.impact || []).find(function (i) {
      return i.entity === entity.id;
    });
    if (impact && impact.downstream_programs.length) {
      body.appendChild(el("h3", { text: "If this changes" }));
      var wrap = el("p", { class: "linklist" });
      impact.downstream_programs.forEach(function (id) {
        wrap.appendChild(entityLink(byId[id]));
      });
      body.appendChild(wrap);
      if (impact.downstream_outputs.length) {
        body.appendChild(
          el("p", {
            class: "note",
            text: plural(impact.downstream_outputs.length, "output") + " could move.",
          })
        );
      }
    }
  }

  // ------------------------------------------------------------------ shell

  /* A view with parts gets one row of them, never more than five. Built here
   * so every view behaves identically and no view invents its own tabs. */
  function parts(root, list) {
    var nav = el("div", { class: "subnav" });
    var body = el("div");
    root.appendChild(nav);
    root.appendChild(body);

    var drawn = [];
    list.forEach(function (part, index) {
      var button = el("button", { type: "button", text: part.label });
      button.setAttribute("aria-selected", index === 0 ? "true" : "false");
      button.addEventListener("click", function () {
        for (var i = 0; i < nav.children.length; i += 1) {
          nav.children[i].setAttribute("aria-selected", "false");
        }
        button.setAttribute("aria-selected", "true");
        body.textContent = "";
        if (!drawn[index]) drawn[index] = true;
        safely(part.build, body);
      });
      nav.appendChild(button);
    });

    safely(list[0].build, body);
  }

  /* One view failing must not take the report with it. A ReferenceError in
   * one renderer once shipped a report with a single tab, and every Rust test
   * passed — nothing in that suite executes JavaScript. */
  function safely(build, host) {
    try {
      build(host);
    } catch (error) {
      host.appendChild(
        el("div", { class: "error" }, [
          el("p", { text: "This section could not be drawn. The rest of the report is unaffected; this is a bug in Klew, not in your code." }),
          el("pre", { text: String((error && error.stack) || error) }),
        ])
      );
    }
  }

  var VIEWS = [
    { id: "overview", label: "Overview", build: viewOverview },
    { id: "pipeline", label: "Pipeline", build: viewPipeline },
    { id: "code", label: "Code", build: viewCode },
    { id: "issues", label: "Issues", build: viewIssues },
    { id: "impact", label: "Impact", build: viewImpact },
  ];

  function mount() {
    var head = document.getElementById("klew-header");
    head.appendChild(el("h1", { text: DATA.project.name || "Klew audit" }));

    if (schemaMajor() !== SUPPORTED_MAJOR) {
      document.getElementById("klew-main").appendChild(
        el("div", { class: "error" }, [
          el("p", {
            text:
              "This report cannot be displayed. It was written with schema " +
              DATA.schema_version + ", and this viewer understands " +
              SUPPORTED_MAJOR + ".x only. The data in audit.json is intact — " +
              "open it with a matching version of Klew rather than trusting " +
              "anything drawn here.",
          }),
        ])
      );
      return;
    }
    head.appendChild(
      el("p", {
        class: "sub",
        text: DATA.project.root + "  ·  " + plural(DATA.project.file_count, "file") +
          "  ·  " + (DATA.project.code_identity || "") + "  ·  klew " + DATA.klew_version,
      })
    );

    var nav = document.getElementById("klew-tabs");
    var main = document.getElementById("klew-main");

    VIEWS.forEach(function (view, index) {
      var button = el("button", { type: "button", role: "tab", text: view.label });
      var panel = el("section", { id: "panel-" + view.id, role: "tabpanel" });
      if (index !== 0) panel.setAttribute("hidden", "hidden");
      button.setAttribute("aria-selected", index === 0 ? "true" : "false");

      button.addEventListener("click", function () {
        for (var i = 0; i < nav.children.length; i += 1) {
          nav.children[i].setAttribute("aria-selected", "false");
        }
        for (var j = 0; j < main.children.length; j += 1) {
          main.children[j].setAttribute("hidden", "hidden");
        }
        button.setAttribute("aria-selected", "true");
        panel.removeAttribute("hidden");
        if (!panel.hasAttribute("data-drawn")) {
          panel.setAttribute("data-drawn", "1");
          safely(view.build, panel);
        }
      });

      nav.appendChild(button);
      main.appendChild(panel);

      if (index === 0) {
        panel.setAttribute("data-drawn", "1");
        safely(view.build, panel);
      }
    });

    var coverage = document.getElementById("klew-coverage");
    if (coverage) {
      var m = DATA.metrics || {};
      coverage.appendChild(
        el("details", {}, [
          el("summary", {
            text: "Klew verified " + Math.round((m.resolution_coverage || 0) * 100) +
              "% of dataset references. " + plural(LIMITS.length, "limit") +
              " on what it could see, " + plural((DATA.diagnostics || []).length, "note") +
              " from reading the files.",
          }),
          el("p", {
            class: "note",
            text: "A limit is not a defect. Where a dataset name is built while the job runs, " +
              "the flow is real — Klew simply cannot prove it from the source, and says so " +
              "rather than drawing a graph that implies more certainty than it has.",
          }),
        ])
      );
    }
  }

  mount();
})();
