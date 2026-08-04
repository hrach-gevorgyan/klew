/* Klew report viewer.
 *
 * One run, one report. There is no history, no comparison and no changelog —
 * you run Klew, you read this, you fix things, you run it again.
 *
 * WHO THIS IS WRITTEN FOR
 *
 * A project manager, study lead, statistician or data manager who has never
 * opened a .sas file. Statistical programmers use the same page and are served
 * by it, but the default reading level is a non-programmer: if somebody
 * outside the programming team cannot read a line and know what it means, that
 * line is wrong.
 *
 * What follows from that, and is enforced throughout:
 *
 *   - No rule identifiers on screen. A check has a name. `DEAD001` lives in
 *     the JSON and in the technical-detail expander, for a programmer filing a
 *     ticket. It is never a column, a heading or a title.
 *   - No software-engineering jargon. Not "fan-in" but "how many depend on
 *     it"; not "cyclomatic complexity" but "how complicated the logic is".
 *     Industry terms the audience genuinely uses — SDTM, ADaM, QC, ADSL —
 *     stay.
 *   - No number without a sentence. "43 datasets are kept, 188 are temporary",
 *     not `dataset_count: 231`.
 *   - No severity words. Problems are grouped by what they do to the study:
 *     could make results wrong / could break later / makes the work harder.
 *
 * Plain ES5-era JavaScript on purpose: no build step, no framework, no
 * dependency. The whole thing is inlined into a single HTML file that has to
 * open on a network-isolated machine six months from now.
 */
