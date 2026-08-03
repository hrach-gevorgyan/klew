/* Klew report viewer.
 *
 * Plain JavaScript, no framework, no build step, no network. The audit data is
 * inlined above this script as `window.KLEW_DATA`.
 *
 * The graph uses a layered layout rather than a force simulation. Lineage has
 * a direction — raw feeds SDTM feeds ADaM feeds output — and a force layout
 * throws that away, which is what makes those diagrams unreadable at any real
 * size. Layers are computed from dependency depth, then ordered within each
 * layer to reduce crossings.
 */

(function () {
  "use strict";

  var DATA = window.KLEW_DATA;

  /* The viewer refuses to render a major version it does not understand,
   * rather than misrendering it. A report that looks right and is not is worse
   * than one that declines. */
  var SUPPORTED_MAJOR = 0;

  function majorOf(version) {
    return parseInt(String(version || "").split(".")[0], 10);
  }

  function fail(message) {
    var box = document.createElement("div");
    box.className = "error";
    var h = document.createElement("h2");
    h.textContent = "This report cannot be displayed";
    var p = document.createElement("p");
    p.textContent = message;
    box.appendChild(h);
    box.appendChild(p);
    document.body.textContent = "";
    document.body.appendChild(box);
  }

  if (!DATA) {
    fail("No audit data was inlined into this file.");
    return;
  }
  if (majorOf(DATA.schema_version) !== SUPPORTED_MAJOR) {
    fail(
      "The report was written with schema version " +
        DATA.schema_version +
        ", and this viewer understands major version " +
        SUPPORTED_MAJOR +
        ". Open it with the matching version of Klew."
    );
    return;
  }

  // ---------------------------------------------------------------- helpers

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
      node.appendChild(child);
    });
    return node;
  }

  function svgEl(tag, attrs) {
    var node = document.createElementNS("http://www.w3.org/2000/svg", tag);
    Object.keys(attrs || {}).forEach(function (key) {
      node.setAttribute(key, attrs[key]);
    });
    return node;
  }

  var fileById = {};
  (DATA.files || []).forEach(function (f) {
    fileById[f.id] = f.path;
  });

  var entityById = {};
  (DATA.entities || []).forEach(function (e) {
    entityById[e.id] = e;
  });

  function where(span) {
    if (!span) return "";
    return (fileById[span.file] || "?") + ":" + span.line_start;
  }

  function isVerified(resolution) {
    var kind = resolution && resolution.kind;
    return kind === "Literal" || kind === "ResolvedMacroVar";
  }

  function shortName(entity) {
    if (!entity) return "?";
    if (entity.kind === "Program") {
      var parts = entity.name.split("/");
      return parts[parts.length - 1];
    }
    return isVerified(entity.resolution) ? entity.name : entity.raw_name;
  }

  // ------------------------------------------------------------- findings

  var SEVERITIES = ["Critical", "High", "Medium", "Low", "Info"];

  function renderFindings(root) {
    var findings = DATA.findings || [];
    var state = { severity: "", category: "", rule: "", text: "" };

    var severity = el("select");
    severity.appendChild(el("option", { value: "", text: "All severities" }));
    SEVERITIES.forEach(function (s) {
      severity.appendChild(el("option", { value: s, text: s }));
    });

    var categories = {};
    var rules = {};
    findings.forEach(function (f) {
      categories[f.category] = true;
      rules[f.rule] = true;
    });

    var category = el("select");
    category.appendChild(el("option", { value: "", text: "All categories" }));
    Object.keys(categories).sort().forEach(function (c) {
      category.appendChild(el("option", { value: c, text: c }));
    });

    var rule = el("select");
    rule.appendChild(el("option", { value: "", text: "All rules" }));
    Object.keys(rules).sort().forEach(function (r) {
      rule.appendChild(el("option", { value: r, text: r }));
    });

    var search = el("input", { type: "search", placeholder: "filter text" });

    var count = el("span", { class: "rule" });
    var body = el("tbody");

    function matches(f) {
      if (state.severity && f.severity !== state.severity) return false;
      if (state.category && f.category !== state.category) return false;
      if (state.rule && f.rule !== state.rule) return false;
      if (state.text) {
        var haystack = (f.title + " " + f.detail + " " + f.rule).toLowerCase();
        if (haystack.indexOf(state.text.toLowerCase()) === -1) return false;
      }
      return true;
    }

    function draw() {
      body.textContent = "";
      var shown = findings.filter(matches);
      count.textContent = shown.length + " of " + findings.length + " findings";

      if (!shown.length) {
        body.appendChild(
          el("tr", {}, [el("td", { colspan: "5", class: "empty", text: "Nothing matches these filters." })])
        );
        return;
      }

      shown.forEach(function (f) {
        var row = el("tr", {}, [
          el("td", {}, [el("span", { class: "sev sev-" + f.severity, text: f.severity })]),
          el("td", { class: "rule", text: f.rule }),
          el("td", { text: f.title }),
          el("td", { class: "where", text: where(f.locations && f.locations[0]) }),
          el("td", { class: "rule", text: f.estimated_cost_hours ? f.estimated_cost_hours.toFixed(1) + "h" : "" }),
        ]);

        var detail = el("tr", { class: "detail-row", hidden: "hidden" });
        var cell = el("td", { colspan: "5" });
        var box = el("div", { class: "detail-box" }, [el("p", { text: f.detail })]);

        if (f.locations && f.locations.length > 1) {
          box.appendChild(
            el("p", { class: "where", text: "also at " + f.locations.slice(1).map(where).join(", ") })
          );
        }
        if (f.snippet) {
          box.appendChild(el("pre", { text: f.snippet }));
        }
        cell.appendChild(box);
        detail.appendChild(cell);

        row.addEventListener("click", function () {
          if (detail.hasAttribute("hidden")) detail.removeAttribute("hidden");
          else detail.setAttribute("hidden", "hidden");
        });

        body.appendChild(row);
        body.appendChild(detail);
      });
    }

    severity.addEventListener("change", function () { state.severity = severity.value; draw(); });
    category.addEventListener("change", function () { state.category = category.value; draw(); });
    rule.addEventListener("change", function () { state.rule = rule.value; draw(); });
    search.addEventListener("input", function () { state.text = search.value; draw(); });

    root.appendChild(
      el("div", { class: "filters" }, [
        el("label", { text: "Severity" }, [severity]),
        el("label", { text: "Category" }, [category]),
        el("label", { text: "Rule" }, [rule]),
        el("label", { text: "Search" }, [search]),
        count,
      ])
    );

    var table = el("table", {}, [
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: "Severity" }),
          el("th", { text: "Rule" }),
          el("th", { text: "Finding" }),
          el("th", { text: "Where" }),
          el("th", { text: "Est." }),
        ]),
      ]),
      body,
    ]);
    root.appendChild(table);
    draw();
  }

  // ---------------------------------------------------------------- graph

  /* Layers by longest path from a source, which puts raw inputs on the left
   * and final outputs on the right and makes the direction of the data
   * readable at a glance. */
  function layerOf(nodes, edges) {
    var incoming = {};
    nodes.forEach(function (n) { incoming[n] = []; });
    edges.forEach(function (e) {
      if (incoming[e.to]) incoming[e.to].push(e.from);
    });

    var layer = {};
    var visiting = {};

    function depth(id) {
      if (layer[id] !== undefined) return layer[id];
      // A cycle stops here rather than recursing forever; circular
      // dependencies are real and RISK003 reports them separately.
      if (visiting[id]) return 0;
      visiting[id] = true;

      var best = 0;
      (incoming[id] || []).forEach(function (from) {
        best = Math.max(best, depth(from) + 1);
      });
      visiting[id] = false;
      layer[id] = best;
      return best;
    }

    nodes.forEach(depth);
    return layer;
  }

  /* One sweep of barycentre ordering: place each node near the average
   * position of what it connects to. Cheap, and removes most crossings. */
  function orderWithinLayers(columns, edges) {
    var position = {};
    columns.forEach(function (column) {
      column.forEach(function (id, index) { position[id] = index; });
    });

    columns.forEach(function (column, columnIndex) {
      if (columnIndex === 0) return;
      var scores = {};
      column.forEach(function (id) {
        var neighbours = edges
          .filter(function (e) { return e.to === id; })
          .map(function (e) { return position[e.from]; })
          .filter(function (p) { return p !== undefined; });
        scores[id] = neighbours.length
          ? neighbours.reduce(function (a, b) { return a + b; }, 0) / neighbours.length
          : position[id];
      });
      column.sort(function (a, b) { return scores[a] - scores[b]; });
      column.forEach(function (id, index) { position[id] = index; });
    });
  }

  function renderGraph(root) {
    var lineageKinds = { Reads: true, Writes: true };
    var showAll = false;
    var maxNodes = 400;

    var controls = el("div", { class: "filters" });
    var allToggle = el("input", { type: "checkbox", id: "showall" });
    var focus = el("input", { type: "search", placeholder: "focus a dataset or program" });
    var note = el("span", { class: "rule" });

    controls.appendChild(el("label", { text: "Include macros and includes" }, [allToggle]));
    controls.appendChild(el("label", { text: "Focus" }, [focus]));
    controls.appendChild(note);
    root.appendChild(controls);

    root.appendChild(
      el("div", { class: "legend" }, [
        el("span", { text: " verified reference" }, [el("i", { class: "swatch" })]),
        el("span", { text: " could not be verified" }, [el("i", { class: "swatch dashed" })]),
      ])
    );

    var host = el("div");
    root.appendChild(host);

    function draw() {
      host.textContent = "";

      var edges = (DATA.edges || []).filter(function (e) {
        return showAll || lineageKinds[e.kind];
      });

      var connected = {};
      edges.forEach(function (e) { connected[e.from] = true; connected[e.to] = true; });

      var nodes = (DATA.entities || [])
        .filter(function (n) { return connected[n.id]; })
        .filter(function (n) { return showAll || n.kind === "Program" || n.kind === "Dataset"; });

      var omitted = 0;
      if (nodes.length > maxNodes) {
        omitted = nodes.length - maxNodes;
        nodes = nodes.slice(0, maxNodes);
      }

      var keep = {};
      nodes.forEach(function (n) { keep[n.id] = true; });
      edges = edges.filter(function (e) { return keep[e.from] && keep[e.to]; });

      note.textContent =
        nodes.length + " nodes, " + edges.length + " edges" +
        (omitted ? " (" + omitted + " not shown)" : "");

      if (!nodes.length) {
        host.appendChild(el("p", { class: "empty", text: "Nothing to draw with these settings." }));
        return;
      }

      var ids = nodes.map(function (n) { return n.id; });
      // The lineage direction: a dataset depends on the program that writes it.
      var flow = edges.map(function (e) {
        return e.kind === "Writes" ? { from: e.from, to: e.to } : { from: e.to, to: e.from };
      });

      var layer = layerOf(ids, flow);
      var columns = [];
      ids.forEach(function (id) {
        var index = layer[id] || 0;
        (columns[index] = columns[index] || []).push(id);
      });
      for (var i = 0; i < columns.length; i++) columns[i] = columns[i] || [];
      orderWithinLayers(columns, flow);

      var colWidth = 210;
      var rowHeight = 34;
      var boxWidth = 168;
      var boxHeight = 22;
      var tallest = columns.reduce(function (m, c) { return Math.max(m, c.length); }, 1);
      var width = Math.max(columns.length * colWidth + 40, 600);
      var height = Math.max(tallest * rowHeight + 40, 240);

      var svg = svgEl("svg", {
        id: "graph",
        viewBox: "0 0 " + width + " " + height,
        height: Math.min(height, 720),
        role: "img",
        "aria-label": "Dependency graph",
      });

      var at = {};
      columns.forEach(function (column, columnIndex) {
        column.forEach(function (id, rowIndex) {
          at[id] = {
            x: 30 + columnIndex * colWidth,
            y: 26 + rowIndex * rowHeight,
          };
        });
      });

      var edgeLayer = svgEl("g", {});
      var nodeLayer = svgEl("g", {});
      svg.appendChild(edgeLayer);
      svg.appendChild(nodeLayer);

      edges.forEach(function (e) {
        var a = at[e.kind === "Writes" ? e.from : e.to];
        var b = at[e.kind === "Writes" ? e.to : e.from];
        if (!a || !b) return;
        var x1 = a.x + boxWidth;
        var y1 = a.y + boxHeight / 2;
        var x2 = b.x;
        var y2 = b.y + boxHeight / 2;
        var mid = (x1 + x2) / 2;
        var path = svgEl("path", {
          class: "edge" + (isVerified(e.resolution) ? "" : " unverified"),
          d: "M" + x1 + "," + y1 + " C" + mid + "," + y1 + " " + mid + "," + y2 + " " + x2 + "," + y2,
        });
        path.dataset.from = e.from;
        path.dataset.to = e.to;
        edgeLayer.appendChild(path);
      });

      nodes.forEach(function (n) {
        var pos = at[n.id];
        if (!pos) return;
        var group = svgEl("g", { class: "node" });
        group.dataset.id = n.id;

        var verified = isVerified(n.resolution);
        var fill = n.kind === "Dataset" ? "var(--surface)" : "var(--paper)";
        var stroke = verified ? "var(--verified)" : "var(--gap)";

        var shape = svgEl("rect", {
          x: pos.x, y: pos.y, width: boxWidth, height: boxHeight,
          rx: n.kind === "Dataset" ? 11 : 2,
          fill: fill, stroke: stroke,
          "stroke-dasharray": verified ? "none" : "4 3",
        });
        var label = svgEl("text", { x: pos.x + 8, y: pos.y + 15 });
        var name = shortName(n);
        label.textContent = name.length > 26 ? name.slice(0, 25) + "…" : name;

        var title = svgEl("title", {});
        title.textContent = n.name + (verified ? "" : "  (unverified: " + n.raw_name + ")");
        group.appendChild(shape);
        group.appendChild(label);
        group.appendChild(title);
        nodeLayer.appendChild(group);
      });

      host.appendChild(svg);
      applyFocus(svg);
    }

    function applyFocus(svg) {
      var term = focus.value.trim().toLowerCase();
      var nodes = svg.querySelectorAll(".node");
      var edgeEls = svg.querySelectorAll(".edge");

      if (!term) {
        nodes.forEach(function (n) { n.classList.remove("dim"); });
        edgeEls.forEach(function (e) { e.classList.remove("dim"); });
        return;
      }

      var lit = {};
      (DATA.entities || []).forEach(function (n) {
        if (n.name.toLowerCase().indexOf(term) !== -1) lit[n.id] = true;
      });
      // One hop either side, so a focused dataset shows what makes it and
      // what uses it rather than sitting alone.
      (DATA.edges || []).forEach(function (e) {
        if (lit[e.from]) lit[e.to] = lit[e.to] || 2;
        if (lit[e.to]) lit[e.from] = lit[e.from] || 2;
      });

      nodes.forEach(function (n) {
        n.classList.toggle("dim", !lit[n.dataset.id]);
      });
      edgeEls.forEach(function (e) {
        e.classList.toggle("dim", !(lit[e.dataset.from] && lit[e.dataset.to]));
      });
    }

    allToggle.addEventListener("change", function () { showAll = allToggle.checked; draw(); });
    focus.addEventListener("input", function () {
      var svg = host.querySelector("svg");
      if (svg) applyFocus(svg);
    });

    draw();
  }

  // -------------------------------------------------------------- programs

  function renderPrograms(root) {
    var programs = (DATA.entities || []).filter(function (e) {
      return e.kind === "Program" && e.metrics;
    });

    if (!programs.length) {
      root.appendChild(el("p", { class: "empty", text: "No per-program metrics in this report." }));
      return;
    }

    programs.sort(function (a, b) { return b.metrics.risk.total - a.metrics.risk.total; });

    var body = el("tbody");
    programs.forEach(function (p) {
      var m = p.metrics;
      var bar = el("div", { class: "bar" });
      m.risk.components.forEach(function (c, i) {
        if (c.contribution <= 0) return;
        var seg = el("span");
        seg.style.width = c.contribution + "%";
        seg.style.background = ["var(--critical)", "var(--high)", "var(--medium)", "var(--low)", "var(--info)", "var(--verified)"][i % 6];
        seg.title = c.name + ": " + c.contribution.toFixed(1);
        bar.appendChild(seg);
      });

      var row = el("tr", {}, [
        el("td", { text: p.raw_name }),
        el("td", { class: "rule", text: m.risk.total.toFixed(0) }),
        el("td", {}, [bar]),
        el("td", { class: "rule", text: String(m.loc) }),
        el("td", { class: "rule", text: String(m.cyclomatic_complexity) }),
        el("td", { class: "rule", text: (m.comment_ratio * 100).toFixed(0) + "%" }),
        el("td", { class: "rule", text: String(m.fan_in) }),
      ]);

      var detail = el("tr", { class: "detail-row", hidden: "hidden" });
      var cell = el("td", { colspan: "7" });
      var box = el("div", { class: "detail-box" });
      box.appendChild(el("p", { text: "Risk score " + m.risk.total.toFixed(1) + " of 100, made up of:" }));

      var table = el("table", { class: "components" });
      var tbody = el("tbody");
      m.risk.components.forEach(function (c) {
        tbody.appendChild(
          el("tr", {}, [
            el("td", { text: c.name }),
            el("td", { text: "raw " + c.raw_value.toFixed(2) }),
            el("td", { text: "normalised " + c.normalized.toFixed(2) }),
            el("td", { text: "weight " + c.weight.toFixed(2) }),
            el("td", { text: "= " + c.contribution.toFixed(1) }),
            el("td", { text: c.weight === 0 ? "not measurable" : "" }),
          ])
        );
      });
      table.appendChild(tbody);
      box.appendChild(table);
      cell.appendChild(box);
      detail.appendChild(cell);

      row.addEventListener("click", function () {
        if (detail.hasAttribute("hidden")) detail.removeAttribute("hidden");
        else detail.setAttribute("hidden", "hidden");
      });

      body.appendChild(row);
      body.appendChild(detail);
    });

    root.appendChild(
      el("table", {}, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { text: "Program" }),
            el("th", { text: "Risk" }),
            el("th", { text: "Breakdown" }),
            el("th", { text: "LOC" }),
            el("th", { text: "Cx" }),
            el("th", { text: "Cmt" }),
            el("th", { text: "Fan-in" }),
          ]),
        ]),
        body,
      ])
    );
  }

  // ----------------------------------------------------------- diagnostics

  function renderDiagnostics(root) {
    var diagnostics = DATA.diagnostics || [];
    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "What Klew could not fully interpret. This is its own coverage, not a " +
          "list of defects in the study.",
      })
    );

    if (!diagnostics.length) {
      root.appendChild(el("p", { class: "empty", text: "Nothing to report." }));
      return;
    }

    var body = el("tbody");
    diagnostics.forEach(function (d) {
      body.appendChild(
        el("tr", {}, [
          el("td", { class: "rule", text: d.kind }),
          el("td", { class: "where", text: d.span ? where(d.span) : fileById[d.file] || "" }),
          el("td", { text: d.message }),
        ])
      );
    });

    root.appendChild(
      el("table", {}, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { text: "Kind" }),
            el("th", { text: "Where" }),
            el("th", { text: "What" }),
          ]),
        ]),
        body,
      ])
    );
  }

  // ------------------------------------------------------------------ shell

  function renderHeader() {
    var head = document.getElementById("klew-header");
    var m = DATA.metrics || {};
    var coverage = typeof m.resolution_coverage === "number" ? m.resolution_coverage : 0;

    head.appendChild(el("h1", { text: DATA.project.name || "Klew audit" }));
    head.appendChild(
      el("p", {
        class: "subtitle",
        text:
          DATA.project.root +
          " · " +
          DATA.project.file_count +
          " files · klew " +
          DATA.klew_version +
          " · schema " +
          DATA.schema_version,
      })
    );

    var stats = document.getElementById("klew-stats");
    function stat(value, label, warn) {
      stats.appendChild(
        el("div", { class: "stat" + (warn ? " warn" : "") }, [
          el("b", { text: value }),
          el("span", { text: label }),
        ])
      );
    }

    var findings = DATA.findings || [];
    var serious = findings.filter(function (f) {
      return f.severity === "Critical" || f.severity === "High";
    }).length;

    stat(String(m.program_count || 0), "programs");
    stat(String(m.dataset_count || 0), "datasets");
    stat((coverage * 100).toFixed(1) + "%", "lineage verified", coverage < 0.9);
    stat(String(findings.length), "findings");
    stat(String(serious), "high or critical", serious > 0);
    if (m.total_estimated_cost_hours) {
      stat(m.total_estimated_cost_hours.toFixed(0) + "h", "estimated");
    }
  }

  function renderTabs() {
    var tabs = [
      { id: "findings", label: "Findings", render: renderFindings },
      { id: "graph", label: "Lineage", render: renderGraph },
      { id: "programs", label: "Programs", render: renderPrograms },
      { id: "diagnostics", label: "Coverage", render: renderDiagnostics },
    ];

    var nav = document.getElementById("klew-tabs");
    var main = document.getElementById("klew-main");
    var drawn = {};

    tabs.forEach(function (tab, index) {
      var button = el("button", { type: "button", text: tab.label, role: "tab" });
      var panel = el("section", { id: "panel-" + tab.id, role: "tabpanel" });
      if (index !== 0) panel.setAttribute("hidden", "hidden");

      button.setAttribute("aria-selected", index === 0 ? "true" : "false");
      button.addEventListener("click", function () {
        nav.querySelectorAll("button").forEach(function (b) {
          b.setAttribute("aria-selected", "false");
        });
        main.querySelectorAll("section").forEach(function (s) {
          s.setAttribute("hidden", "hidden");
        });
        button.setAttribute("aria-selected", "true");
        panel.removeAttribute("hidden");
        if (!drawn[tab.id]) {
          tab.render(panel);
          drawn[tab.id] = true;
        }
      });

      nav.appendChild(button);
      main.appendChild(panel);

      if (index === 0) {
        tab.render(panel);
        drawn[tab.id] = true;
      }
    });
  }

  renderHeader();
  renderTabs();
})();
