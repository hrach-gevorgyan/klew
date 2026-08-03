/* Klew report viewer.
 *
 * Plain JavaScript, no framework, no build step, no network. The audit data is
 * inlined above this script as `window.KLEW_DATA`.
 *
 * Organised around programs rather than around rules. A SAS programmer opening
 * this asks "what is wrong with my code, and what do I do about it" — not
 * "show me every DEAD002". Rule ids are a filter here, never the structure.
 *
 * Two things are kept strictly apart: problems in the code, and things Klew
 * could not work out. Mixing them is what makes a report read as noise.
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

  function plural(n, one, many) {
    return n + " " + (n === 1 ? one : many || one + "s");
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

  function lineOf(span) {
    return span ? "line " + span.line_start : "";
  }

  function isVerified(resolution) {
    var kind = resolution && resolution.kind;
    return kind === "Literal" || kind === "ResolvedMacroVar";
  }

  function baseName(path) {
    var parts = String(path).split("/");
    return parts[parts.length - 1];
  }

  /* Normalisation uppercases everything so `Work.ADSL` and `work.adsl` are
   * one node. Right for the graph, wrong on the page — nobody writes
   * `MACROS/MSTD_SETUP.SAS`. Paths come back as they were typed; dataset names
   * stay normalised, because `ADAM.ADSL` is how a dataset is written in a
   * spec, an SAP and a define.xml. */
  function shortName(entity) {
    if (!entity) return "?";
    if (entity.kind === "Program") return baseName(entity.raw_name || entity.name);
    // An external file is a path someone typed, so it shows as typed. Falling
    // through to `name` shouted MACROS/ARCHIVE_OUTPUTS.SAS at the reader.
    if (entity.kind === "ExternalFile") return entity.raw_name || entity.name;
    if (entity.kind === "Output") return entity.name;
    return isVerified(entity.resolution) ? entity.name : entity.raw_name;
  }

  /* Titles are written to be read in a list, where there is room. The header
   * has one line, so cut at a word boundary rather than mid-name. */
  function shorten(text, limit) {
    var max = limit || 58;
    var s = String(text || "");
    if (s.length <= max) return s;
    var cut = s.slice(0, max);
    var space = cut.lastIndexOf(" ");
    return (space > max / 2 ? cut.slice(0, space) : cut) + "…";
  }

  /* The reason behind most of the unfollowable names, in the words the report
   * uses everywhere else. `Unresolvable` carries a machine reason; the header
   * needs the sentence, not the enum. */
  var REASON_TEXT = {
    RuntimeMacroVariable: "names built while the job runs",
    UnknownMacroVariable: "macro variables Klew never sees set",
    PartiallyResolved: "names only partly known",
    ComputedName: "names computed from data",
  };

  function commonReason(entities) {
    var counts = {};
    entities.forEach(function (e) {
      var key = (e.resolution && (e.resolution.reason || e.resolution.kind)) || "Unknown";
      counts[key] = (counts[key] || 0) + 1;
    });
    var best = null;
    Object.keys(counts).forEach(function (key) {
      if (!best || counts[key] > counts[best]) best = key;
    });
    return REASON_TEXT[best] || "mostly " + best;
  }

  /* Findings split at the top, once. Everything below reads from these. */
  var ALL = DATA.findings || [];
  var PROBLEMS = ALL.filter(function (f) {
    return f.kind !== "Limitation";
  });
  var LIMITS = ALL.filter(function (f) {
    return f.kind === "Limitation";
  });
  /* Accepted findings are still reported, but they are not work. Counting
   * them as outstanding would mean a team that reviews diligently watches its
   * own numbers refuse to improve. */
  var OPEN = PROBLEMS.filter(function (f) {
    return f.status !== "Accepted";
  });
  var ACCEPTED = PROBLEMS.filter(function (f) {
    return f.status === "Accepted";
  });

  var SEVERITIES = ["Critical", "High", "Medium", "Low", "Info"];
  var WEIGHT = { Critical: 40, High: 20, Medium: 8, Low: 3, Info: 1 };

  // ------------------------------------------------------- shared rendering

  /* One problem, written out in full: what, why, where, what to do. This is
   * the unit the whole report is built from, so it exists in exactly one
   * place and both tabs use it. */
  function problemCard(f) {
    var accepted = f.status === "Accepted";
    var card = el("div", { class: "card" + (accepted ? " card-accepted" : "") });

    var head = el("div", { class: "card-head" }, [
      el("span", { class: "sev sev-" + f.severity, text: f.severity }),
      el("h4", { text: f.title }),
    ]);
    // Only worth a badge when it carries information: "new" means nothing
    // without a previous run to be new relative to.
    if (accepted) {
      head.appendChild(el("span", { class: "tag tag-accepted", text: "accepted" }));
    } else if (DATA.comparison && f.status === "New") {
      head.appendChild(el("span", { class: "tag tag-new", text: "new" }));
    }
    card.appendChild(head);

    var loc = f.locations && f.locations[0];
    if (loc) {
      var text = where(loc);
      if (f.locations.length > 1) {
        text += "  and " + plural(f.locations.length - 1, "other place");
      }
      card.appendChild(el("p", { class: "where", text: text }));
    }

    card.appendChild(el("p", { text: f.detail }));

    if (f.remedy) {
      card.appendChild(
        el("p", { class: "remedy" }, [
          el("b", { text: "What to do  " }),
          el("span", { text: f.remedy }),
        ])
      );
    }

    /* An aggregated card lists its occurrences as rows. The snippet is
     * dropped for these: one snippet of seven would be arbitrary, and the
     * rows already give every line to go to. */
    var instances = f.instances || [];
    if (instances.length > 1) {
      /* Grouped by file once any file holds more than one occurrence. Sixteen
       * rows reading `m_legacy.sas:12  %OLD_PCT` say the same filename five
       * times and bury the fact that the whole file is dead. */
      var byFileGroups = [];
      var index = {};
      instances.forEach(function (i) {
        var path = (i.at && fileById[i.at.file]) || "?";
        if (!(path in index)) {
          index[path] = byFileGroups.length;
          byFileGroups.push({ path: path, items: [] });
        }
        byFileGroups[index[path]].items.push(i);
      });

      var grouped = byFileGroups.some(function (g) {
        return g.items.length > 1;
      });

      var rows = el("div", { class: "instances" });
      if (grouped) {
        byFileGroups.forEach(function (g) {
          rows.appendChild(
            el("div", { class: "instance" }, [
              el("span", { class: "where", text: g.path }),
              el("span", { class: "count", text: String(g.items.length) }),
              el("span", {
                text: g.items
                  .map(function (i) {
                    return i.label || "line " + i.at.line_start;
                  })
                  .join(", "),
              }),
            ])
          );
        });
      } else {
        instances.forEach(function (i) {
          rows.appendChild(
            el("div", { class: "instance" }, [
              el("span", { class: "where", text: where(i.at) }),
              el("span", { text: i.label || "" }),
            ])
          );
        });
      }
      card.appendChild(rows);

      /* The conclusion the rows add up to, where the rule has one. This is
       * the line a reader acts on — "retire this file" rather than "here are
       * sixteen macros". */
      if (f.summary) {
        card.appendChild(el("p", { class: "summary", text: f.summary }));
      }
    } else {
      if (f.snippet) {
        card.appendChild(el("pre", { text: f.snippet }));
      }
      if (f.locations && f.locations.length > 1) {
        card.appendChild(
          el("p", {
            class: "where",
            text: "Also at: " + f.locations.slice(1).map(where).join(", "),
          })
        );
      }
    }

    if (accepted && f.acceptance) {
      card.appendChild(
        el("div", { class: "accepted-box" }, [
          el("p", {}, [
            el("b", { text: "Reviewed and accepted. " }),
            el("span", { text: f.acceptance.reason }),
          ]),
          el("p", {
            class: "where",
            text: f.acceptance.who + " · " + f.acceptance.date,
          }),
        ])
      );
    } else if (f.key) {
      /* The step that decides whether this tool survives. A lead who wants to
       * say "we know, it's fine" must not have to hand-write TOML and get the
       * key subtly wrong — that friction is why suppression files go unused
       * and why reports stop being read. */
      card.appendChild(
        el("details", { class: "accept" }, [
          el("summary", { text: "Accept this — we know, it's fine" }),
          el("p", {
            class: "facts",
            text:
              "Paste into klew-baseline.toml beside the project, fill in the " +
              "three blanks, and commit it. Klew will keep reporting this, " +
              "marked as accepted with your reason — it is never hidden.",
          }),
          copyableBlock(
            "klew-baseline.toml entry",
            [
              "[[accepted]]",
              'key    = "' + f.key + '"',
              'reason = ""   # required — why this is acceptable for this study',
              'who    = ""   # required',
              'date   = ""   # required',
            ]
          ),
        ])
      );
    }

    card.appendChild(
      el("p", { class: "rule", text: f.rule + " · " + f.category })
    );
    return card;
  }

  // -------------------------------------------------------------- programs

  /* The default view. Programs, the ones needing most attention first, each
   * opening to the actual problems in it. */

  function programsWithProblems() {
    var byFile = {};
    (DATA.files || []).forEach(function (f) {
      byFile[f.id] = {
        path: f.path,
        file: f.id,
        problems: [],
        limits: [],
        accepted: [],
      };
    });

    OPEN.forEach(function (f) {
      var loc = f.locations && f.locations[0];
      if (loc && byFile[loc.file]) byFile[loc.file].problems.push(f);
    });
    ACCEPTED.forEach(function (f) {
      var loc = f.locations && f.locations[0];
      if (loc && byFile[loc.file]) byFile[loc.file].accepted.push(f);
    });
    LIMITS.forEach(function (f) {
      var loc = f.locations && f.locations[0];
      if (loc && byFile[loc.file]) byFile[loc.file].limits.push(f);
    });

    (DATA.entities || []).forEach(function (e) {
      if (e.kind !== "Program") return;
      Object.keys(byFile).forEach(function (id) {
        if (byFile[id].path === e.raw_name || byFile[id].path === e.name) {
          if (e.metrics) byFile[id].metrics = e.metrics;
          byFile[id].entity = e.id;
          byFile[id].role = e.role || null;
        }
      });
    });

    var list = Object.keys(byFile).map(function (id) {
      return byFile[id];
    });

    list.forEach(function (p) {
      p.attention = p.problems.reduce(function (sum, f) {
        return sum + (WEIGHT[f.severity] || 1);
      }, 0);
      p.problems.sort(function (a, b) {
        return (WEIGHT[b.severity] || 0) - (WEIGHT[a.severity] || 0);
      });
    });

    /* Worst single problem first, then volume. Sorting on the total alone put
     * a program with five Mediums above one with a Critical — and a Critical
     * is the only thing Klew says that means the numbers may be wrong. It has
     * to be the first row, however tidy the rest of that file is. */
    list.forEach(function (p) {
      p.worst = p.problems.reduce(function (w, f) {
        return Math.max(w, WEIGHT[f.severity] || 0);
      }, 0);
    });

    list.sort(function (a, b) {
      if (b.worst !== a.worst) return b.worst - a.worst;
      if (b.attention !== a.attention) return b.attention - a.attention;
      return a.path.localeCompare(b.path);
    });
    return list;
  }

  /* A word, not a number. The score exists to order the list; showing it
   * invites someone to argue about whether 41.6 is bad, which is not a
   * question the score can answer. */
  function verdictOf(program) {
    var worst = program.problems.reduce(function (w, f) {
      return Math.max(w, WEIGHT[f.severity] || 0);
    }, 0);
    if (!program.problems.length) return { word: "Looks fine", cls: "ok" };
    // Critical gets its own word. It is reserved for findings that mean the
    // output may be wrong, and it must not read the same as a documentation gap.
    if (worst >= WEIGHT.Critical) return { word: "Results at risk", cls: "crit" };
    if (worst >= WEIGHT.High) return { word: "Needs attention", cls: "bad" };
    if (worst >= WEIGHT.Medium) return { word: "Worth a look", cls: "mid" };
    return { word: "Minor points", cls: "ok" };
  }

  /* Metrics in words. `cx 34 / cmt 3% / fan-in 5` is a memory aid for whoever
   * wrote the tool; this is a sentence for whoever has to read the code. */
  function describeMetrics(m) {
    if (!m) return null;
    var bits = [];
    bits.push(plural(m.loc, "line") + " of code");
    bits.push("branches in " + plural(m.cyclomatic_complexity, "place"));
    bits.push(Math.round(m.comment_ratio * 100) + "% comments");
    if (m.fan_in > 0) {
      bits.push("used by " + plural(m.fan_in, "other place"));
    }
    return bits.join(" · ");
  }

  function renderPrograms(root) {
    var programs = programsWithProblems();

    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "Every program Klew read, the ones with the most to fix first. " +
          "Click a row to see the problems in it and what to do about each.",
      })
    );

    var onlyProblems = el("input", { type: "checkbox", id: "onlyprob" });
    onlyProblems.checked = true;
    var search = el("input", { type: "search", placeholder: "program name" });
    var count = el("span", { class: "rule" });

    root.appendChild(
      el("div", { class: "filters" }, [
        el("label", { text: "Hide programs with nothing to fix" }, [onlyProblems]),
        el("label", { text: "Find" }, [search]),
        count,
      ])
    );

    var host = el("div");
    root.appendChild(host);

    function draw() {
      host.textContent = "";
      var term = search.value.trim().toLowerCase();
      var shown = programs.filter(function (p) {
        if (onlyProblems.checked && !p.problems.length) return false;
        if (term && p.path.toLowerCase().indexOf(term) === -1) return false;
        return true;
      });

      count.textContent =
        shown.length + " of " + plural(programs.length, "program") + " shown";

      if (!shown.length) {
        host.appendChild(
          el("p", {
            class: "empty",
            text: programs.length
              ? "Nothing matches. Every program here is clean."
              : "No programs in this report.",
          })
        );
        return;
      }

      shown.forEach(function (p) {
        var verdict = verdictOf(p);

        var summary =
          p.problems.length === 0
            ? "Nothing to fix"
            : plural(p.problems.length, "thing") + " to look at";
        if (p.accepted.length) {
          summary += " · " + p.accepted.length + " accepted";
        }
        if (p.limits.length) {
          summary += " · " + plural(p.limits.length, "gap") + " Klew could not follow";
        }

        var row = el("div", { class: "prog-row" }, [
          el("span", { class: "verdict v-" + verdict.cls, text: verdict.word }),
          el("span", { class: "prog-name", text: p.path }),
          el("span", { class: "prog-sum", text: summary }),
        ]);

        var body = el("div", { class: "prog-body", hidden: "hidden" });

        var ROLE_LABEL = {
          Setup: "Setup",
          MacroLibrary: "Macro library",
          Driver: "Driver",
          Production: "Production",
          QC: "QC",
          Output: "Output",
          Adhoc: "Ad hoc — no driver runs it",
          Unclassified: "Klew could not tell what this is for",
        };

        var described = describeMetrics(p.metrics);
        var facts = [];
        if (p.role) facts.push(ROLE_LABEL[p.role] || p.role);
        if (described) facts.push(described);
        if (facts.length) {
          body.appendChild(el("p", { class: "facts", text: facts.join("  ·  ") }));
        }

        if (p.problems.length) {
          p.problems.forEach(function (f) {
            body.appendChild(problemCard(f));
          });
        } else {
          body.appendChild(
            el("p", {
              class: "empty",
              text: "No problems found in this program.",
            })
          );
        }

        if (p.accepted.length) {
          body.appendChild(
            el("details", {}, [
              el("summary", {
                text:
                  plural(p.accepted.length, "thing") +
                  " reviewed and accepted for this program",
              }),
              (function () {
                var wrap = el("div");
                p.accepted.forEach(function (f) {
                  wrap.appendChild(problemCard(f));
                });
                return wrap;
              })(),
            ])
          );
        }

        if (p.limits.length) {
          body.appendChild(
            el("details", {}, [
              el("summary", {
                text:
                  plural(p.limits.length, "thing") +
                  " in this program Klew could not follow",
              }),
              (function () {
                var wrap = el("div");
                p.limits.forEach(function (f) {
                  wrap.appendChild(problemCard(f));
                });
                return wrap;
              })(),
            ])
          );
        }

        row.addEventListener("click", function () {
          if (body.hasAttribute("hidden")) body.removeAttribute("hidden");
          else body.setAttribute("hidden", "hidden");
        });

        host.appendChild(el("div", { class: "prog" }, [row, body]));
      });
    }

    onlyProblems.addEventListener("change", draw);
    search.addEventListener("input", draw);
    draw();
  }

  // -------------------------------------------------------------- problems

  /* The same problems, flat and filterable — for working through a cleanup
   * by kind rather than by file. */
  function renderProblems(root) {
    var state = { severity: "", rule: "", text: "" };

    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "The same problems as the programs tab, listed flat. Useful when " +
          "you want to fix one kind of thing everywhere at once.",
      })
    );

    var severity = el("select");
    severity.appendChild(el("option", { value: "", text: "Any severity" }));
    SEVERITIES.forEach(function (s) {
      if (PROBLEMS.some(function (f) { return f.severity === s; })) {
        severity.appendChild(el("option", { value: s, text: s }));
      }
    });

    var rules = {};
    PROBLEMS.forEach(function (f) {
      rules[f.rule] = f.title;
    });

    var rule = el("select");
    rule.appendChild(el("option", { value: "", text: "Any kind of problem" }));
    Object.keys(rules).sort().forEach(function (r) {
      var n = PROBLEMS.filter(function (f) { return f.rule === r; }).length;
      rule.appendChild(el("option", { value: r, text: r + " (" + n + ")" }));
    });

    var search = el("input", { type: "search", placeholder: "text or file name" });
    var count = el("span", { class: "rule" });

    root.appendChild(
      el("div", { class: "filters" }, [
        el("label", { text: "Severity" }, [severity]),
        el("label", { text: "Kind" }, [rule]),
        el("label", { text: "Search" }, [search]),
        count,
      ])
    );

    var host = el("div");
    root.appendChild(host);

    function matches(f) {
      if (state.severity && f.severity !== state.severity) return false;
      if (state.rule && f.rule !== state.rule) return false;
      if (state.text) {
        var haystack = (
          f.title + " " + f.detail + " " + (f.remedy || "") + " " +
          f.rule + " " + where(f.locations && f.locations[0])
        ).toLowerCase();
        if (haystack.indexOf(state.text.toLowerCase()) === -1) return false;
      }
      return true;
    }

    function draw() {
      host.textContent = "";
      var shown = PROBLEMS.filter(matches);
      count.textContent =
        shown.length + " of " + plural(PROBLEMS.length, "problem");

      if (!shown.length) {
        host.appendChild(
          el("p", {
            class: "empty",
            text: PROBLEMS.length
              ? "Nothing matches these filters."
              : "Klew found no problems in this codebase.",
          })
        );
        return;
      }
      shown.forEach(function (f) {
        host.appendChild(problemCard(f));
      });
    }

    severity.addEventListener("change", function () { state.severity = severity.value; draw(); });
    rule.addEventListener("change", function () { state.rule = rule.value; draw(); });
    search.addEventListener("input", function () { state.text = search.value; draw(); });
    draw();
  }

  // --------------------------------------------------------- deliverables

  /* What the study is actually for. Everything else in this report is about
   * the machinery; this is the product. */
  function renderDeliverables(root) {
    /* Read from the contract rather than recomputed here. `traceable` and
     * `worst_resolution` are the audit answer, and a viewer that worked them
     * out separately could disagree with audit.json — which is the one thing
     * a report used as evidence must never do. */
    var deliverables = DATA.deliverables || [];
    var outputs = deliverables
      .map(function (d) {
        var e = entityById[d.output];
        return e ? Object.assign({}, e, { _d: d }) : null;
      })
      .filter(Boolean);

    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "The tables, listings and figures this study produces, and what each " +
          "one is built from. Klew finds these from ODS destinations, PROC " +
          "EXPORT, and any output macros named in klew.toml.",
      })
    );

    if (!outputs.length) {
      root.appendChild(
        el("div", { class: "callout" }, [
          el("p", {
            text:
              "No deliverables found. Klew recognises `ods rtf file=`, `ods " +
              "pdf file=`, `proc export outfile=` and similar on its own. If " +
              "this study produces its outputs through a wrapper macro, tell " +
              "Klew which one and which argument names the file:",
          }),
          el("pre", {
            class: "copyable",
            text:
              "[[outputs.macros]]\n" +
              'name       = "export_rtf"\n' +
              'file_param = "file"\n' +
              'kind       = "rtf"',
          }),
        ])
      );
      return;
    }

    /* Order comes from audit.json — shipped files first, then terminal
     * datasets — and re-sorting here by name would throw that away. */

    var host = el("div");
    root.appendChild(host);

    outputs.forEach(function (out) {
      var links = out._d.chain || [];
      var programs = (out._d.programs || [])
        .map(function (id) { return entityById[id]; })
        .filter(Boolean);
      var traceable = out._d.traceable;

      /* The chain, one line per step back, sources at a step on one line.
       * `ADAM.ADAE  <-  SDTM.AE  <-  RAW.AE` is the sentence this screen
       * exists to let someone read aloud. */
      var depths = [];
      links.forEach(function (link) {
        var slot = depths[link.depth] || (depths[link.depth] = []);
        var e = entityById[link.entity];
        if (e) slot.push(e);
      });
      /* Three names a step, then a count. The full list is one click away in
       * the body. A study lead's tables all depend on ADSL, and ADSL reads
       * half the SDTM domains, so a step legitimately has seven sources —
       * accurate, and unreadable on one line. Dropping them would make the
       * chain a lie, so the row summarises and the detail stays below. */
      var steps = depths.filter(Boolean).map(function (group) {
        var names = group.map(shortName).sort();
        if (names.length <= 3) return names.join(", ");
        return names.slice(0, 3).join(", ") + " +" + (names.length - 3);
      });

      var row = el("div", { class: "prog-row" }, [
        el("span", {
          class: "verdict " + (traceable ? "v-ok" : "v-bad"),
          text: traceable ? "Traced to source" : "Not traceable",
        }),
        el("span", { class: "prog-name", text: out.name }),
        el("span", {
          class: "prog-sum chain-line",
          text: steps.length
            ? steps.join("  ←  ")
            : "nothing upstream — this is a starting point",
        }),
      ]);

      var body = el("div", { class: "prog-body", hidden: "hidden" });

      if (!traceable) {
        var callout = el("div", { class: "callout" }, [
          el("p", {
            text:
              "The chain to this deliverable runs through a name Klew could " +
              "not work out, so it cannot be traced back to raw data from " +
              "the source alone. The data flow is real — this says only that " +
              "static analysis cannot prove where it comes from. If someone " +
              "needs it proven, the answer is a log from a real run.",
          }),
        ]);
        /* The line to open. "Not traceable" on its own gives a reader
         * nowhere to go. */
        if (out._d.break_point) {
          callout.appendChild(
            el("p", { class: "where", text: "Chain stops at " + where(out._d.break_point) })
          );
        }
        body.appendChild(callout);
      }

      if (!isVerified(out.resolution)) {
        body.appendChild(
          el("p", {
            class: "facts",
            text:
              "Written in the code as " + out.raw_name + " — the name is " +
              "assembled at run time, so this is Klew's best reading of it.",
          })
        );
      }

      var chain = [];
      chain.push("Provenance of " + out.name);
      chain.push("Project: " + DATA.project.name);
      if (DATA.project.code_identity) {
        chain.push("Code identity: " + DATA.project.code_identity);
      }
      chain.push("");
      chain.push("Produced by:");
      programs
        .map(shortName)
        .sort()
        .forEach(function (n) { chain.push("    " + n); });
      chain.push("");
      chain.push("Back to the study's inputs:");
      chain.push("    " + shortName(out));
      depths.forEach(function (group, depth) {
        if (!group) return;
        group
          .map(function (d) {
            return shortName(d) + (isVerified(d.resolution) ? "" : "   [name not verifiable]");
          })
          .sort()
          .forEach(function (n) {
            chain.push("    " + new Array(depth + 1).join("  ") + "<- " + n);
          });
      });

      if (!traceable) {
        chain.push("");
        chain.push(
          "NOT TRACEABLE: a name on this chain is built while the job runs, so " +
          "this is Klew's best reading of the source and is not complete " +
          "evidence on its own."
        );
        if (out._d.break_point) {
          chain.push("Chain stops at " + where(out._d.break_point));
        }
      } else {
        chain.push("");
        chain.push("Every name on this chain resolved from the source.");
      }

      body.appendChild(copyableBlock("Full chain back to the study's inputs", chain));

      row.addEventListener("click", function () {
        if (body.hasAttribute("hidden")) body.removeAttribute("hidden");
        else body.setAttribute("hidden", "hidden");
      });

      host.appendChild(el("div", { class: "prog" }, [row, body]));
    });
  }

  /* Which produced datasets nobody independently checks. In a regulated shop
   * this is often the most useful thing Klew can say: not "is the code tidy"
   * but "which of the things we are about to ship has nobody verified". */
  function renderQcCoverage(root) {
    var coverage = DATA.qc_coverage || [];

    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "Datasets this study produces, and whether an independent program " +
          "checks each one. A dataset counts as checked when a QC program " +
          "writes its own version of it — which is what double programming " +
          "produces. Reading a dataset is not checking it.",
      })
    );

    if (!coverage.length) {
      root.appendChild(
        el("div", { class: "callout" }, [
          el("p", {
            text:
              "Klew found no QC programs, so it has nothing to report here. " +
              "It detects PROC COMPARE on its own; if this study marks QC by " +
              "library or by naming convention, tell it which in klew.toml:",
          }),
          el("pre", {
            class: "copyable",
            text:
              "[roles]\n" +
              'qc_libraries = ["qc"]\n' +
              'qc_patterns  = ["qc_"]',
          }),
        ])
      );
      return;
    }

    var unchecked = coverage.filter(function (c) {
      return !c.qc_programs.length;
    });

    var stats = el("div", { class: "stats inline" });
    function stat(value, label, warn) {
      stats.appendChild(
        el("div", { class: "stat" + (warn ? " warn" : "") }, [
          el("b", { text: String(value) }),
          el("span", { text: label }),
        ])
      );
    }
    stat(coverage.length - unchecked.length, "checked");
    stat(unchecked.length, "not checked", unchecked.length > 0);
    root.appendChild(stats);

    var body = el("tbody");
    // Unchecked first: that is the list someone has to do something about.
    coverage
      .slice()
      .sort(function (a, b) {
        var d = a.qc_programs.length - b.qc_programs.length;
        if (d !== 0) return d;
        var an = entityById[a.dataset], bn = entityById[b.dataset];
        return (an ? an.name : "").localeCompare(bn ? bn.name : "");
      })
      .forEach(function (c) {
        var dataset = entityById[c.dataset];
        var by = c.qc_programs
          .map(function (id) { return shortName(entityById[id]); })
          .join(", ");

        body.appendChild(
          el("tr", {}, [
            el("td", { class: "where", text: dataset ? dataset.name : "?" }),
            el("td", {}, [
              el("span", {
                class: "verdict " + (by ? "v-ok" : "v-bad"),
                text: by ? "Checked" : "No QC found",
              }),
            ]),
            el("td", { text: by || "" }),
          ])
        );
      });

    root.appendChild(
      el("table", {}, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { text: "Dataset" }),
            el("th", { text: "" }),
            el("th", { text: "Checked by" }),
          ]),
        ]),
        body,
      ])
    );
  }

  function kindLabel(entity) {
    // The raw name usually carries the extension; fall back to the entity name.
    var hint = (entity.raw_name || entity.name).toLowerCase();
    if (hint.indexOf(".rtf") !== -1) return "RTF";
    if (hint.indexOf(".pdf") !== -1) return "PDF";
    if (hint.indexOf(".xls") !== -1) return "EXCEL";
    if (hint.indexOf(".csv") !== -1) return "CSV";
    if (hint.indexOf(".htm") !== -1) return "HTML";
    return "OUTPUT";
  }

  // --------------------------------------------------------------- impact

  /* Both edge kinds are stored program -> dataset. Walking forward from a
   * dataset gives the programs that read it, then what those programs write,
   * and so on; backward is the mirror. These mirror `ProjectGraph::trace` in
   * klew-graph deliberately — if one changes, the other must. */
  function walkLineage(startId, forward) {
    var edges = DATA.edges || [];
    var seen = {};
    seen[startId] = true;
    var queue = [startId];
    var out = [];

    while (queue.length) {
      var current = queue.pop();
      edges.forEach(function (e) {
        var next = null;
        if (forward) {
          if (e.kind === "Reads" && e.to === current) next = e.from;
          else if (e.kind === "Writes" && e.from === current) next = e.to;
        } else {
          if (e.kind === "Writes" && e.to === current) next = e.from;
          else if (e.kind === "Reads" && e.from === current) next = e.to;
        }
        if (next !== null && next !== undefined && !seen[next]) {
          seen[next] = true;
          out.push(next);
          queue.push(next);
        }
      });
    }
    return out;
  }

  function entitiesOfKind(ids, kind) {
    return ids
      .map(function (id) { return entityById[id]; })
      .filter(function (e) { return e && e.kind === kind; });
  }

  /* Waves from the report, narrowed to the programs actually affected. The
   * wave structure is kept so the answer stays "these can go together, then
   * these" rather than collapsing to a flat list. */
  function reRunWaves(affectedProgramIds) {
    var want = {};
    affectedProgramIds.forEach(function (id) { want[id] = true; });
    var order = DATA.run_order || { waves: [], undetermined: [] };

    var waves = (order.waves || [])
      .map(function (wave) { return wave.filter(function (id) { return want[id]; }); })
      .filter(function (wave) { return wave.length; });

    var undetermined = (order.undetermined || []).filter(function (id) {
      return want[id];
    });
    return { waves: waves, undetermined: undetermined };
  }

  /* A block of plain text the reader can select and paste into a validation
   * document or a change-control form. The report is the wrong shape to paste;
   * this is the shape those documents want. */
  function copyableBlock(title, lines) {
    var pre = el("pre", { class: "copyable", text: lines.join("\n") });
    var button = el("button", { type: "button", class: "mini", text: "Select all" });
    button.addEventListener("click", function () {
      var range = document.createRange();
      range.selectNodeContents(pre);
      var selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
    });
    return el("div", { class: "copyblock" }, [
      el("div", { class: "copyhead" }, [el("b", { text: title }), button]),
      pre,
    ]);
  }

  function renderImpact(root) {
    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "Pick a deliverable, program or dataset. Klew follows the dependency " +
          "graph both ways: what it needs to exist first, and what stops being " +
          "trustworthy if it changes. Use it before a spec change, and to " +
          "evidence where a number came from.",
      })
    );

    // Deliverables first: "what feeds Table 14.2.1" is the commonest question
    // this view exists to answer.
    var order = { Output: 0, Program: 1, Dataset: 2 };
    var choices = (DATA.entities || [])
      .filter(function (e) {
        return order[e.kind] !== undefined;
      })
      .sort(function (a, b) {
        if (a.kind !== b.kind) return order[a.kind] - order[b.kind];
        return a.name.localeCompare(b.name);
      });

    var picker = el("select");
    picker.appendChild(el("option", { value: "", text: "Choose a deliverable, program or dataset…" }));
    choices.forEach(function (e) {
      var prefix =
        e.kind === "Output" ? "deliverable  " : e.kind === "Program" ? "program  " : "dataset  ";
      picker.appendChild(
        el("option", { value: String(e.id), text: prefix + shortName(e) })
      );
    });

    root.appendChild(el("div", { class: "filters" }, [el("label", { text: "Subject" }, [picker])]));

    var host = el("div");
    root.appendChild(host);

    function draw() {
      host.textContent = "";
      var id = picker.value === "" ? null : Number(picker.value);
      if (id === null || !entityById[id]) {
        host.appendChild(
          el("p", {
            class: "empty",
            text: "Choose something above to see what depends on it.",
          })
        );
        return;
      }

      var subject = entityById[id];
      var downstream = walkLineage(id, true);
      var upstream = walkLineage(id, false);

      var affectedPrograms = entitiesOfKind(downstream, "Program");
      var affectedDatasets = entitiesOfKind(downstream, "Dataset");
      var sourceDatasets = entitiesOfKind(upstream, "Dataset");
      var sourcePrograms = entitiesOfKind(upstream, "Program");

      // ---- what changes if this changes
      host.appendChild(el("h3", { text: "If " + shortName(subject) + " changes" }));

      if (!downstream.length) {
        host.appendChild(
          el("p", {
            class: "empty",
            text:
              "Nothing downstream. Either this is a final deliverable, or " +
              "nothing in the scanned code reads it.",
          })
        );
      } else {
        host.appendChild(
          el("p", {
            text:
              plural(affectedPrograms.length, "program") +
              " and " +
              plural(affectedDatasets.length, "dataset") +
              " sit downstream. Their output cannot be assumed unchanged until " +
              "they are re-run and re-checked.",
          })
        );

        var rerun = reRunWaves(
          affectedPrograms.map(function (e) { return e.id; })
        );
        var lines = [];
        rerun.waves.forEach(function (wave, i) {
          lines.push("Step " + (i + 1) + ":");
          wave
            .map(function (w) { return shortName(entityById[w]); })
            .sort()
            .forEach(function (n) { lines.push("    " + n); });
        });
        if (rerun.undetermined.length) {
          lines.push("Order undetermined (circular dependency):");
          rerun.undetermined.forEach(function (w) {
            lines.push("    " + shortName(entityById[w]));
          });
        }
        if (lines.length) {
          host.appendChild(
            copyableBlock(
              "Re-run in this order — programs on the same step are independent",
              lines
            )
          );
        }

        if (affectedDatasets.length) {
          host.appendChild(
            el("details", {}, [
              el("summary", {
                text: plural(affectedDatasets.length, "affected dataset"),
              }),
              el("p", {
                class: "facts",
                text: affectedDatasets.map(shortName).sort().join(", "),
              }),
            ])
          );
        }
      }

      // ---- where it came from
      host.appendChild(el("h3", { text: "Where " + shortName(subject) + " comes from" }));

      if (!upstream.length) {
        host.appendChild(
          el("p", {
            class: "empty",
            text:
              "Nothing upstream in the scanned code — this is a starting input " +
              "to the study.",
          })
        );
      } else {
        var chain = [];
        chain.push("Provenance of " + shortName(subject));
        chain.push("Project: " + DATA.project.name);
        chain.push("");
        chain.push("Built by:");
        sourcePrograms
          .map(function (e) { return shortName(e); })
          .sort()
          .forEach(function (n) { chain.push("    " + n); });
        chain.push("");
        chain.push("From data:");
        sourceDatasets
          .map(function (e) {
            return shortName(e) + (isVerified(e.resolution) ? "" : "   [name not verifiable]");
          })
          .sort()
          .forEach(function (n) { chain.push("    " + n); });

        var unverified = sourceDatasets.filter(function (e) {
          return !isVerified(e.resolution);
        }).length;
        if (unverified) {
          chain.push("");
          chain.push(
            "Note: " + unverified + " name(s) above are assembled while the job " +
            "runs, so this chain is not complete evidence on its own."
          );
        }

        host.appendChild(
          copyableBlock(
            plural(sourcePrograms.length, "program") + " and " +
              plural(sourceDatasets.length, "dataset") + " upstream",
            chain
          )
        );
      }
    }

    picker.addEventListener("change", draw);
    draw();
  }

  // ------------------------------------------------------------- run order

  function renderRunOrder(root) {
    var order = DATA.run_order || { waves: [], undetermined: [] };

    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "The order the study runs in, grouped by what each program is for. " +
          "Setup, macro libraries and the driver sit outside the waves; the " +
          "waves are the analysis programs, worked out from which one writes " +
          "the data another reads. Programs in the same wave do not depend " +
          "on each other.",
      })
    );

    if (!order.waves.length && !order.undetermined.length) {
      root.appendChild(
        el("p", { class: "empty", text: "No program dependencies were found." })
      );
      return;
    }

    /* By role, not as flat waves. A wave containing the macro library, four
     * SDTM programs and the driver itself is technically true and tells a
     * lead nothing — the driver does not run "alongside" the programs it
     * runs. Setup, macros and the driver come out of the waves entirely;
     * QC and outputs get their own bands after them, which is the order a
     * study actually executes in. */
    function roleOf(id) {
      var e = entityById[id];
      return (e && e.role) || "Unclassified";
    }

    var band = function (role) {
      return (DATA.entities || [])
        .filter(function (e) { return e.kind === "Program" && e.role === role; })
        .map(function (e) { return shortName(e); })
        .sort();
    };

    var lines = [];
    function push(label, names) {
      if (!names.length) return;
      lines.push(label);
      names.forEach(function (n) { lines.push("    " + n); });
      lines.push("");
    }

    push("Setup", band("Setup"));

    /* Collapsed to a count. Eleven filenames is noise on a screen answering
     * "what runs when" — macro libraries are loaded, not run, and which file
     * a macro lives in is a question for the Programs list. */
    var libFiles = band("MacroLibrary");
    if (libFiles.length) {
      var macroCount = (DATA.entities || []).filter(function (e) {
        return e.kind === "Macro" && !e.is_external;
      }).length;
      lines.push("Macro library");
      lines.push(
        "    " + plural(libFiles.length, "file") + ", " + plural(macroCount, "macro")
      );
      lines.push("");
    }

    // Waves over the analysis programs only.
    var wave = 0;
    order.waves.forEach(function (members) {
      var production = members
        .filter(function (id) { return roleOf(id) === "Production"; })
        .map(function (id) { return shortName(entityById[id]); })
        .sort();
      if (!production.length) return;
      wave += 1;
      push("Wave " + wave, production);
    });

    push("Outputs", band("Output"));
    push("QC", band("QC"));

    /* The driver goes last, not first. It has no data dependencies, so a
     * topological sort puts it in wave 0 alongside the programs it runs —
     * true and backwards. What a reader wants from it is coverage: how much
     * of the study above does one command actually run. */
    var drivers = (DATA.entities || []).filter(function (e) {
      return e.kind === "Program" && e.role === "Driver";
    });
    drivers.forEach(function (driver) {
      var runs = {};
      (DATA.edges || []).forEach(function (edge) {
        var target = entityById[edge.to];
        if (edge.from === driver.id && target && target.kind === "Program") {
          runs[edge.to] = true;
        }
      });
      /* Counted against the programs actually listed above — macro libraries
       * are collapsed to a count and are loaded rather than run, so including
       * them makes the driver look like it misses twelve programs when it
       * misses one. This number has to agree with the "Not reached" band
       * directly below it. */
      var programs = (DATA.entities || []).filter(function (e) {
        return (
          e.kind === "Program" &&
          e.role !== "Driver" &&
          e.role !== "MacroLibrary"
        );
      }).length;
      lines.push("Driver");
      lines.push(
        "    " +
          shortName(driver) +
          " — runs " +
          Object.keys(runs).length +
          " of the " +
          programs +
          " above"
      );
      lines.push("");
    });

    push("Not reached by any driver", band("Adhoc"));
    push("Unclassified — Klew could not tell", band("Unclassified"));

    root.appendChild(copyableBlock("Execution order by role", lines));

    if (order.undetermined.length) {
      root.appendChild(el("h3", { text: "Programs with no safe position" }));
      root.appendChild(
        el("p", {
          text:
            "These depend on each other in a loop, so there is no order that " +
            "satisfies all of them. Whichever runs first reads data the other " +
            "has not written yet. This is worth resolving before it decides a " +
            "result for you.",
        })
      );
      root.appendChild(
        el("p", {
          class: "facts",
          text: order.undetermined
            .map(function (id) { return shortName(entityById[id]); })
            .sort()
            .join(", "),
        })
      );
    }

    /* The data manager's question, and the one a lead needs before a
     * transfer: what does this study take as given? */
    var written = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind === "Writes") written[e.to] = true;
    });
    /* Verified, permanent datasets only. Without the resolution check this
     * listed `&data` four times — placeholder names from macro bodies nothing
     * calls, presented to a data manager as things the study depends on
     * arriving. Without the WORK check it listed scratch. */
    var inputs = (DATA.entities || []).filter(function (e) {
      return (
        e.kind === "Dataset" &&
        !written[e.id] &&
        isVerified(e.resolution) &&
        e.name.indexOf(".") > 0 &&
        e.name.indexOf("WORK.") !== 0
      );
    });

    root.appendChild(el("h3", { text: "What this study takes as given" }));
    if (!inputs.length) {
      root.appendChild(
        el("p", { class: "empty", text: "Every dataset here is built here." })
      );
      return;
    }
    root.appendChild(
      el("p", {
        text:
          plural(inputs.length, "dataset") +
          (inputs.length === 1 ? " is " : " are ") +
          "read by this study but never created in it. These are the inputs " +
          "the study depends on arriving correctly.",
      })
    );

    var body = el("tbody");
    inputs
      .sort(function (a, b) { return a.name.localeCompare(b.name); })
      .forEach(function (d) {
        var consumers = entitiesOfKind(walkLineage(d.id, true), "Program");
        body.appendChild(
          el("tr", {}, [
            el("td", { class: "where", text: shortName(d) }),
            el("td", { text: String(consumers.length) }),
            el("td", {
              class: "rule",
              text: isVerified(d.resolution) ? "" : "name not verifiable",
            }),
          ])
        );
      });

    root.appendChild(
      el("table", {}, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { text: "Input dataset" }),
            el("th", { text: "Programs that depend on it" }),
            el("th", { text: "" }),
          ]),
        ]),
        body,
      ])
    );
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

    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "Which program creates which dataset, and which programs read it. " +
          "Data flows left to right: what a program needs is to its left, " +
          "what it produces is to its right.",
      })
    );

    var controls = el("div", { class: "filters" });
    var allToggle = el("input", { type: "checkbox", id: "showall" });
    var focus = el("input", { type: "search", placeholder: "e.g. adae" });
    var note = el("span", { class: "rule" });

    controls.appendChild(
      el("label", { text: "Also show macros and %include files" }, [allToggle])
    );
    controls.appendChild(el("label", { text: "Trace one thing" }, [focus]));
    controls.appendChild(note);
    root.appendChild(controls);

    /* The legend is not decoration. Without it the shapes and the red dashes
     * are a private code, and the picture is worse than no picture. */
    function key(shapeAttrs, label) {
      var svg = svgEl("svg", { width: "26", height: "16", viewBox: "0 0 26 16" });
      svg.appendChild(svgEl("rect", shapeAttrs));
      return el("span", { class: "key" }, [svg, el("span", { text: label })]);
    }

    var legend = el("div", { class: "legend" }, [
      key(
        { x: "1", y: "3", width: "24", height: "11", rx: "2",
          fill: "var(--paper)", stroke: "var(--verified)" },
        "program (a .sas file)"
      ),
      key(
        { x: "1", y: "3", width: "24", height: "11", rx: "5.5",
          fill: "var(--surface)", stroke: "var(--verified)" },
        "dataset"
      ),
      key(
        { x: "1", y: "3", width: "24", height: "11", rx: "2",
          fill: "var(--surface)", stroke: "var(--medium)", "stroke-width": "2.4" },
        "deliverable (a table, listing or figure)"
      ),
      key(
        { x: "1", y: "3", width: "24", height: "11", rx: "2",
          fill: "var(--paper)", stroke: "var(--gap)", "stroke-dasharray": "4 3" },
        "name Klew could not work out — dashed and red"
      ),
    ]);
    root.appendChild(legend);

    var edgeKey = el("div", { class: "legend" });
    var solid = svgEl("svg", { width: "34", height: "10", viewBox: "0 0 34 10" });
    var solidPath = svgEl("path", { class: "edge", d: "M1,5 L33,5" });
    solid.appendChild(solidPath);
    edgeKey.appendChild(
      el("span", { class: "key" }, [solid, el("span", { text: "a link Klew could check" })])
    );
    var dashed = svgEl("svg", { width: "34", height: "10", viewBox: "0 0 34 10" });
    dashed.appendChild(svgEl("path", { class: "edge unverified", d: "M1,5 L33,5" }));
    edgeKey.appendChild(
      el("span", { class: "key" }, [
        dashed,
        el("span", { text: "a link through a name built at run time — the flow is real, Klew just cannot prove where it goes" }),
      ])
    );
    root.appendChild(edgeKey);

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
        /* Placeholders Klew invented for unresolvable references are graph
         * machinery, not datasets. Drawn by default they add a node per
         * unfollowable reference — twenty-three boxes labelled `&OUT@...`
         * that no one can act on. The break is already reported as a
         * finding; `showAll` puts them back for anyone debugging. */
        .filter(function (n) { return showAll || !n.is_synthetic; })
        .filter(function (n) {
          return (
            showAll ||
            n.kind === "Program" ||
            n.kind === "Dataset" ||
            n.kind === "Output"
          );
        });

      var omitted = 0;
      if (nodes.length > maxNodes) {
        omitted = nodes.length - maxNodes;
        nodes = nodes.slice(0, maxNodes);
      }

      var keep = {};
      nodes.forEach(function (n) { keep[n.id] = true; });
      edges = edges.filter(function (e) { return keep[e.from] && keep[e.to]; });

      note.textContent =
        plural(nodes.length, "box", "boxes") + ", " + plural(edges.length, "link") +
        (omitted ? " (" + omitted + " not drawn — too many to be readable)" : "");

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
        "aria-label": "Which program creates and reads which dataset",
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

        // A deliverable is drawn heavier than the machinery around it: on a
        // lineage diagram the eye should land on what the study produces.
        var shape = svgEl("rect", {
          x: pos.x, y: pos.y, width: boxWidth, height: boxHeight,
          rx: n.kind === "Dataset" ? 11 : 2,
          fill: n.kind === "Output" ? "var(--surface)" : fill,
          stroke: n.kind === "Output" && verified ? "var(--medium)" : stroke,
          "stroke-width": n.kind === "Output" ? "2.4" : "1.2",
          "stroke-dasharray": verified ? "none" : "4 3",
        });
        var label = svgEl("text", { x: pos.x + 8, y: pos.y + 15 });
        var name = shortName(n);
        label.textContent = name.length > 26 ? name.slice(0, 25) + "…" : name;

        var title = svgEl("title", {});
        title.textContent =
          (n.kind === "Program" ? "Program " : n.kind === "Dataset" ? "Dataset " : n.kind + " ") +
          /* shortName, not name: `name` is the normalised matching key and
           * renders a program as PROGRAMS/01_SDTM_DM.SAS. The visible label
           * beside this tooltip already uses it. */
          shortName(n) +
          (verified ? "" : "\nWritten in the code as: " + n.raw_name +
            "\nKlew could not work out what this resolves to.");
        group.appendChild(shape);
        group.appendChild(label);
        group.appendChild(title);
        nodeLayer.appendChild(group);
      });

      host.appendChild(svg);
      applyFocus(svg);
    }

    /* Tracing one thing means following its lineage, not lighting up every
     * box whose name happens to contain the same letters. Typing "ae" used to
     * highlight a dozen unrelated boxes and imply they were connected. */
    function applyFocus(svg) {
      var term = focus.value.trim().toLowerCase();
      var nodeEls = svg.querySelectorAll(".node");
      var edgeEls = svg.querySelectorAll(".edge");

      if (!term) {
        nodeEls.forEach(function (n) { n.classList.remove("dim"); });
        edgeEls.forEach(function (e) { e.classList.remove("dim"); });
        note.classList.remove("warn");
        return;
      }

      var seeds = (DATA.entities || []).filter(function (n) {
        return String(n.name).toLowerCase().indexOf(term) !== -1;
      });

      /* Two separate directed walks along the data flow: everything upstream
       * of the seeds, and everything downstream. Walking both directions from
       * every node instead would just light the whole connected component —
       * which on a normal study is the entire diagram, and says nothing. */
      var downstream = {};
      var upstream = {};
      (DATA.edges || []).forEach(function (e) {
        var a = e.kind === "Writes" ? e.from : e.to;
        var b = e.kind === "Writes" ? e.to : e.from;
        (downstream[a] = downstream[a] || []).push(b);
        (upstream[b] = upstream[b] || []).push(a);
      });

      var lit = {};
      function walk(adjacency) {
        var queue = seeds.map(function (n) { return n.id; });
        while (queue.length) {
          var id = queue.pop();
          (adjacency[id] || []).forEach(function (next) {
            if (!lit[next]) {
              lit[next] = true;
              queue.push(next);
            }
          });
        }
      }
      seeds.forEach(function (n) { lit[n.id] = true; });
      walk(downstream);
      walk(upstream);

      nodeEls.forEach(function (n) {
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

  // ---------------------------------------------------------- what changed

  function renderChanges(root) {
    var c = DATA.comparison;

    if (!c) {
      root.appendChild(
        el("p", {
          class: "subtitle",
          text:
            "This run was not compared against anything, so everything in it " +
            "is being reported for the first time.",
        })
      );
      root.appendChild(
        el("div", { class: "callout" }, [
          el("p", {
            text:
              "Keep the audit.json from each run. Point the next run at it " +
              "and this page will show what you fixed, what is still open, " +
              "and what appeared since.",
          }),
          el("pre", {
            class: "copyable",
            text: "klew audit <study> --output-dir report --compare last/audit.json",
          }),
        ])
      );
      return;
    }

    var when = new Date(c.previous_generated_at * 1000).toISOString().slice(0, 10);
    root.appendChild(
      el("p", {
        class: "subtitle",
        text: "Compared against the report generated on " + when + ".",
      })
    );

    if (c.previous_code_identity === DATA.project.code_identity) {
      root.appendChild(
        el("div", { class: "callout" }, [
          el("p", {
            text:
              "The code has not changed since that report — same content hash. " +
              "Any difference below comes from configuration or from Klew " +
              "itself, not from the study.",
          }),
        ])
      );
    }

    var stats = el("div", { class: "stats inline" });
    function stat(value, label, warn) {
      stats.appendChild(
        el("div", { class: "stat" + (warn ? " warn" : "") }, [
          el("b", { text: String(value) }),
          el("span", { text: label }),
        ])
      );
    }
    /* Counted from the open problems rather than from `new_count` and
     * `persisting_count` in the JSON, which include limitations and accepted
     * items. Those are the right numbers for a machine and the wrong ones to
     * put beside a headline that says "things to fix" — a reader who cannot
     * reconcile two numbers on the same report stops believing both. */
    var appeared = OPEN.filter(function (f) { return f.status === "New"; });
    var stillOpen = OPEN.filter(function (f) { return f.status === "Persisting"; });
    var fixedProblems = c.fixed.filter(function (f) {
      // Limitations were never "to fix", so their disappearance is not a fix.
      return f.rule !== "TRACE001" && f.rule !== "TRACE004" && f.rule !== "RISK005";
    });

    stat(fixedProblems.length, "fixed since then");
    stat(appeared.length, "appeared since then", appeared.length > 0);
    stat(stillOpen.length, "still to fix");
    root.appendChild(stats);

    if (fixedProblems.length) {
      root.appendChild(el("h3", { text: "Fixed" }));
      root.appendChild(
        el("p", {
          text:
            "Present in the previous report and gone from this one. Worth " +
            "keeping: this is the evidence that review is working.",
        })
      );
      var body = el("tbody");
      fixedProblems.forEach(function (f) {
        body.appendChild(
          el("tr", {}, [
            el("td", {}, [
              el("span", { class: "sev sev-" + f.severity, text: f.severity }),
            ]),
            el("td", { class: "rule", text: f.rule }),
            el("td", { text: f.title }),
          ])
        );
      });
      root.appendChild(
        el("table", {}, [
          el("thead", {}, [
            el("tr", {}, [
              el("th", { text: "Was" }),
              el("th", { text: "Rule" }),
              el("th", { text: "Finding" }),
            ]),
          ]),
          body,
        ])
      );
    }

    if (appeared.length) {
      root.appendChild(el("h3", { text: "Appeared since the last report" }));
      root.appendChild(
        el("p", {
          text:
            "These are the ones to look at first — they came in with recent " +
            "work, so the context is still fresh.",
        })
      );
      appeared.forEach(function (f) {
        root.appendChild(problemCard(f));
      });
    }

    if (!fixedProblems.length && !appeared.length) {
      root.appendChild(
        el("p", {
          class: "empty",
          text: "Nothing was fixed and nothing new appeared since that report.",
        })
      );
    }
  }

  // ------------------------------------------------------------- blind spots

  /* Everything Klew could not determine, in one place, with no severity
   * badges. This is the report being honest about its own limits — it is not
   * a list of defects, and presenting it as one is what made the old report
   * unreadable. */
  function renderBlindSpots(root) {
    var diagnostics = DATA.diagnostics || [];

    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "Klew reads your code without running it, so some things it cannot " +
          "work out — a dataset name built while the job runs, a macro from a " +
          "library it was not pointed at. None of this is a defect in your " +
          "code. It is listed so that a gap in the lineage picture is never " +
          "mistaken for an absence of data flow.",
      })
    );

    if (!LIMITS.length && !diagnostics.length) {
      root.appendChild(
        el("p", {
          class: "empty",
          text: "Klew followed everything in this codebase. Nothing to report here.",
        })
      );
      return;
    }

    if (LIMITS.length) {
      var byRule = {};
      LIMITS.forEach(function (f) {
        (byRule[f.rule] = byRule[f.rule] || []).push(f);
      });

      root.appendChild(
        el("h3", { text: plural(LIMITS.length, "thing") + " Klew could not follow" })
      );

      /* A group heading has to describe the whole group. Using the first
       * finding's title made "RAW.DEMOG is a starting input" the heading over
       * twelve other datasets. */
      var GROUP_LABEL = {
        TRACE001: "Dataset names built while the job runs, which Klew cannot follow",
        TRACE004: "Datasets this study starts from — read here, created somewhere else",
        RISK005: "Files Klew could not finish reading",
      };

      Object.keys(byRule).sort().forEach(function (r) {
        var group = byRule[r];
        var wrap = el("div");
        group.forEach(function (f) {
          wrap.appendChild(problemCard(f));
        });
        root.appendChild(
          el("details", {}, [
            el("summary", {
              text:
                (GROUP_LABEL[r] || r) + " — " + plural(group.length, "place"),
            }),
            wrap,
          ])
        );
      });
    }

    if (diagnostics.length) {
      root.appendChild(
        el("h3", { text: "Notes from reading the files" })
      );
      root.appendChild(
        el("p", {
          class: "subtitle",
          text:
            "Constructs Klew noticed but does not fully interpret. Mostly " +
            "harmless; worth scanning if a program's lineage looks wrong.",
        })
      );

      var body = el("tbody");
      diagnostics.forEach(function (d) {
        body.appendChild(
          el("tr", {}, [
            el("td", { class: "where", text: d.span ? where(d.span) : fileById[d.file] || "" }),
            el("td", { text: d.message }),
          ])
        );
      });

      root.appendChild(
        el("table", {}, [
          el("thead", {}, [
            el("tr", {}, [
              el("th", { text: "Where" }),
              el("th", { text: "What" }),
            ]),
          ]),
          body,
        ])
      );
    }
  }

  // ------------------------------------------------------------------ shell

  // ------------------------------------------------------------- the views

  /* Three views, not nine tabs.
   *
   * Nine was what happened when each capability arrived as its own tab, and
   * the labels wrapped into three lines at a normal window width. The shape
   * that answers a lead's questions is: what is this study (Study Map), what
   * should worry me (Risk), and everything else (Findings). Impact stays
   * separate because it is a query rather than a view, and "what changed"
   * appears only when there is a previous run to compare against. */

  /// A collapsible section inside a view. Open by default unless told
  /// otherwise — a section a reader has to discover may as well not exist.
  function section(title, build, open) {
    var holder = el("details", {});
    if (open !== false) holder.setAttribute("open", "open");
    holder.appendChild(el("summary", { class: "section", text: title }));

    var body = el("div", { class: "section-body" });
    try {
      build(body);
    } catch (error) {
      body.appendChild(
        el("p", { class: "empty", text: "This section could not be drawn." })
      );
    }
    holder.appendChild(body);
    return holder;
  }

  // -------------------------------------------------------------- charts

  /* A ratio against its whole. The fraction is spelled out beside the bar,
   * so the bar is a second reading of a number already present rather than
   * the only way to get it. */
  function meter(name, detail, ratio, poor) {
    // Nothing measured draws no track. An empty track reads as zero percent,
    // which is a claim — "no logs were provided" and "every log failed" are
    // not the same statement.
    if (ratio === null) {
      return el("div", { class: "meter unmeasured" }, [
        el("div", { class: "meter-name", text: name }),
        el("div", { class: "meter-detail-inline", text: detail }),
      ]);
    }

    var pct = Math.round(ratio * 100);
    var fill = el("div", { class: "meter-fill" + (poor ? " poor" : "") });
    fill.style.width = pct + "%";

    return el("div", { class: "meter" }, [
      el("div", { class: "meter-name", text: name }),
      el("div", { class: "meter-track" }, [fill]),
      el("div", { class: "meter-value", text: pct + "%" }),
      el("div", { class: "meter-detail", text: detail }),
    ]);
  }

  /* Magnitude, one hue, longest first. `rows` is [label, value] pairs.
   * `tone` optionally maps a row to a severity step. */
  function barChart(rows, tone) {
    var max = rows.reduce(function (m, r) { return Math.max(m, r[1]); }, 0) || 1;
    var host = el("div", { class: "bars" });

    rows.forEach(function (row) {
      var fill = el("div", {
        class: "bar-fill" + (tone ? " " + tone(row[0]) : ""),
      });
      // Percentage width, so the chart reflows with the window instead of
      // being pinned to whatever size it was drawn at.
      fill.style.width = Math.max(1, Math.round((row[1] / max) * 100)) + "%";

      host.appendChild(
        el("div", { class: "bar-row" }, [
          el("div", { class: "bar-label", text: row[0] }),
          el("div", { class: "bar-track" }, [fill]),
          el("div", { class: "bar-value", text: String(row[1]) }),
        ])
      );
    });
    return host;
  }

  var SEVERITY_ORDER = ["Critical", "High", "Medium", "Low", "Info"];
  var SEVERITY_STEP = {
    Critical: "s5",
    High: "s4",
    Medium: "s3",
    Low: "s2",
    Info: "s1",
  };

  /* Findings by severity as one strip. Ordered worst-first, each segment
   * keyed by word and count beneath — the strip shows proportion, the key
   * carries the identity. */
  function severityStrip(findings) {
    var counts = {};
    findings.forEach(function (f) {
      counts[f.severity] = (counts[f.severity] || 0) + 1;
    });
    var present = SEVERITY_ORDER.filter(function (s) { return counts[s]; });
    if (!present.length) return null;

    var total = present.reduce(function (n, s) { return n + counts[s]; }, 0);
    var strip = el("div", { class: "strip" });
    var key = el("div", { class: "strip-key" });

    present.forEach(function (severity) {
      var seg = el("span", {});
      seg.style.width = (counts[severity] / total) * 100 + "%";
      seg.style.background = "var(--sev-" + SEVERITY_STEP[severity].slice(1) + ")";
      strip.appendChild(seg);

      var swatch = el("i", {});
      swatch.style.background = "var(--sev-" + SEVERITY_STEP[severity].slice(1) + ")";
      key.appendChild(
        el("span", {}, [swatch, el("span", { text: severity + " " + counts[severity] })])
      );
    });

    return el("div", {}, [strip, key]);
  }

  // ------------------------------------------------------------- overview

  /* Four fractions, every one with a visible denominator.
   *
   * Deliberately not a composite score. A single number gets challenged the
   * first time it disagrees with what a lead already believes, and there is
   * no way to answer the challenge — you cannot check a weighted sum by hand.
   * Each of these can be checked by counting rows in another view. */
  function healthRows() {
    var rows = [];

    var deliverables = DATA.deliverables || [];
    var traced = deliverables.filter(function (d) { return d.traceable; }).length;
    if (deliverables.length) {
      rows.push({
        name: "Traceability",
        detail: traced + " / " + deliverables.length + " outputs trace to source data",
        of: traced / deliverables.length,
        view: "traceability",
      });
    }

    var qc = DATA.qc_coverage || [];
    var validated = qc.filter(function (c) { return c.qc_programs.length; }).length;
    if (qc.length) {
      rows.push({
        name: "QC coverage",
        detail: validated + " / " + qc.length + " analysis datasets validated",
        of: validated / qc.length,
        view: "qc",
      });
    }

    var outputs = (DATA.deliverables || []).filter(function (d) {
      var e = entityById[d.output];
      return e && e.kind === "Output";
    });
    if (outputs.length) {
      // No QC program reads or rebuilds an output file, so this is zero until
      // output validation is modelled. Stated as a real fraction rather than
      // omitted: nought of five is the finding.
      rows.push({
        name: "Output QC",
        detail: outputQcCount() + " / " + outputs.length + " output programs validated",
        of: outputQcCount() / outputs.length,
        view: "qc",
      });
    }

    var checks = (DATA.checks || []).filter(function (c) { return c.ran; });
    if (checks.length) {
      var passed = checks.filter(function (c) { return c.instances === 0; }).length;
      rows.push({
        name: "Practices",
        detail: passed + " / " + checks.length + " checks passed",
        of: passed / checks.length,
        view: "checks",
      });
    }

    rows.push({
      name: "Log status",
      detail: "not available — no .log files found",
      of: null,
      view: null,
    });

    return rows;
  }

  /* Output programs with an independent check. Counted the same way dataset
   * QC is: a QC program that produces its own version of the output. Nothing
   * in the corpus does this yet, and reporting 0/5 is the point. */
  function outputQcCount() {
    var qcPrograms = {};
    (DATA.entities || []).forEach(function (e) {
      if (e.kind === "Program" && e.role === "QC") qcPrograms[e.id] = true;
    });
    var checked = 0;
    (DATA.deliverables || []).forEach(function (d) {
      var e = entityById[d.output];
      if (!e || e.kind !== "Output") return;
      if ((d.programs || []).some(function (p) { return qcPrograms[p]; })) checked += 1;
    });
    return checked;
  }

  function renderOverview(root) {
    renderVerdict(root);

    root.appendChild(el("h3", { text: "Health" }));
    var meters = el("div", { class: "meters" });
    healthRows().forEach(function (row) {
      // Under half is coloured as a problem. The detail line always states
      // the fraction, so the colour is never the only thing saying so.
      meters.appendChild(
        meter(row.name, row.detail, row.of, row.of !== null && row.of < 0.5)
      );
    });
    root.appendChild(meters);

    var strip = severityStrip(OPEN);
    if (strip) {
      root.appendChild(el("h3", { text: "What was found" }));
      root.appendChild(strip);
    }

    root.appendChild(el("h3", { text: "Project" }));
    var m = DATA.metrics || {};
    var counts = [
      plural(m.program_count || 0, "program") + "  ·  " + plural(m.total_loc || 0, "line"),
      plural(m.macro_count || 0, "macro") +
        "  ·  " +
        plural(macroFileCount(), "macro file"),
      plural(m.permanent_dataset_count || 0, "permanent dataset") +
        "  ·  " +
        plural(m.work_dataset_count || 0, "work dataset"),
      plural(outputCount(), "output") + "  ·  " + plural(formatCount(), "format"),
    ];
    counts.forEach(function (line) {
      root.appendChild(el("p", { class: "facts", text: line }));
    });
  }

  function macroFileCount() {
    return (DATA.entities || []).filter(function (e) {
      return e.kind === "Program" && e.role === "MacroLibrary";
    }).length;
  }
  function outputCount() {
    return (DATA.entities || []).filter(function (e) { return e.kind === "Output"; }).length;
  }
  function formatCount() {
    return (DATA.entities || []).filter(function (e) { return e.kind === "Format"; }).length;
  }

  // ------------------------------------------------------------ inventory

  /* Every libref with its physical path. A libref pointing outside the study
   * root, or at somebody's home directory, is a portability problem a lead
   * wants to see before a transfer — not after. */
  function renderDataSources(root) {
    var libs = (DATA.entities || []).filter(function (e) { return e.kind === "Library"; });
    if (!libs.length) {
      root.appendChild(el("p", { class: "empty", text: "No libname statements found." }));
      return;
    }

    var reads = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind !== "Reads" && e.kind !== "Writes") return;
      var target = entityById[e.to];
      if (!target || target.kind !== "Dataset") return;
      var lib = String(target.name).split(".")[0];
      (reads[lib] || (reads[lib] = {}))[e.to] = true;
    });

    var table = el("table");
    table.appendChild(
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: "libref" }),
          el("th", { text: "path" }),
          el("th", { text: "datasets" }),
          el("th", { text: "note" }),
        ]),
      ])
    );
    var body = el("tbody");
    libs
      .slice()
      .sort(function (a, b) { return a.name.localeCompare(b.name); })
      .forEach(function (lib) {
        var raw = String(lib.raw_name || "");
        // The fact captures the whole statement tail, so `access=readonly`
        // rides along with the quoted path. Split them for display.
        var quoted = raw.match(/"([^"]*)"|'([^']*)'/);
        var path = quoted ? quoted[1] || quoted[2] : raw.trim();
        var mode = /access\s*=\s*readonly/i.test(raw) ? "readonly" : "";
        var used = Object.keys(reads[lib.name] || {}).length;

        var notes = [];
        if (mode) notes.push(mode);
        if (/^[a-z]:[\\/]users[\\/]/i.test(path) || /[\\/]home[\\/]/i.test(path)) {
          notes.push("personal path");
        }
        if (!isVerified(lib.resolution)) notes.push("built at run time");

        body.appendChild(
          el("tr", {}, [
            el("td", { class: "rule", text: lib.name }),
            el("td", { class: "where", text: path }),
            el("td", { text: String(used) }),
            el("td", { text: notes.join(", ") }),
          ])
        );
      });
    table.appendChild(body);
    root.appendChild(table);
  }

  /* What the study consumes that it does not build: dictionaries, reference
   * tables, spreadsheets, external includes. These change underneath a locked
   * study, and a lead needs to know what they do not control. */
  function renderExternalInputs(root) {
    var written = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind === "Writes") written[e.to] = true;
    });

    var rows = (DATA.entities || []).filter(function (e) {
      if (e.kind === "ExternalFile") return true;
      return (
        e.kind === "Dataset" &&
        !written[e.id] &&
        !e.is_synthetic &&
        isVerified(e.resolution) &&
        e.name.indexOf(".") > 0 &&
        e.name.indexOf("WORK.") !== 0
      );
    });

    if (!rows.length) {
      root.appendChild(
        el("p", { class: "empty", text: "Nothing enters this study from outside it." })
      );
      return;
    }

    var consumers = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind !== "Reads" && e.kind !== "Includes") return;
      (consumers[e.to] || (consumers[e.to] = {}))[e.from] = true;
    });

    var table = el("table");
    table.appendChild(
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: "input" }),
          el("th", { text: "type" }),
          el("th", { text: "read by" }),
        ]),
      ])
    );
    var body = el("tbody");
    rows
      .slice()
      .sort(function (a, b) { return a.name.localeCompare(b.name); })
      .forEach(function (e) {
        var by = Object.keys(consumers[e.id] || {})
          .map(function (id) { return shortName(entityById[id]); })
          .sort();
        body.appendChild(
          el("tr", {}, [
            el("td", { class: "rule", text: shortName(e) }),
            el("td", { text: e.kind === "ExternalFile" ? "external file" : "dataset" }),
            el("td", { text: by.join(", ") || "nothing" }),
          ])
        );
      });
    table.appendChild(body);
    root.appendChild(table);
  }

  /* What this codebase is made of. Thirty-nine PROC SQL steps in a study is a
   * different codebase from one with none, and that is worth ten seconds. */
  function renderStepCensus(root) {
    var census = (DATA.metrics || {}).step_census || {};
    var entries = Object.keys(census)
      .map(function (k) { return [k, census[k]]; })
      .sort(function (a, b) { return b[1] - a[1] || a[0].localeCompare(b[0]); });

    if (!entries.length) {
      root.appendChild(el("p", { class: "empty", text: "No steps were counted." }));
      return;
    }

    root.appendChild(
      el("p", {
        text:
          plural(
            entries.reduce(function (n, r) { return n + r[1]; }, 0),
            "step"
          ) + " across " + plural(entries.length, "kind") + ".",
      })
    );
    root.appendChild(barChart(entries));
  }

  function renderInventory(root) {
    root.appendChild(
      el("p", {
        class: "subtitle",
        text: "What exists in this project, and what it depends on from outside.",
      })
    );
    root.appendChild(section("Data sources", renderDataSources));
    root.appendChild(section("External inputs", renderExternalInputs));
    root.appendChild(section("Outputs", renderDeliverables));
    root.appendChild(section("Programs", renderPrograms, false));
    root.appendChild(section("Step census", renderStepCensus, false));
  }

  // --------------------------------------------------------- traceability

  /* One stage of the pipeline: what each dataset in `library` is built from.
   *
   * The industry thinks in RAW → SDTM → ADaM → output, so the report does
   * too. A single flat lineage table makes a reader do that grouping in their
   * head every time. */
  function stageRows(library) {
    var writers = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind === "Writes") (writers[e.to] || (writers[e.to] = [])).push(e.from);
    });

    return (DATA.entities || [])
      .filter(function (e) {
        return (
          e.kind === "Dataset" &&
          !e.is_synthetic &&
          String(e.name).indexOf(library + ".") === 0
        );
      })
      .sort(function (a, b) { return a.name.localeCompare(b.name); })
      .map(function (target) {
        var by = (writers[target.id] || []).map(function (id) { return entityById[id]; });
        var sources = {};
        by.forEach(function (program) {
          if (!program) return;
          (DATA.edges || []).forEach(function (e) {
            if (e.kind !== "Reads" || e.from !== program.id) return;
            var src = entityById[e.to];
            if (!src || src.kind !== "Dataset" || src.is_synthetic) return;
            if (String(src.name).indexOf("WORK.") === 0) return;
            if (src.id === target.id) return;
            sources[src.name] = true;
          });
        });
        return {
          target: target,
          programs: by.filter(Boolean),
          sources: Object.keys(sources).sort(),
        };
      });
  }

  function renderStage(root, library, caption) {
    var rows = stageRows(library);
    if (!rows.length) {
      root.appendChild(
        el("p", { class: "empty", text: "No " + library + " datasets found." })
      );
      return;
    }

    root.appendChild(el("p", { class: "subtitle", text: caption }));

    var table = el("table");
    table.appendChild(
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: library.toLowerCase() + " dataset" }),
          el("th", { text: "built by" }),
          el("th", { text: "from" }),
          el("th", { text: "status" }),
        ]),
      ])
    );
    var body = el("tbody");
    rows.forEach(function (row) {
      var broken = !isVerified(row.target.resolution) || !row.sources.length;
      body.appendChild(
        el("tr", {}, [
          el("td", { class: "rule", text: row.target.name }),
          el("td", { text: row.programs.map(shortName).join(", ") || "—" }),
          el("td", { text: row.sources.join(", ") || "nothing Klew could follow" }),
          el("td", {
            class: "verdict " + (broken ? "v-bad" : "v-ok"),
            text: broken ? "not traced" : "traced",
          }),
        ])
      );
    });
    table.appendChild(body);
    root.appendChild(table);
  }

  /* RAW datasets no SDTM program reads. Collected and never mapped is a real
   * finding — someone transferred data that nothing uses. */
  function renderUnusedRaw(root) {
    var read = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind === "Reads") read[e.to] = true;
    });
    var unused = (DATA.entities || []).filter(function (e) {
      return (
        e.kind === "Dataset" &&
        !e.is_synthetic &&
        String(e.name).indexOf("RAW.") === 0 &&
        !read[e.id]
      );
    });

    if (!unused.length) {
      root.appendChild(
        el("p", { class: "empty", text: "Every raw dataset is read by something." })
      );
      return;
    }
    root.appendChild(
      el("p", {
        text:
          plural(unused.length, "raw dataset") +
          " nothing reads — collected but never mapped.",
      })
    );
    root.appendChild(
      el("p", { class: "facts", text: unused.map(function (e) { return e.name; }).sort().join(", ") })
    );
  }

  function renderTraceability(root) {
    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "Whether every output can be followed back to source data, one " +
          "pipeline stage at a time.",
      })
    );
    root.appendChild(
      section("P1 — raw to SDTM", function (body) {
        renderStage(body, "SDTM", "Each SDTM domain and the raw data behind it.");
        renderUnusedRaw(body);
      })
    );
    root.appendChild(
      section("P2 — SDTM to ADaM", function (body) {
        renderStage(body, "ADAM", "Each analysis dataset and what it is derived from.");
      })
    );
    root.appendChild(section("P3 — ADaM to outputs", renderDeliverables));
    root.appendChild(section("P4 — every chain end to end", renderFullChains));
  }

  /* One line per deliverable, all the way back. The screen this view exists
   * for: readable aloud, no clicking. */
  function renderFullChains(root) {
    var deliverables = DATA.deliverables || [];
    if (!deliverables.length) {
      root.appendChild(el("p", { class: "empty", text: "No deliverables found." }));
      return;
    }

    var lines = [];
    deliverables.forEach(function (d) {
      var out = entityById[d.output];
      if (!out) return;
      var depths = [];
      (d.chain || []).forEach(function (link) {
        (depths[link.depth] || (depths[link.depth] = [])).push(entityById[link.entity]);
      });
      var steps = depths.filter(Boolean).map(function (group) {
        return group.filter(Boolean).map(shortName).sort().join(", ");
      });
      lines.push(shortName(out) + (steps.length ? "  <-  " + steps.join("  <-  ") : ""));
      if (!d.traceable) {
        lines.push(
          "    chain stops" + (d.break_point ? " at " + where(d.break_point) : "") +
          "  — NOT TRACEABLE"
        );
      }
    });

    root.appendChild(copyableBlock("Every chain, end to end", lines));
  }

  // ----------------------------------------------------------- macros view

  function renderMacroVariables(root) {
    var vars = (DATA.entities || []).filter(function (e) {
      return e.kind === "MacroVariable";
    });
    if (!vars.length) {
      root.appendChild(el("p", { class: "empty", text: "No macro variables found." }));
      return;
    }

    var uses = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind === "UsesMacroVar") uses[e.to] = (uses[e.to] || 0) + 1;
    });

    var table = el("table");
    table.appendChild(
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: "variable" }),
          el("th", { text: "set at" }),
          el("th", { text: "used" }),
        ]),
      ])
    );
    var body = el("tbody");
    vars
      .slice()
      .sort(function (a, b) { return a.name.localeCompare(b.name); })
      .forEach(function (v) {
        body.appendChild(
          el("tr", {}, [
            el("td", { class: "rule", text: "&" + v.name }),
            el("td", { class: "where", text: v.defined_at ? where(v.defined_at) : "—" }),
            el("td", { text: String(uses[v.id] || 0) }),
          ])
        );
      });
    table.appendChild(body);
    root.appendChild(table);
  }

  function renderMacroDefinitions(root) {
    var macros = (DATA.entities || []).filter(function (e) {
      return e.kind === "Macro" && !e.is_external;
    });
    if (!macros.length) {
      root.appendChild(el("p", { class: "empty", text: "No macros defined here." }));
      return;
    }

    var calls = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind === "Calls") calls[e.to] = (calls[e.to] || 0) + 1;
    });

    var table = el("table");
    table.appendChild(
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: "macro" }),
          el("th", { text: "defined at" }),
          el("th", { text: "args" }),
          el("th", { text: "lines" }),
          el("th", { text: "called" }),
        ]),
      ])
    );
    var body = el("tbody");
    macros
      .slice()
      .sort(function (a, b) { return a.name.localeCompare(b.name); })
      .forEach(function (m) {
        var metrics = m.metrics || {};
        body.appendChild(
          el("tr", {}, [
            el("td", { class: "rule", text: "%" + m.name }),
            el("td", { class: "where", text: m.defined_at ? where(m.defined_at) : "—" }),
            el("td", {
              text:
                metrics.macro_param_count === null ||
                metrics.macro_param_count === undefined
                  ? "—"
                  : String(metrics.macro_param_count),
            }),
            el("td", { text: metrics.loc === undefined ? "—" : String(metrics.loc) }),
            el("td", { text: String(calls[m.id] || 0) }),
          ])
        );
      });
    table.appendChild(body);
    root.appendChild(table);
  }

  /* Every call site. What a lead opens when asking "everywhere %DERIVE_CHG is
   * used". Arguments as passed are not extracted yet — the row gives the
   * macro, the caller and the line, which is enough to go and look. */
  function renderMacroCalls(root) {
    var rows = (DATA.edges || []).filter(function (e) { return e.kind === "Calls"; });
    if (!rows.length) {
      root.appendChild(el("p", { class: "empty", text: "No macro calls found." }));
      return;
    }

    var table = el("table");
    table.appendChild(
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: "macro" }),
          el("th", { text: "called from" }),
          el("th", { text: "at" }),
        ]),
      ])
    );
    var body = el("tbody");
    rows
      .slice()
      .sort(function (a, b) {
        var an = entityById[a.to], bn = entityById[b.to];
        return (an ? an.name : "").localeCompare(bn ? bn.name : "");
      })
      .forEach(function (e) {
        var target = entityById[e.to];
        var from = entityById[e.from];
        body.appendChild(
          el("tr", {}, [
            el("td", { class: "rule", text: "%" + (target ? target.name : "?") }),
            el("td", { text: from ? shortName(from) : "?" }),
            el("td", { class: "where", text: where(e.at) }),
          ])
        );
      });
    table.appendChild(body);
    root.appendChild(table);
  }

  function renderFormats(root) {
    var formats = (DATA.entities || []).filter(function (e) { return e.kind === "Format"; });
    if (!formats.length) {
      root.appendChild(el("p", { class: "empty", text: "No PROC FORMAT entries found." }));
      return;
    }

    var table = el("table");
    table.appendChild(
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: "format" }),
          el("th", { text: "defined at" }),
        ]),
      ])
    );
    var body = el("tbody");
    formats
      .slice()
      .sort(function (a, b) { return a.name.localeCompare(b.name); })
      .forEach(function (f) {
        body.appendChild(
          el("tr", {}, [
            el("td", { class: "rule", text: f.name }),
            el("td", { class: "where", text: f.defined_at ? where(f.defined_at) : "—" }),
          ])
        );
      });
    table.appendChild(body);
    root.appendChild(table);
  }

  function renderMacros(root) {
    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "Every macro variable, definition, call site and format in this " +
          "study.",
      })
    );
    root.appendChild(section("Macro definitions", renderMacroDefinitions));
    root.appendChild(section("Macro call sites", renderMacroCalls, false));
    root.appendChild(section("Macro variables", renderMacroVariables, false));
    root.appendChild(section("Formats", renderFormats, false));
  }

  function renderExecution(root) {
    root.appendChild(
      el("p", {
        class: "subtitle",
        text: "What runs, in what order, and what each program depends on.",
      })
    );
    root.appendChild(section("Run order", renderRunOrder));
    root.appendChild(section("Every program", renderPrograms));
    root.appendChild(section("Data flow", renderGraph, false));
  }

  /* Which outputs have an independent check. Separate from dataset QC
   * because TLF programs are the half nobody tracks — a table nobody
   * re-derived is as unvalidated as a dataset nobody re-derived, and far
   * more likely to reach a regulator. */
  function renderOutputQc(root) {
    var qcPrograms = {};
    (DATA.entities || []).forEach(function (e) {
      if (e.kind === "Program" && e.role === "QC") qcPrograms[e.id] = true;
    });

    var outputs = (DATA.deliverables || []).filter(function (d) {
      var e = entityById[d.output];
      return e && e.kind === "Output";
    });

    if (!outputs.length) {
      root.appendChild(el("p", { class: "empty", text: "No outputs found." }));
      return;
    }

    var table = el("table");
    table.appendChild(
      el("thead", {}, [
        el("tr", {}, [
          el("th", { text: "output" }),
          el("th", { text: "produced by" }),
          el("th", { text: "QC program" }),
          el("th", { text: "status" }),
        ]),
      ])
    );
    var body = el("tbody");
    outputs.forEach(function (d) {
      var checked = (d.programs || []).filter(function (p) { return qcPrograms[p]; });
      body.appendChild(
        el("tr", {}, [
          el("td", { class: "rule", text: shortName(entityById[d.output]) }),
          el("td", {
            text: (d.programs || [])
              .map(function (p) { return shortName(entityById[p]); })
              .join(", "),
          }),
          el("td", { text: checked.map(function (p) { return shortName(entityById[p]); }).join(", ") || "—" }),
          el("td", {
            class: "verdict " + (checked.length ? "v-ok" : "v-bad"),
            text: checked.length ? "validated" : "not validated",
          }),
        ])
      );
    });
    table.appendChild(body);
    root.appendChild(table);
  }

  function renderQc(root) {
    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "What an independent programme has checked, and what nobody has. " +
          "Reading a dataset is not checking it — a QC program counts when it " +
          "builds its own version.",
      })
    );
    root.appendChild(section("Analysis datasets", renderQcCoverage));
    root.appendChild(section("Outputs", renderOutputQc));
  }

  /* Every check that fired. There is no separate Risk view any more, so this
   * must show all of them — filtering RISK rules out here, as it did while
   * they had their own tab, would delete the circular-dependency finding from
   * the report entirely. */
  function renderFindings(root) {
    var rest = OPEN;

    root.appendChild(
      el("p", {
        class: "subtitle",
        text:
          "Every check that found something, grouped by family. A check that " +
          "found nothing is listed below with the rest of the catalogue.",
      })
    );

    if (!rest.length) {
      root.appendChild(
        el("p", { class: "empty", text: "Every check passed." })
      );
      renderCheckRoster(root);
      return;
    }

    var byRule = el("input", { type: "checkbox", id: "byrule" });
    var count = el("span", { class: "rule" });
    root.appendChild(
      el("div", { class: "filters" }, [
        el("label", { text: "Group by program instead of by family" }, [byRule]),
        count,
      ])
    );

    var host = el("div");
    root.appendChild(host);

    function draw() {
      host.textContent = "";
      count.textContent = plural(rest.length, "card");

      var groups = {};
      rest.forEach(function (f) {
        // Family by default — the spec groups checks the way the catalogue
        // does, so a reader who knows GPP from SAFE can go straight there.
        var key = byRule.checked
          ? fileById[(f.locations[0] || {}).file] || "elsewhere"
          : String(f.rule).replace(/[0-9]+$/, "");
        (groups[key] = groups[key] || []).push(f);
      });

      Object.keys(groups)
        .sort()
        .forEach(function (key) {
          var members = groups[key];
          var wrap = el("div");
          members.forEach(function (f) {
            wrap.appendChild(problemCard(f));
          });
          host.appendChild(
            el("details", {}, [
              el("summary", {
                text: key + "  —  " + plural(members.length, "card"),
              }),
              wrap,
            ])
          );
        });
    }

    byRule.addEventListener("change", draw);
    draw();
    renderCheckRoster(root);
  }

  /* The whole catalogue, including everything that found nothing. Without it
   * "9 of 24 checks passed" is a percentage with an invisible denominator,
   * and a reader cannot tell a check that passed from one that never ran. */
  function renderCheckRoster(root) {
    var checks = DATA.checks || [];
    if (!checks.length) return;

    var passed = checks.filter(function (c) { return c.ran && c.instances === 0; });
    var skipped = checks.filter(function (c) { return !c.ran; });

    root.appendChild(
      el("details", {}, [
        el("summary", {
          class: "section",
          text:
            plural(passed.length, "check") + " found nothing" +
            (skipped.length ? ", " + skipped.length + " did not run" : ""),
        }),
        el("p", {
          class: "facts",
          text: passed.map(function (c) { return c.rule; }).join(", ") || "none",
        }),
        skipped.length
          ? el("p", {
              class: "facts",
              text:
                "did not run: " +
                skipped.map(function (c) { return c.rule; }).join(", "),
            })
          : el("span", {}),
      ])
    );
  }

  /* The coverage panel sits below every view rather than being a tab of its
   * own: always reachable, never in the way, and never counted in a total. */
  function renderCoverageFooter() {
    var host = document.getElementById("klew-coverage");
    if (!host) return;

    var holder = el("details", { class: "coverage" });

    /* The one headline metric kept (R7). A percentage of *references* — said
     * so explicitly, because the header counts distinct names and the two
     * denominators differ. The other project-level figures were dropped:
     * an average complexity over programs and macros together described
     * neither, and a duplication ratio means nothing without a benchmark. */
    var coverage = (DATA.metrics || {}).resolution_coverage;
    var verified =
      typeof coverage === "number"
        ? "Klew verified " +
          Math.round(coverage * 100) +
          "% of dataset references. "
        : "";

    holder.appendChild(
      el("summary", {
        text:
          verified +
          plural(LIMITS.length, "limit") +
          " on what Klew could see, and " +
          plural((DATA.diagnostics || []).length, "note") +
          " from reading the files",
      })
    );

    var body = el("div", { class: "section-body" });
    renderBlindSpots(body);
    holder.appendChild(body);
    host.appendChild(holder);
  }

  /* The first thing read, and the only thing some people will read.
   *
   * Every sentence is a template over a number already in audit.json — no
   * prose is generated, and nothing here is a judgement Klew has not
   * measured. A claim is only made when the data supports it: "far beyond
   * the rest" appears when the top program is genuinely an outlier and not
   * when it merely sorts first. */
  /* Why a set of chains stopped, in one clause. Reads the resolution rather
   * than the rule text, so it says the same thing the finding does. */
  function breakCause(broken) {
    var kinds = {};
    broken.forEach(function (d) {
      var r = d.worst_resolution || {};
      var key = r.reason || r.kind || "Unknown";
      kinds[key] = (kinds[key] || 0) + 1;
    });
    var worst = null;
    Object.keys(kinds).forEach(function (k) {
      if (!worst || kinds[k] > kinds[worst]) worst = k;
    });

    if (worst === "PartiallyResolved") {
      return "part of the file name is assembled while the job runs";
    }
    return (
      {
        RuntimeMacroVariable: "the source dataset name is built while the job runs",
        UnknownMacroVariable: "the source dataset name comes from a macro variable Klew never sees set",
        CallSymput: "the source dataset name is set by CALL SYMPUT while the job runs",
        SysfuncComputed: "the source dataset name is computed by %sysfunc",
        ConditionalAssignment: "the source dataset name depends on which branch runs",
      }[worst] || "a name on the chain could not be followed"
    );
  }

  function renderVerdict(host) {
    var lines = [];

    var coverage = (DATA.metrics || {}).resolution_coverage;
    if (typeof coverage === "number") {
      lines.push("Klew verified " + Math.round(coverage * 100) + "% of dataset references.");
    }

    /* Every deliverable, not only the shipped files. The header stat counts
     * the same set, and two figures on one screen that look like the same
     * thing and disagree is how a reader stops trusting all of them. */
    var shipped = DATA.deliverables || [];
    var traced = shipped.filter(function (d) { return d.traceable; });

    if (shipped.length) {
      lines.push(
        traced.length + " of " + plural(shipped.length, "thing") +
        " this study produces " +
        (shipped.length === 1 ? "traces" : "trace") +
        " cleanly to raw data."
      );

      /* Name the ones that do not, and say why. "Not traceable" on its own
       * sends a reader looking for a bug that is not there. */
      /* Grouped by cause, one line each. Taking the most common cause for a
       * mixed set described ADTTE — the one a reader most needs to
       * understand — as though it broke for the reason the other two did. */
      var byCause = {};
      shipped
        .filter(function (d) { return !d.traceable; })
        .forEach(function (d) {
          var cause = breakCause([d]);
          (byCause[cause] || (byCause[cause] = [])).push(
            shortName(entityById[d.output])
          );
        });

      Object.keys(byCause)
        .sort()
        .forEach(function (cause) {
          var names = byCause[cause].sort();
          lines.push(
            (names.length === 1
              ? names[0] + " does not"
              : names.join(", ") + " do not") +
            " — " + cause + "."
          );
        });
    }

    /* The one thing to do this week. Two candidates: the risk outlier, and
     * unchecked analysis datasets. Both are stated only if real. */
    var urgent = [];
    var programs = (DATA.entities || [])
      .filter(function (e) { return e.kind === "Program" && e.metrics; })
      .sort(function (a, b) { return b.metrics.risk.total - a.metrics.risk.total; });

    if (programs.length > 1) {
      var top = programs[0];
      var next = programs[1];
      // Only an outlier if it is meaningfully apart. Sorting first is not
      // the same as standing out, and saying so when it does not would be
      // the report inventing emphasis.
      if (top.metrics.risk.total > next.metrics.risk.total * 1.4) {
        urgent.push(
          shortName(top) + " (" + plural(top.metrics.loc, "line") +
          ", complexity " + top.metrics.cyclomatic_complexity +
          ", " + plural(top.metrics.fan_in, "dependent") +
          ") is far beyond the rest of this codebase"
        );
      }
    }

    var unchecked = (DATA.qc_coverage || []).filter(function (c) {
      return !c.qc_programs.length;
    });
    if (unchecked.length) {
      // Named by the scope they were selected from, so the figure agrees
      // with the QC coverage table rather than looking like all datasets.
      urgent.push(
        plural(unchecked.length, "analysis dataset") + " have no independent check"
      );
    }

    if (urgent.length) {
      lines.push("Most urgent: " + urgent.join(", and ") + ".");
    }

    if (!lines.length) return;

    var box = el("div", { class: "verdict-box" });
    lines.forEach(function (line) {
      box.appendChild(el("p", { text: line }));
    });
    host.appendChild(box);
  }

  function renderHeader() {
    var head = document.getElementById("klew-header");
    var m = DATA.metrics || {};

    head.appendChild(el("h1", { text: DATA.project.name || "Klew audit" }));
    head.appendChild(
      el("p", {
        class: "subtitle",
        text:
          DATA.project.root +
          " · " +
          plural(DATA.project.file_count, "file") +
          " · klew " +
          DATA.klew_version,
      })
    );

    /* Which code this describes. Without it the document cannot be evidence:
     * the first question anyone asks of an audit artifact is how they know it
     * describes the version they are looking at. */
    if (DATA.project.code_identity) {
      var identity = el("div", { class: "identity" }, [
        el("span", { text: "Code identity " }),
        el("code", { text: DATA.project.code_identity }),
        el("span", {
          text:
            "  ·  " + plural(DATA.files.length, "file") +
            "  ·  " + (DATA.project.hash_algorithm || "unknown hash"),
        }),
      ]);
      identity.appendChild(
        el("details", {}, [
          el("summary", { text: "What this does and does not prove" }),
          el("p", {
            class: "facts",
            text:
              "Two reports with the same value examined byte-identical code, " +
              "so this proves the report describes the version you think it " +
              "does. It is a content hash, not a cryptographic seal: it " +
              "detects change, including deliberate change, but someone " +
              "determined could construct a different file with the same " +
              "value. Per-file hashes are in audit.json.",
          }),
        ])
      );
      head.appendChild(identity);
    }
  }

  function renderTabs() {
    /* Eight views, in the order a lead works through them: what shape is
     * this study in, what is in it, does it trace, what runs, what breaks,
     * what is checked, what are the macros, what are the problems. */
    var tabs = [
      { id: "overview", label: "Overview", render: renderOverview },
      { id: "inventory", label: "Inventory", render: renderInventory },
      { id: "traceability", label: "Traceability", render: renderTraceability },
      { id: "execution", label: "Execution", render: renderExecution },
      // A query rather than a view: you come here with a name in mind.
      { id: "impact", label: "Impact", render: renderImpact },
      { id: "qc", label: "QC", render: renderQc },
      { id: "macros", label: "Macros", render: renderMacros },
      { id: "checks", label: "Checks", render: renderFindings },
    ];

    // Only when there is something to compare against. A tab reading "What
    // changed (not compared)" is a tab that wastes a click on every first run.
    if (DATA.comparison) {
      tabs.push({ id: "changes", label: "What changed", render: renderChanges });
    }

    var nav = document.getElementById("klew-tabs");
    var main = document.getElementById("klew-main");
    var drawn = {};

    /* One view failing must not take the report with it. A ReferenceError in
     * the deliverables renderer once aborted the tab loop and shipped a report
     * with a single tab — and every Rust test passed, because nothing here
     * executes JavaScript. A broken view now degrades to a message in its own
     * panel while the rest of the report works. */
    function safely(tab, panel) {
      try {
        tab.render(panel);
      } catch (error) {
        panel.textContent = "";
        panel.appendChild(
          el("div", { class: "error" }, [
            el("h2", { text: "This view could not be drawn" }),
            el("p", {
              text:
                "The rest of the report is unaffected. This is a bug in Klew, " +
                "not in your code — the detail below is what to report.",
            }),
            el("pre", { text: String((error && error.stack) || error) }),
          ])
        );
      }
    }

    /* A count beside each view, so the rail says what the report contains
     * before anything is clicked. Only where a count means something —
     * a number next to "Overview" would be noise. */
    var counts = {
      inventory: (DATA.entities || []).filter(function (e) {
        return e.kind === "Program";
      }).length,
      traceability: (DATA.deliverables || []).length,
      qc: (DATA.qc_coverage || []).length,
      macros: (DATA.entities || []).filter(function (e) {
        return e.kind === "Macro" && !e.is_external;
      }).length,
      checks: OPEN.length,
    };

    tabs.forEach(function (tab, index) {
      var button = el("button", { type: "button", role: "tab" }, [
        el("span", { text: tab.label }),
      ]);
      if (counts[tab.id]) {
        button.appendChild(el("span", { class: "badge", text: String(counts[tab.id]) }));
      }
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
          safely(tab, panel);
          drawn[tab.id] = true;
        }
      });

      nav.appendChild(button);
      main.appendChild(panel);

      if (index === 0) {
        safely(tab, panel);
        drawn[tab.id] = true;
      }
    });
  }

  renderHeader();
  renderTabs();
  renderCoverageFooter();
})();