(function () {
  "use strict";

  var DATA = window.KLEW_DATA || {};

  /* The schema this viewer was written against. A report from a future Klew
   * may have moved a field or changed what one means, and a viewer that
   * quietly renders it anyway produces a document that looks authoritative and
   * is wrong — the one outcome this project treats as worse than an error. */
  var SUPPORTED_MAJOR = 0;
  var SUPPORTED_MINOR = 4;

  // ---------------------------------------------------------------- indexes

  var byId = {};
  (DATA.entities || []).forEach(function (e) {
    byId[e.id] = e;
  });

  var fileById = {};
  (DATA.files || []).forEach(function (f) {
    fileById[f.id] = f.path;
  });

  var edgesFrom = {};
  var edgesTo = {};
  (DATA.edges || []).forEach(function (e) {
    (edgesFrom[e.from] = edgesFrom[e.from] || []).push(e);
    (edgesTo[e.to] = edgesTo[e.to] || []).push(e);
  });

  var FINDINGS = DATA.findings || [];
  var PROBLEMS = FINDINGS.filter(function (f) {
    return f.kind !== "Limitation";
  });
  var LIMITS = FINDINGS.filter(function (f) {
    return f.kind === "Limitation";
  });

  // ------------------------------------------------------------- vocabulary

  /* What a problem does to the study. This replaces severity on screen.
   *
   * "Critical" tells a reader how loudly to worry. "Could make results wrong"
   * tells them what it is and, by saying so, what to do first — which is the
   * only thing a severity badge was ever standing in for. */
  var GROUPS = [
    {
      id: "wrong",
      title: "Could make results wrong",
      blurb:
        "Each of these can put a wrong number in something that ships, without anything looking broken.",
    },
    {
      id: "later",
      title: "Could break later",
      blurb:
        "Nothing is wrong today. Each of these is a reason the study stops working when something around it changes.",
    },
    {
      id: "harder",
      title: "Makes the work harder",
      blurb:
        "None of this is a defect. Each one costs somebody time, most often whoever inherits the study.",
    },
  ];

  /* Which group a finding belongs to.
   *
   * Read from the check's own category and severity rather than from a list of
   * rule IDs, so a new check lands somewhere sensible without this file being
   * edited — and so nothing on screen depends on an identifier. */
  function groupOf(finding) {
    var sev = finding.severity;
    var cat = finding.category;
    if (cat === "Maintainability" || cat === "Documentation") return "harder";
    if (sev === "Critical" || sev === "High") {
      return cat === "Traceability" ? "later" : "wrong";
    }
    if (sev === "Medium") return "later";
    return "harder";
  }

  var CHECK_BY_RULE = {};
  (DATA.checks || []).forEach(function (c) {
    CHECK_BY_RULE[c.rule] = c;
  });

  /* The name of a check, never its ID. Falls back to the identifier only if a
   * report predates named checks, which is a visible defect rather than a
   * silent one. */
  function checkName(rule) {
    var c = CHECK_BY_RULE[rule];
    return c && c.name ? c.name : rule;
  }

  // ---------------------------------------------------------------- helpers

  function el(tag, attrs, children) {
    var node = document.createElement(tag);
    attrs = attrs || {};
    Object.keys(attrs).forEach(function (key) {
      if (key === "text") node.textContent = attrs[key];
      else node.setAttribute(key, attrs[key]);
    });
    (children || []).forEach(function (child) {
      if (child) node.appendChild(child);
    });
    return node;
  }

  function plural(n, one, many) {
    return n + " " + (n === 1 ? one : many || one + "s");
  }

  function label(entity) {
    if (!entity) return "?";
    if (entity.kind === "Program") {
      return String(entity.raw_name || entity.name)
        .replace(/^.*\//, "")
        .replace(/\.sas$/i, "");
    }
    return entity.name;
  }

  function where(span) {
    if (!span) return "";
    return (fileById[span.file] || "?") + ":" + span.line_start;
  }

  /* Thousands separators, without depending on the machine's locale.
   *
   * `toLocaleString` gives "3,999" on most machines and "3999" on one with no
   * locale data, which is the sort of difference that shows up only on the
   * validation server. A four-digit number with no separator reads as a
   * version string. */
  function count(n) {
    return String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  }

  /* The path out of a `libname` statement, without the rest of the statement.
   *
   * `raw_name` is the source text, so it arrives as
   * `"/prod/studies/abc001/raw"           access=readonly`. Everything after
   * the closing quote is SAS syntax and means nothing to the person reading
   * the folder list. */
  function pathOf(raw) {
    var text = String(raw || "");
    var quoted = text.match(/["']([^"']*)["']/);
    return quoted ? quoted[1] : text.trim();
  }

  function entitiesOf(kind) {
    return (DATA.entities || []).filter(function (e) {
      return e.kind === kind && !e.is_synthetic;
    });
  }

  function programsOf(role) {
    return entitiesOf("Program").filter(function (e) {
      return e.role === role;
    });
  }

  /* Renders a section that may throw without taking the page with it. A report
   * showing eight sections and one error is far more use than a blank page. */
  function safely(render, root) {
    try {
      render(root);
    } catch (error) {
      root.appendChild(
        el("p", {
          class: "state bad",
          text: "This section could not be drawn: " + error.message,
        })
      );
    }
  }

  // ------------------------------------------------------------ small parts

  function dots(done, total) {
    var filled = total ? Math.round((done / total) * 10) : 0;
    var host = el("span", { class: "dots" });
    for (var i = 0; i < 10; i += 1) {
      host.appendChild(el("span", { class: "dot" + (i < filled ? " on" : "") }));
    }
    return host;
  }

  /* A health row: a plain fraction anybody can verify by hand, a sentence
   * saying what it counts, and dots as decoration beside it.
   *
   * Deliberately not a score. No 0–100, no letter grade, no composite: an
   * invented number is the fastest way to lose a reader who knows the study,
   * and unlike a fraction it cannot be checked. */
  function healthRow(what, done, total) {
    return el("div", { class: "health-row" }, [
      el("div", { class: "health-what", text: what }),
      el("div", {
        class: "health-n" + (total && done < total ? " warnish" : " goodish"),
        text: done + " of " + total,
      }),
      dots(done, total),
    ]);
  }

  function tile(n, what, sub) {
    return el("div", { class: "tile" }, [
      el("div", { class: "tile-n", text: String(n) }),
      el("div", { class: "tile-what", text: what }),
      sub ? el("div", { class: "tile-sub", text: sub }) : null,
    ]);
  }

  function section(title, blurb) {
    var host = el("section", { class: "block" });
    if (title) host.appendChild(el("h2", { text: title }));
    if (blurb) host.appendChild(el("p", { class: "blurb", text: blurb }));
    return host;
  }

  function bigFact(strong, rest, tone) {
    return el("p", { class: "big-fact" }, [
      el("b", { class: tone || "", text: strong }),
      el("span", { text: " " + rest }),
    ]);
  }

  // ------------------------------------------------------------------ facts

  function outputKind(entity) {
    var name = String(entity.name || "").toUpperCase();
    if (name.indexOf("F_") === 0) return "figure";
    if (name.indexOf("L_") === 0) return "listing";
    if (name.indexOf("T_") === 0) return "table";
    if (name.indexOf(".CSV") > -1 || name.indexOf(".XPT") > -1) return "data transfer";
    return "output";
  }

  function deliverableRows() {
    return (DATA.deliverables || []).map(function (d) {
      var entity = byId[d.output] || {};
      // An analysis dataset that ships is not a table. Calling both "results"
      // is what made ADAM.ADVS read as an output of the study.
      var isDataset = entity.kind === "Dataset";
      return {
        entity: entity,
        name: entity.name || "?",
        type: isDataset ? "analysis dataset" : outputKind(entity),
        traceable: d.traceable,
        steps: d.steps || [],
        chain: d.chain || [],
        programs: d.programs || [],
        breakPoint: d.break_point,
      };
    });
  }

  function results() {
    return deliverableRows().filter(function (d) {
      return d.type !== "analysis dataset";
    });
  }

  function producedFiles() {
    return (DATA.artifacts || []).filter(function (a) {
      return a.kind === "Output";
    });
  }

  function qcByDataset() {
    var map = {};
    (DATA.qc_coverage || []).forEach(function (q) {
      map[q.dataset] = q.qc_programs || [];
    });
    return map;
  }

  function checkedResults() {
    // Usually zero, and saying so is the point: it is the gap most reviewers
    // assume is covered.
    var qcPrograms = programsOf("QC").map(function (p) {
      return p.id;
    });
    return results().filter(function (d) {
      return (edgesTo[d.entity.id] || []).some(function (e) {
        return qcPrograms.indexOf(e.from) > -1;
      });
    }).length;
  }

  function stemOf(path) {
    var name = String(path).split("/").pop();
    var dot = name.lastIndexOf(".");
    return (dot > 0 ? name.slice(0, dot) : name).toUpperCase();
  }

  // ================================================================ Overview

  function viewOverview(root) {
    var m = DATA.metrics || {};
    var res = results();
    var traced = res.filter(function (d) {
      return d.traceable;
    }).length;

    var qc = qcByDataset();
    var qcKeys = Object.keys(qc);
    var qcDone = qcKeys.filter(function (k) {
      return qc[k].length > 0;
    }).length;

    var ran = (DATA.checks || []).filter(function (c) {
      return c.ran;
    });
    var clear = ran.filter(function (c) {
      return c.instances === 0;
    }).length;

    root.appendChild(
      el("div", { class: "study-line" }, [
        el("div", { class: "study-name", text: (DATA.project || {}).name || "this study" }),
        el("div", {
          class: "study-facts",
          text:
            plural(m.program_count || 0, "program") +
            "  ·  " +
            count(m.total_loc || 0) +
            " lines  ·  " +
            plural(m.permanent_dataset_count || 0, "dataset") +
            " kept  ·  " +
            plural(res.length, "result") +
            " produced",
        }),
      ])
    );

    var how = section("How this study is doing");
    var rows = el("div", { class: "health" });
    rows.appendChild(healthRow("Results you can trace back to source data", traced, res.length));
    rows.appendChild(healthRow("Analysis datasets that have been double-checked", qcDone, qcKeys.length));
    rows.appendChild(healthRow("Results that have been double-checked", checkedResults(), res.length));
    rows.appendChild(healthRow("Checks that came back clear", clear, ran.length));
    how.appendChild(rows);
    how.appendChild(
      el("p", {
        class: "note",
        text:
          "Klew could follow " +
          Math.round((m.resolution_coverage || 0) * 100) +
          "% of the data through this study. What it could not follow is listed at the end.",
      })
    );
    root.appendChild(how);

    var first = section(
      "Three things to look at first",
      "Chosen by what each one does to the study, not by how loud it is."
    );
    first.appendChild(topThree());
    root.appendChild(first);
  }

  /* Exactly three. A list of twenty things to look at first is a list of
   * nothing to look at first. */
  function topThree() {
    var order = { wrong: 0, later: 1, harder: 2 };
    var sev = { Critical: 0, High: 1, Medium: 2, Low: 3, Info: 4 };
    var ranked = PROBLEMS.slice().sort(function (a, b) {
      return order[groupOf(a)] - order[groupOf(b)] || sev[a.severity] - sev[b.severity];
    });

    var host = el("ol", { class: "top-three" });
    if (!ranked.length) {
      host.appendChild(
        el("li", { class: "state ok-strong", text: "Nothing was found that needs attention." })
      );
      return host;
    }

    ranked.slice(0, 3).forEach(function (f) {
      var wheres = (f.instances || []).slice(0, 3).map(function (i) {
        return i.label;
      });
      host.appendChild(
        el("li", {}, [
          el("div", { class: "t3-title", text: f.title }),
          el("div", { class: "t3-why", text: f.remedy || f.detail }),
          wheres.length ? el("div", { class: "t3-where", text: wheres.join("   ·   ") }) : null,
        ])
      );
    });
    return host;
  }

  // ==================================================== What's in this study

  function viewContents(root) {
    var libs = section(
      "Libraries",
      "Every libname this study assigns, and how many datasets Klew found in each."
    );
    libs.appendChild(libraryTable());
    root.appendChild(libs);

    var outs = section(
      "What this study produces",
      "Tables, listings, figures and transfers — and whether the file is actually in the output folder."
    );
    outs.appendChild(resultTable());
    root.appendChild(outs);

    var made = section("What this study is made of");
    made.appendChild(censusTiles());
    root.appendChild(made);
  }

  function libraryTable() {
    var libs = entitiesOf("Library");
    if (!libs.length) return el("p", { class: "state", text: "No data folders were found." });

    var body = el("tbody");
    libs
      .sort(function (a, b) {
        return a.name.localeCompare(b.name);
      })
      .forEach(function (lib) {
        var datasets = entitiesOf("Dataset").filter(function (d) {
          return String(d.name).indexOf(lib.name + ".") === 0;
        }).length;

        var path = pathOf(lib.raw_name);
        var personal = /^[A-Za-z]:\\Users\\|\/home\/|\/Users\//.test(path);

        body.appendChild(
          el("tr", { class: personal ? "flagged" : "" }, [
            el("td", {}, [entityLink(lib, lib.name.toLowerCase())]),
            el("td", { class: "mono", text: path || "—" }),
            el("td", {
              text: datasets ? String(datasets) : "none",
            }),
          ])
        );

        if (personal) {
          body.appendChild(
            el("tr", { class: "flag-note" }, [
              el("td", { colspan: "3" }, [
                el("span", {
                  text:
                    "This folder is on one person's computer. If they leave, or their machine changes, this study will not run.",
                }),
              ]),
            ])
          );
        }
      });

    return el("table", { class: "grid" }, [
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: "libname" }),
          el("th", { text: "Path" }),
          el("th", { text: "Datasets" }),
        ]),
      ]),
      body,
    ]);
  }

  function resultTable() {
    var present = {};
    producedFiles().forEach(function (a) {
      present[stemOf(a.path)] = a.path;
    });

    var body = el("tbody");
    deliverableRows()
      .sort(function (a, b) {
        return a.name.localeCompare(b.name);
      })
      .forEach(function (d) {
        var madeBy = (d.programs || [])
          .map(function (id) {
            return label(byId[id]);
          })
          .join(", ");
        var file = present[stemOf(d.name)];
        var isDataset = d.type === "analysis dataset";

        body.appendChild(
          el("tr", {}, [
            el("td", {}, [entityLink(d.entity, d.name)]),
            el("td", { text: d.type }),
            el("td", { text: madeBy || "—" }),
            el("td", {
              class: file ? "ok" : isDataset ? "" : "bad",
              text: file ? "found" : isDataset ? "kept as data" : "missing",
            }),
          ])
        );
      });

    return el("table", { class: "grid" }, [
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: "Result" }),
          el("th", { text: "Type" }),
          el("th", { text: "Made by" }),
          el("th", { text: "In the folder" }),
        ]),
      ]),
      body,
    ]);
  }

  /* What the study is made of, in words rather than procedure names. A PM does
   * not know what PROC SQL is; "database queries" they understand, and a
   * programmer still recognises it. */

  function censusTiles() {
    var m = DATA.metrics || {};
    var census = m.step_census || {};
    // SAS step names, as written. "database queries" was a translation
    // nobody asked for: PROC SQL is what the programming plan says, and a
    // reader who does not know it is not helped by being told something else.
    var merged = census;

    var host = el("div", { class: "tiles" });
    host.appendChild(
      tile(m.program_count || 0, "programs", count(m.total_loc || 0) + " lines in all")
    );
    host.appendChild(tile(m.macro_count || 0, "macros", "see Building blocks"));
    host.appendChild(
      tile(
        m.permanent_dataset_count || 0,
        "datasets kept",
        (m.work_dataset_count || 0) + " more are temporary"
      )
    );

    Object.keys(merged)
      .map(function (word) {
        return [word, merged[word]];
      })
      .sort(function (a, b) {
        return b[1] - a[1];
      })
      .slice(0, 5)
      .forEach(function (row) {
        host.appendChild(tile(row[1], row[0]));
      });

    return host;
  }

  // ================================================ Where results come from

  /* Dataset and program names exactly as a programmer writes them.
   *
   * `sdtm.lb`, not "standardised data". `13_adam_adlb.sas`, not "the lab
   * program". This is the working vocabulary of everybody who will read the
   * report, the PM included — these names are in every spec, every SAP and
   * every status meeting they already sit in. Only software-engineering
   * jargon was ever the problem. */
  function dsName(entity) {
    if (!entity) return "?";
    return String(entity.name).toLowerCase();
  }

  function progName(entity) {
    if (!entity) return "?";
    return String(entity.raw_name || entity.name).replace(/^.*\//, "");
  }

  function viewLineage(root) {
    var res = results();
    var traced = res.filter(function (d) {
      return d.traceable;
    });

    var head = section(
      "Where results come from",
      "A regulator can ask this about any number in the submission. This is the answer, one step at a time: what went in, what ran, what came out."
    );
    head.appendChild(
      bigFact(
        traced.length + " of " + res.length,
        "results trace all the way back to raw data.",
        traced.length === res.length ? "ok-strong" : "warn-strong"
      )
    );
    root.appendChild(head);

    var unread = unreadInputs();
    if (unread.length) {
      var idle = section(
        "Raw datasets nothing reads",
        "In a library the study opens, and no program here reads them."
      );
      idle.appendChild(
        el(
          "div",
          { class: "linklist" },
          unread.map(function (e) {
            return entityLink(e, dsName(e));
          })
        )
      );
      root.appendChild(idle);
    }

    var chains = section(
      "The chain behind each result",
      "WORK datasets are left out — they are how a program gets from one step to the next, not a step. Where a WORK dataset is the only link, the program is still shown."
    );
    res
      .sort(function (a, b) {
        return a.name.localeCompare(b.name);
      })
      .forEach(function (d) {
        chains.appendChild(chainCard(d));
      });
    root.appendChild(chains);
  }

  /* Raw datasets in a library the study opens that no program reads. Named,
   * because "2 collected datasets are never used" cannot be acted on and
   * `raw.pe`, `raw.conmeds_old` can. */
  function unreadInputs() {
    return entitiesOf("Dataset").filter(function (e) {
      var lib = String(e.name).split(".")[0].toUpperCase();
      if (lib !== "RAW" && lib !== "SRC") return false;
      var read = (edgesTo[e.id] || []).some(function (edge) {
        return edge.kind === "Reads";
      });
      var written = (edgesTo[e.id] || []).some(function (edge) {
        return edge.kind === "Writes";
      });
      return !read && !written;
    });
  }

  function chainCard(d) {
    var host = el("div", { class: "chain" });
    host.appendChild(
      el("div", { class: "chain-head" }, [
        entityLink(d.entity, dsName(d.entity)),
        el("span", { class: "chain-type", text: d.type }),
        el("span", {
          class: "pill " + (d.traceable ? "ok" : "bad"),
          text: d.traceable ? "traced" : "chain breaks",
        }),
      ])
    );

    var steps = d.steps || [];
    if (!steps.length) {
      host.appendChild(
        el("p", { class: "state", text: "No program in this study writes it." })
      );
      return host;
    }

    var table = el("div", { class: "steps" });
    steps.forEach(function (step) {
      var inputs = (step.inputs || [])
        .map(function (id) {
          return dsName(byId[id]);
        })
        .join(", ");

      table.appendChild(
        el("div", { class: "step" }, [
          el("div", { class: "step-in", text: inputs || "—" }),
          el("div", { class: "step-prog" }, [
            entityLink(byId[step.program], progName(byId[step.program])),
          ]),
          el("div", { class: "step-arrow", text: "→" }),
          el("div", { class: "step-out" }, [
            entityLink(byId[step.output], dsName(byId[step.output])),
          ]),
        ])
      );

      /* The break is shown here, in the step where it happens, with the file
       * and line. Reported anywhere else it is a fact about the study; here
       * it is a place to go. */
      if (step.broken) {
        table.appendChild(
          el("div", { class: "step-break" }, [
            el("span", { class: "step-break-name", text: step.broken.raw_text }),
            el("span", { text: " — " + step.broken.why }),
            whereLink(step.broken.at),
          ])
        );
      }
    });

    host.appendChild(table);
    return host;
  }

  // ==================================================== What runs, and when

  var BAND_NOTES = {
    "First, the setup and shared code":
      "Included by the programs below rather than run on their own, so they leave no log of their own.",
    "Not part of the run":
      "In the folder, and nothing runs them. They may be leftovers, or run by hand.",
    "Order could not be worked out":
      "These are part of the run — something calls them — but two files here need each other, so Klew cannot say which comes first.",
  };

  function viewRunOrder(root) {
    var bands = (DATA.run_order || {}).bands || [];

    root.appendChild(
      section(
        "What runs, and when",
        "Grouped by what each part of the run is for. Only the numbered steps had to wait for the one before them."
      )
    );

    if (!bands.length) {
      root.appendChild(el("p", { class: "state", text: "No run order could be worked out." }));
      return;
    }

    bands.forEach(function (band) {
      var host = el("div", { class: "band" + (band.step ? " band-step" : "") });
      host.appendChild(
        el("div", { class: "band-head" }, [
          el("div", { class: "band-title", text: bandTitle(band) }),
          el("div", { class: "band-count", text: plural(band.programs.length, "program") }),
        ])
      );
      host.appendChild(
        el(
          "div",
          { class: "band-items" },
          band.programs.map(function (id) {
            return byId[id] ? entityLink(byId[id]) : null;
          })
        )
      );
      var note = BAND_NOTES[band.title];
      if (note) host.appendChild(el("div", { class: "band-note", text: note }));
      root.appendChild(host);
    });
  }

  /* "Step 2" alone says nothing. Name it by what the programs in it build. */
  function bandTitle(band) {
    if (!band.step) return band.title;
    var stages = {};
    band.programs.forEach(function (id) {
      (edgesFrom[id] || []).forEach(function (e) {
        if (e.kind !== "Writes") return;
        var target = byId[e.to];
        if (!target) return;
        var lib = String(target.name).split(".")[0].toUpperCase();
        if (lib === "SDTM") stages.sdtm = true;
        else if (lib === "ADAM") stages.adam = true;
      });
    });
    if (stages.sdtm && !stages.adam) return band.title + " — build SDTM";
    if (stages.adam && !stages.sdtm) return band.title + " — build ADaM";
    return band.title;
  }

  // ======================================== What breaks if something changes

  function viewImpact(root) {
    root.appendChild(
      section(
        "What breaks if something changes",
        "The question a new data cut raises: if this changes, what has to run again, and which results could move?"
      )
    );

    var ranked = (DATA.impact || [])
      .map(function (i) {
        return {
          entity: byId[i.entity],
          programs: i.downstream_programs || [],
          outputs: i.downstream_outputs || [],
        };
      })
      .filter(function (i) {
        return i.entity && i.programs.length;
      })
      .sort(function (a, b) {
        return b.programs.length - a.programs.length;
      });

    if (!ranked.length) {
      root.appendChild(
        el("p", { class: "state", text: "Nothing here has anything downstream of it." })
      );
      return;
    }

    var picker = section("Pick something");
    var select = el("select", { class: "picker" });
    ranked.forEach(function (row, index) {
      select.appendChild(el("option", { value: String(index), text: row.entity.name }));
    });
    picker.appendChild(select);

    var answer = el("div", { class: "impact-answer" });
    picker.appendChild(answer);
    root.appendChild(picker);

    function show(index) {
      var row = ranked[index];
      answer.textContent = "";
      answer.appendChild(
        el("p", { class: "big-fact" }, [
          el("span", { text: "If " }),
          el("b", { text: row.entity.name }),
          el("span", {
            text:
              " changes, " +
              plural(row.programs.length, "program") +
              " must run again and " +
              plural(row.outputs.length, "result") +
              " could move.",
          }),
        ])
      );

      answer.appendChild(el("h3", { text: "Must run again" }));
      answer.appendChild(
        el(
          "div",
          { class: "linklist" },
          row.programs.map(function (id) {
            return entityLink(byId[id]);
          })
        )
      );

      if (row.outputs.length) {
        answer.appendChild(el("h3", { text: "Results that could move" }));
        answer.appendChild(
          el(
            "div",
            { class: "linklist" },
            row.outputs.map(function (id) {
              return entityLink(byId[id]);
            })
          )
        );
      }
    }

    select.addEventListener("change", function () {
      show(Number(select.value));
    });
    show(0);

    var widest = section(
      "The things with the widest reach",
      "Change one of these and most of the study follows."
    );
    var body = el("tbody");
    ranked.slice(0, 5).forEach(function (row) {
      body.appendChild(
        el("tr", {}, [
          el("td", {}, [entityLink(row.entity)]),
          el("td", { text: plural(row.programs.length, "program") }),
          el("td", { text: plural(row.outputs.length, "result") }),
        ])
      );
    });
    widest.appendChild(
      el("table", { class: "grid" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { text: "Change this…" }),
            el("th", { text: "…and this must run again" }),
            el("th", { text: "Results affected" }),
          ]),
        ]),
        body,
      ])
    );
    root.appendChild(widest);
  }

  // ============================================= What's been double-checked

  function viewQc(root) {
    root.appendChild(
      section(
        "What's been double-checked",
        "In this industry important results are programmed twice by two people and compared. This is what has been checked that way, and what has not."
      )
    );

    var qc = qcByDataset();
    var keys = Object.keys(qc);
    var done = keys.filter(function (k) {
      return qc[k].length > 0;
    });

    var datasets = section("Analysis datasets");
    datasets.appendChild(
      bigFact(
        done.length + " of " + keys.length,
        "have an independent checking program.",
        done.length === keys.length ? "ok-strong" : "warn-strong"
      )
    );

    var list = el("div", { class: "checklist" });
    keys
      .sort(function (a, b) {
        return (byId[a] ? byId[a].name : a).localeCompare(byId[b] ? byId[b].name : b);
      })
      .forEach(function (key) {
        var checkers = qc[key];
        list.appendChild(
          el("div", { class: "check-row" }, [
            el("span", {
              class: "mark " + (checkers.length ? "ok" : "off"),
              text: checkers.length ? "✓" : "—",
            }),
            entityLink(byId[key]),
            el("span", {
              class: "check-by",
              text: checkers.length
                ? "checked by " +
                  checkers
                    .map(function (id) {
                      return label(byId[id]);
                    })
                    .join(", ")
                : "not checked",
            }),
          ])
        );
      });
    datasets.appendChild(list);
    root.appendChild(datasets);

    var res = results();
    var n = checkedResults();
    var outs = section("Results");
    outs.appendChild(
      n === 0
        ? el("p", {
            class: "state warn",
            text:
              "No table, listing or figure has an independent checking program. Each of the " +
              res.length +
              " results this study produces rests on one programmer having been right.",
          })
        : bigFact(n + " of " + res.length, "have one.")
    );
    root.appendChild(outs);

    var independence = section(
      "Are the checks independent?",
      "A check only proves something if the second program was written from scratch. If it was copied from the first, the comparison always passes and proves nothing."
    );
    independence.appendChild(independenceList());
    root.appendChild(independence);
  }

  function independenceList() {
    var host = el("div", { class: "checklist" });
    var flagged = {};

    FINDINGS.filter(function (f) {
      return checkName(f.rule).indexOf("Checking programs that look copied") === 0;
    }).forEach(function (f) {
      var rows = f.instances && f.instances.length ? f.instances : [{ label: f.title }];
      rows.forEach(function (i) {
        flagged[i.label] = true;
        host.appendChild(
          el("div", { class: "check-row" }, [
            el("span", { class: "mark warn", text: "!" }),
            el("span", { text: i.label }),
            el("span", { class: "check-by", text: "worth reviewing" }),
          ])
        );
      });
    });

    programsOf("QC").forEach(function (p) {
      if (flagged[label(p)]) return;
      host.appendChild(
        el("div", { class: "check-row" }, [
          el("span", { class: "mark ok", text: "✓" }),
          entityLink(p),
          el("span", { class: "check-by", text: "looks independent" }),
        ])
      );
    });

    if (!host.children.length) {
      return el("p", { class: "state", text: "This study has no checking programs." });
    }
    return host;
  }

  // ========================================================= Building blocks

  function viewBlocks(root) {
    root.appendChild(
      section(
        "Building blocks",
        "Macros, macro variables and formats, with where each is defined and how often it is used."
      )
    );

    var macros = entitiesOf("Macro");
    var used = macros.filter(function (m) {
      return (edgesTo[m.id] || []).some(function (e) {
        return e.kind === "Calls";
      });
    });

    var m = section("Macros");
    m.appendChild(bigFact(used.length + " of " + macros.length, "are used somewhere in this study."));
    m.appendChild(macroTable(macros));
    root.appendChild(m);

    var formats = entitiesOf("Format");
    if (formats.length) {
      var f = section(
        "Formats",
        "Defined by PROC FORMAT. Two definitions of one format is a real problem: which applies depends on which was loaded last."
      );
      f.appendChild(
        el(
          "div",
          { class: "linklist" },
          formats
            .sort(function (a, b) {
              return a.name.localeCompare(b.name);
            })
            .map(function (e) {
              return entityLink(e);
            })
        )
      );
      root.appendChild(f);
    }

    var vars = entitiesOf("MacroVariable");
    if (vars.length) {
      var v = section(
        "Macro variables",
        "Set by %let or passed as a parameter. One assigned while the job runs cannot be read from the code at all."
      );
      v.appendChild(
        el(
          "div",
          { class: "linklist" },
          vars
            .slice()
            .sort(function (a, b) {
              return a.name.localeCompare(b.name);
            })
            .map(function (e) {
              return entityLink(e);
            })
        )
      );
      root.appendChild(v);
    }
  }

  function macroTable(macros) {
    var body = el("tbody");
    macros
      .slice()
      .sort(function (a, b) {
        return a.name.localeCompare(b.name);
      })
      .forEach(function (macro) {
        var callers = (edgesTo[macro.id] || []).filter(function (e) {
          return e.kind === "Calls";
        }).length;
        body.appendChild(
          el("tr", { class: callers ? "" : "dimmed" }, [
            el("td", {}, [entityLink(macro)]),
            el("td", {
              class: "mono",
              text: macro.defined_at ? fileById[macro.defined_at.file] : "defined elsewhere",
            }),
            el("td", { text: callers ? plural(callers, "place") : "nothing calls it" }),
          ])
        );
      });

    return el("table", { class: "grid" }, [
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: "Name" }),
          el("th", { text: "Defined in" }),
          el("th", { text: "Used by" }),
        ]),
      ]),
      body,
    ]);
  }

  // ===================================================== Things worth fixing

  function viewProblems(root) {
    root.appendChild(
      section("Things worth fixing", "Grouped by what each one does to the study.")
    );

    if (!PROBLEMS.length) {
      root.appendChild(
        el("p", { class: "state ok-strong", text: "Nothing was found that needs fixing." })
      );
    }

    GROUPS.forEach(function (group) {
      var mine = PROBLEMS.filter(function (f) {
        return groupOf(f) === group.id;
      });
      if (!mine.length) return;

      var host = section(group.title, group.blurb);
      host.setAttribute("class", "block group-" + group.id);
      mine.forEach(function (f) {
        host.appendChild(problemCard(f));
      });
      root.appendChild(host);
    });

    var clear = (DATA.checks || []).filter(function (c) {
      return c.ran && c.instances === 0;
    });
    if (clear.length) {
      var good = section(
        "What came back clear",
        "Checked, and nothing found. These are here because a list of only problems tells you what is wrong and never what is right."
      );
      good.appendChild(
        el(
          "div",
          { class: "clearlist" },
          clear
            .sort(function (a, b) {
              return String(a.name).localeCompare(String(b.name));
            })
            .map(function (c) {
              return el("div", { class: "clear-row" }, [
                el("span", { class: "mark ok", text: "✓" }),
                el("span", { text: c.name || c.rule }),
              ]);
            })
        )
      );
      root.appendChild(good);
    }
  }

  function problemCard(f) {
    var host = el("div", { class: "problem" });
    host.appendChild(el("div", { class: "problem-title", text: f.title }));
    host.appendChild(el("div", { class: "problem-detail", text: f.detail }));
    if (f.summary) host.appendChild(el("div", { class: "problem-summary", text: f.summary }));
    if (f.remedy) {
      host.appendChild(
        el("div", { class: "problem-fix" }, [
          el("b", { text: "What to do" }),
          el("span", { text: f.remedy }),
        ])
      );
    }

    var instances = f.instances || [];
    if (instances.length) {
      var list = el("div", { class: "problem-where" });
      var render = function (rows) {
        rows.forEach(function (i) {
          list.appendChild(
            el("div", { class: "where-row" }, [whereLink(i.at), el("span", { text: i.label })])
          );
        });
      };
      render(instances.slice(0, 5));
      if (instances.length > 5) {
        var more = el("button", {
          type: "button",
          class: "more",
          text: "show all " + instances.length,
        });
        more.addEventListener("click", function () {
          list.textContent = "";
          render(instances);
        });
        list.appendChild(more);
      }
      host.appendChild(list);
    } else if ((f.locations || []).length) {
      host.appendChild(el("div", { class: "problem-where" }, [whereLink(f.locations[0])]));
    }

    /* The identifier, for a programmer filing a ticket. Behind a summary so it
     * is available and never in front of a reader who does not want it. */
    var tech = el("details", { class: "tech" });
    tech.appendChild(el("summary", { text: "Technical detail" }));
    tech.appendChild(
      el("div", { class: "tech-body" }, [
        el("div", { text: "Check: " + checkName(f.rule) + "  (" + f.rule + ")" }),
        el("div", { text: "Category: " + f.category + "   Severity: " + f.severity }),
      ])
    );
    host.appendChild(tech);
    return host;
  }

  // ================================================== What Klew couldn't see

  function viewLimits(root) {
    var m = DATA.metrics || {};
    var head = section(
      "What Klew couldn't see",
      "No tool can read everything. This is what Klew could not, so you know what it did not check."
    );
    head.appendChild(
      bigFact(
        Math.round((m.resolution_coverage || 0) * 100) + "%",
        "of the data could be followed through this study."
      )
    );
    root.appendChild(head);

    if (!LIMITS.length) {
      root.appendChild(
        el("p", { class: "state ok-strong", text: "Klew followed everything in this study." })
      );
    } else {
      var host = section("Where it stopped");
      LIMITS.forEach(function (f) {
        host.appendChild(problemCard(f));
      });
      root.appendChild(host);
    }

    var notes = DATA.diagnostics || [];
    if (notes.length) {
      var summary = {};
      notes.forEach(function (n) {
        summary[n.kind] = (summary[n.kind] || 0) + 1;
      });
      var d = section(
        "Notes from reading the files",
        "Constructs Klew met and did not fully understand. Each is a small gap rather than a failure."
      );
      d.appendChild(
        el(
          "div",
          { class: "clearlist" },
          Object.keys(summary)
            .sort()
            .map(function (kind) {
              return el("div", { class: "clear-row" }, [
                el("span", { class: "mark off", text: "·" }),
                el("span", { text: plural(summary[kind], "place") + ": " + humanKind(kind) }),
              ]);
            })
        )
      );
      root.appendChild(d);
    }
  }

  function humanKind(kind) {
    return String(kind)
      .replace(/([a-z])([A-Z])/g, "$1 $2")
      .toLowerCase();
  }

  // ----------------------------------------------------------------- detail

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

  /* Every name on every screen is a link. Nowhere in this report is a name a
   * dead end — "and what about this one?" always has somewhere to go. */
  function entityLink(entity, text) {
    if (!entity) return el("span", { text: text || "?" });
    var node = el("button", { type: "button", class: "elink", text: text || label(entity) });
    node.addEventListener("click", function () {
      openDetail(entity.id);
    });
    return node;
  }

  function whereLink(span) {
    if (!span) return el("span", {});
    var path = fileById[span.file];
    var program = (DATA.entities || []).find(function (e) {
      return e.kind === "Program" && (e.raw_name === path || e.name === String(path).toUpperCase());
    });
    if (!program) return el("span", { class: "where", text: where(span) });

    var node = el("button", { type: "button", class: "where elink", text: where(span) });
    node.addEventListener("click", function () {
      openDetail(program.id);
    });
    return node;
  }

  var ROLE_WORDS = {
    Setup: "libname and study constants",
    MacroLibrary: "macro library",
    Driver: "runs the other programs",
    Production: "production program",
    QC: "QC program",
    Output: "produces a result",
    Adhoc: "a one-off, not part of the run",
    Unclassified: "program",
  };

  function kindWord(entity) {
    if (entity.kind === "Program") return ROLE_WORDS[entity.role] || "program";
    if (entity.kind === "Macro") {
      return entity.is_external ? "macro, defined elsewhere" : "macro";
    }
    if (entity.kind === "Format") return "format";
    if (entity.kind === "MacroVariable") return "macro variable";
    if (entity.kind === "Library") return "libname";
    if (entity.kind === "Output") return "result";
    return String(entity.kind).toLowerCase();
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

  function detailFor(entity, body) {
    if (entity.defined_at) {
      body.appendChild(el("h3", { text: "Where it is" }));
      body.appendChild(el("p", {}, [whereLink(entity.defined_at)]));
    }

    if (entity.resolution && entity.resolution.kind && entity.resolution.kind !== "Literal") {
      body.appendChild(
        el("p", {
          class: "note",
          text:
            "Written in the code as " +
            (entity.raw_name || "?") +
            ". Klew could not work out what that becomes when the job runs, so what follows is what it could follow and no more.",
        })
      );
    }

    var reads = [];
    var writes = [];
    var uses = [];
    (edgesFrom[entity.id] || []).forEach(function (e) {
      var target = byId[e.to];
      if (!target) return;
      if (e.kind === "Reads") reads.push(target);
      else if (e.kind === "Writes") writes.push(target);
      else uses.push(target);
    });
    var upstream = (edgesTo[entity.id] || [])
      .map(function (e) {
        return byId[e.from];
      })
      .filter(Boolean);

    linkList(body, "Reads", reads);
    linkList(body, "Writes", writes);
    linkList(body, "Uses", uses);
    linkList(body, entity.kind === "Program" ? "Run or included by" : "Used by", upstream);

    var m = entity.metrics;
    if (m) {
      body.appendChild(el("h3", { text: "Measured" }));
      body.appendChild(
        plainRows([
          ["Length", plural(m.loc, "line")],
          ["Explanation", m.comment_lines + " of " + m.loc + " lines are comments"],
          ["How complicated the logic is", complexityWord(m.cyclomatic_complexity)],
          ["Deepest nesting", plural(m.max_nesting_depth, "level")],
          ["Used by", plural(m.fan_in, "place")],
        ])
      );
    }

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
      body.appendChild(
        el("p", {
          class: "state ok-strong",
          text: "Nothing to fix — every check that looked at this passed.",
        })
      );
    } else {
      mine.forEach(function (f) {
        body.appendChild(
          el("div", { class: "detail-finding" }, [
            el("div", { class: "df-check", text: checkName(f.rule) }),
            el("p", { class: "df-title", text: f.title }),
            f.remedy ? el("p", { class: "df-why", text: f.remedy }) : null,
          ])
        );
      });
    }

    var impact = (DATA.impact || []).find(function (i) {
      return i.entity === entity.id;
    });
    if (impact && impact.downstream_programs.length) {
      body.appendChild(el("h3", { text: "If this changes" }));
      body.appendChild(
        el("p", {
          text:
            plural(impact.downstream_programs.length, "program") +
            " must run again, and " +
            plural(impact.downstream_outputs.length, "result") +
            " could move.",
        })
      );
      body.appendChild(
        el(
          "div",
          { class: "linklist" },
          impact.downstream_programs.map(function (id) {
            return entityLink(byId[id]);
          })
        )
      );
    }
  }

  /* Complexity as a sentence, not a bare number. `179` means nothing to a
   * reader and invites an argument about the scale; the words say the only
   * thing the number was ever standing in for, and the figure stays for
   * anybody who wants it. */
  function complexityWord(n) {
    if (n >= 100) return "far more involved than most (" + n + " decision points)";
    if (n >= 40) return "more involved than most (" + n + " decision points)";
    if (n >= 15) return "moderate (" + n + " decision points)";
    return "straightforward (" + n + " decision points)";
  }

  function linkList(body, title, list) {
    var unique = {};
    list.filter(Boolean).forEach(function (e) {
      unique[e.id] = e;
    });
    var members = Object.keys(unique).map(function (k) {
      return unique[k];
    });
    if (!members.length) return;
    body.appendChild(el("h3", { text: title }));
    body.appendChild(
      el(
        "div",
        { class: "linklist" },
        members
          .sort(function (a, b) {
            return label(a).localeCompare(label(b));
          })
          .map(function (e) {
            return entityLink(e);
          })
      )
    );
  }

  function plainRows(rows) {
    var host = el("dl", { class: "rows" });
    rows.forEach(function (row) {
      host.appendChild(el("dt", { text: row[0] }));
      host.appendChild(el("dd", { text: row[1] }));
    });
    return host;
  }

  // ------------------------------------------------------------------ mount

  /* Nine screens in four groups, so no single list runs past five. A list
   * longer than that gets scanned instead of read, and every screen here has
   * to be findable rather than swept over. */
  var RAIL = [
    {
      group: "Start",
      views: [{ id: "overview", title: "Overview", build: viewOverview }],
    },
    {
      group: "The study",
      views: [
        { id: "contents", title: "What's in this study", build: viewContents },
        { id: "lineage", title: "Where results come from", build: viewLineage },
        { id: "run", title: "What runs, and when", build: viewRunOrder },
        { id: "impact", title: "What breaks if something changes", build: viewImpact },
      ],
    },
    {
      group: "The evidence",
      views: [
        { id: "qc", title: "What's been double-checked", build: viewQc },
        { id: "blocks", title: "Building blocks", build: viewBlocks },
        { id: "problems", title: "Things worth fixing", build: viewProblems },
      ],
    },
    {
      group: "Limits",
      views: [{ id: "limits", title: "What Klew couldn't see", build: viewLimits }],
    },
  ];

  function allViews() {
    var out = [];
    RAIL.forEach(function (group) {
      group.views.forEach(function (view) {
        out.push(view);
      });
    });
    return out;
  }

  function mount() {
    var app = document.getElementById("app") || document.body;
    app.textContent = "";

    var parts = String(DATA.schema_version || "0.0.0").split(".");
    if (Number(parts[0]) !== SUPPORTED_MAJOR || Number(parts[1]) > SUPPORTED_MINOR) {
      app.appendChild(
        el("p", {
          class: "state bad",
          text:
            "This report was written by a different version of Klew (" +
            DATA.schema_version +
            ") than this viewer understands, so it cannot be displayed. Showing it " +
            "anyway would produce a page that looks authoritative and is wrong.",
        })
      );
      return;
    }

    var shell = el("div", { class: "shell" });
    var rail = el("nav", { class: "rail" });
    var main = el("main", { class: "main" });

    rail.appendChild(
      el("div", { class: "brand" }, [
        el("div", { class: "brand-name", text: "Klew" }),
        el("div", { class: "brand-sub", text: (DATA.project || {}).name || "study report" }),
      ])
    );

    var buttons = {};
    RAIL.forEach(function (group) {
      rail.appendChild(el("div", { class: "rail-group", text: group.group }));
      group.views.forEach(function (view) {
        var button = el("button", { type: "button", class: "rail-item", text: view.title });
        button.addEventListener("click", function () {
          select(view.id);
        });
        buttons[view.id] = button;
        rail.appendChild(button);
      });
    });

    function select(id) {
      var view = allViews().find(function (v) {
        return v.id === id;
      });
      if (!view) return;
      Object.keys(buttons).forEach(function (key) {
        buttons[key].setAttribute("class", "rail-item" + (key === id ? " on" : ""));
      });
      main.textContent = "";
      closeDetail();
      safely(view.build, main);
      main.scrollTop = 0;
    }

    shell.appendChild(rail);
    shell.appendChild(main);
    app.appendChild(shell);

    app.appendChild(
      el("footer", { class: "foot" }, [
        el("span", {
          text:
            "Klew " +
            (DATA.klew_version || "") +
            "  ·  read on " +
            String(DATA.generated_at || "").slice(0, 10) +
            "  ·  code identity " +
            ((DATA.project || {}).code_identity || "not recorded"),
        }),
      ])
    );

    select("overview");
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", mount);
  } else {
    mount();
  }
})();
