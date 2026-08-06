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
  var SUPPORTED_MINOR = 6;

  // ---------------------------------------------------------------- indexes

  var byId = {};
  (DATA.entities || []).forEach(function (e) {
    byId[e.id] = e;
  });

  var fileById = {};
  var sourceById = {};
  (DATA.files || []).forEach(function (f) {
    fileById[f.id] = f.path;
    /* Present only for files a finding points at, and absent entirely from a
     * report written with --no-snippets. Null and empty are different: no
     * source carried, versus an empty file. */
    if (typeof f.source === "string") sourceById[f.id] = f.source;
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

  /* There is no screen about the analysis's own limits, and the two findings
   * filed under one are shown where a reader would look for the fact rather
   * than for the caveat.
   *
   * `RAW.DEMOG` is a literal name read without difficulty that has no producer
   * inside this codebase, because the data arrives from outside it. That is
   * where the study begins — a traceability fact, shown beside the chains.
   *
   * A file in the output folder that nothing here builds is a fact about the
   * folder, so it sits with the rest of the files on disk.
   *
   * `&evtsrc` needed no home: a name assembled while the job runs already
   * appears as the break in the chain it breaks, which is where it means
   * something. */
  var EXTERNAL_INPUTS = LIMITS.filter(function (f) {
    return f.rule === "TRACE004";
  });
  var ORPHAN_FILES = LIMITS.filter(function (f) {
    return f.rule === "RUN007";
  });

  /* A finding about a file rather than a line.
   *
   * Every finding carries a span by contract, so a file nothing builds and a
   * log belonging to no program are anchored to the study's first program —
   * true of the data structure and a lie on screen. RUN007 has been handled
   * since the day it was noticed; RUN003 has the identical problem and
   * pointed at `config/study_formats.sas:7` until the sweep, because the
   * test was a rule number rather than the thing the two have in common. */
  function placeless(finding) {
    return finding.rule === "RUN007" || finding.rule === "RUN003";
  }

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
      if (attrs[key] === undefined || attrs[key] === null) return;
      if (key === "text") node.textContent = attrs[key];
      else node.setAttribute(key, attrs[key]);
    });
    // A key set to undefined would arrive as the string "undefined" — which
    // on a boolean attribute like <details open> means open. Skipped instead,
    // so a caller can write `open: wanted ? "" : undefined`.
    (children || []).forEach(function (child) {
      if (child) node.appendChild(child);
    });
    return node;
  }

  function plural(n, one, many) {
    return n + " " + (n === 1 ? one : many || one + "s");
  }

  /* The filename, extension and all.
   *
   * `.sas` was stripped as noise on the argument that every one of them is a
   * SAS program. It is not noise: `10_adam_adsl` is a thing you talk about and
   * `10_adam_adsl.sas` is a thing you can search your filesystem for, and this
   * report is read next to a file browser. The folder still goes — the path is
   * on the detail panel and in every `file:line` — but the name is the whole
   * name. */
  function label(entity) {
    if (!entity) return "?";
    if (entity.kind === "Program") {
      return String(entity.raw_name || entity.name).replace(/^.*\//, "");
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


  /* A section, foldable.
   *
   * Native `<details>` rather than a click handler: it is keyboard-operable
   * and screen-reader-correct for free, and the open state lives in the DOM
   * where the search can reach it. Callers append into it exactly as before.
   *
   * The long ones close themselves once built — see `fold` — because a menu
   * that opens on fifty-one rows of table has buried whatever came after it. */
  /* A section, foldable, with the count on its header.
   *
   * `count` is for a card whose blurb already states a number. Without it the
   * badge is the number of rows rendered inside, which is right for most
   * cards and wrong for any card holding a "list all of them" expander: "What
   * the run produced" showed 185 on the header — every row including the ones
   * behind the expander — beside a sentence reading "161 files in the output
   * and log folders". Two numbers for one card, and nothing saying why they
   * differ. */
  function section(title, blurb, count) {
    var host = el("details", { class: "block", open: "" });
    var badge = el("span", { class: "block-count" });
    if (count !== undefined && count !== null) {
      badge.textContent = String(count);
      host.setAttribute("data-counted", "1");
    }
    var head = el("summary", {}, [el("h2", { text: title || "" }), badge]);
    host.appendChild(head);
    if (blurb) host.appendChild(el("p", { class: "blurb", text: blurb }));
    return host;
  }

  /* How many rows a built section holds, and whether it should start closed.
   *
   * Twelve is the line: a table a reader can take in without scrolling stays
   * open, and anything longer folds with its count on the header so they can
   * see it is there and decide. Issues stays open whatever its length — it is
   * the one section somebody came to read. */
  var FOLD_OVER = 12;

  function fold(panel, alwaysOpen) {
    var blocks = panel.querySelectorAll(".block");
    for (var i = 0; i < blocks.length; i += 1) {
      var block = blocks[i];
      var rows = block.querySelectorAll(FILTER_UNITS).length;
      var counter = block.querySelector(".block-count");
      // A card that was given its own count keeps it. Overwriting it with the
      // rendered row total is what put 185 beside a sentence saying 161.
      if (counter && rows && !block.getAttribute("data-counted")) {
        counter.textContent = String(rows);
      }
      /* Rows the reader would have to open something else to reach do not
       * count towards folding. A three-line summary with sixty files behind a
       * "list all of them" expander is a short section, and folding it because
       * of what is hidden inside it hides the summary too. */
      // Closed, whatever the length. A menu that opens as six headings can be
      // read in a second and steered from; one that opens as four hundred rows
      // has to be scrolled past before the reader knows what is in it. The
      // worklist is the exception, because it is the answer rather than the
      // index — nobody opens it to choose.
      if (!alwaysOpen) block.removeAttribute("open");
    }
  }

  // ------------------------------------------------------------------ facts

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

  // ==================================================== What's in this study

  /* Where each libname points, and where it was assigned.
   *
   * A libname is the join between a name in the code and a folder on a disk,
   * and the report only ever showed one half of it. "Which program assigns
   * SDTM" is the first question anybody asks when the path is wrong, and the
   * answer was in the graph the whole time — the AssignsLibref edge carries
   * the program and the line.
   *
   * A libname assigned in more than one place is called out. Klew cannot yet
   * say whether the two assignments point at different folders — the entity
   * registry keys on the name and keeps the first path it sees, so the second
   * one is gone by the time anything can compare them. Saying "assigned in two
   * places, check them" is the true statement available; saying nothing would
   * hide the one case where this matters.
   */
  function libraryTable() {
    var libs = entitiesOf("Library");
    if (!libs.length) return el("p", { class: "state", text: "No data folders were found." });

    var assignments = {};
    (DATA.edges || []).forEach(function (edge) {
      if (edge.kind !== "AssignsLibref") return;
      (assignments[edge.to] = assignments[edge.to] || []).push(edge);
    });

    var body = el("tbody");
    libs
      .slice()
      .sort(function (a, b) {
        return a.name.localeCompare(b.name);
      })
      .forEach(function (lib) {
        var datasets = entitiesOf("Dataset").filter(function (d) {
          return String(d.name).indexOf(lib.name + ".") === 0;
        }).length;

        var path = pathOf(lib.raw_name);
        var personal = /^[A-Za-z]:\\Users\\|\/home\/|\/Users\//.test(path);
        var where = assignments[lib.id] || [];

        body.appendChild(
          el("tr", { class: personal ? "flagged" : "" }, [
            el("td", { class: "tight" }, [entityLink(lib, lib.name.toLowerCase())]),
            el("td", { class: "mono tight" }, [
              el("span", { text: path || "—" }),
              personal
                ? el("span", {
                    class: "muted note-inline",
                    text: "on one person's computer",
                  })
                : null,
            ]),
            el("td", { class: "tight" }, [el("div", { class: "stack" }, assignedIn(where))]),
            el("td", { class: "num tight", text: datasets ? String(datasets) : "none" }),
            el("td", { class: "pad" }),
          ])
        );
      });

    return el("table", { class: "grid grid-hug" }, [
      el("thead", {}, [
        el("tr", {}, [
          el("th", { class: "tight", text: "libname" }),
          el("th", { class: "tight", text: "Points at" }),
          el("th", { class: "tight", text: "Assigned in" }),
          el("th", { class: "num tight", text: "Datasets" }),
          el("th", { class: "pad" }),
        ]),
      ]),
      body,
    ]);
  }

  function assignedIn(edges) {
    if (!edges.length) return [el("span", { class: "muted", text: "not assigned here" })];

    // Stacked, one site per line. Side by side, two file:line links and a
    // caveat made this cell wider than the other four together and pushed the
    // table into a horizontal scroll.
    var out = edges.map(function (edge) {
      return whereLink(edge.at);
    });
    if (edges.length > 1) {
      out.push(
        el("span", {
          class: "warnish",
          text: "assigned " + edges.length + " times — check they agree",
        })
      );
    }
    return out;
  }

  /* What the study is made of, in words rather than procedure names. A PM does
   * not know what PROC SQL is; "database queries" they understand, and a
   * programmer still recognises it. */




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

    /* The bands go **inside** the section.
     *
     * They were appended beside it, so collapsing the section took its heading
     * and its one-line blurb away and left ten cards of content sitting on the
     * page under a closed header. That is what "the collapse does not work"
     * was: it worked exactly, on almost nothing. */
    var host = section(
      "What runs, and when",
      "Grouped by what each part of the run is for. Only the numbered steps had to wait for the one before them."
    );
    root.appendChild(host);

    if (!bands.length) {
      host.appendChild(el("p", { class: "state", text: "No run order could be worked out." }));
      return;
    }

    bands.forEach(function (band) {
      /* A <details> like every other card on the page. These were plain divs
       * with a heading that looked exactly like the collapsible ones above
       * them and did nothing when clicked — which is the kind of difference
       * nobody should have to learn by trying. */
      var card = el("details", {
        class: "band" + (band.step ? " band-step" : ""),
        open: "",
      });
      card.appendChild(
        el("summary", { class: "band-head" }, [
          el("div", { class: "band-title", text: bandTitle(band) }),
          el("div", { class: "band-count", text: plural(band.programs.length, "program") }),
        ])
      );
      card.appendChild(
        el(
          "div",
          { class: "band-items" },
          band.programs.map(function (id) {
            return byId[id] ? entityLink(byId[id]) : null;
          })
        )
      );
      var note = BAND_NOTES[band.title];
      if (note) card.appendChild(el("div", { class: "band-note", text: note }));
      host.appendChild(card);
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

  /* Pick a thing, see what a change to it costs.
   *
   * The answer used to arrive as a sentence and two loose runs of chips under
   * two uppercase sub-headings, which is a lot of furniture for two lists. It
   * is a count and a list each now, side by side, so the size of the answer is
   * legible before any of it is read.
   */
  function viewImpact(root) {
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

    var host = section(
      "If this changes, what has to run again",
      "The question a new data cut raises. Pick a dataset or a result and Klew walks forward from it."
    );
    root.appendChild(host);

    if (!ranked.length) {
      host.appendChild(
        el("p", { class: "state", text: "Nothing here has anything downstream of it." })
      );
      return;
    }

    var select = el("select", { class: "picker" });
    ranked.forEach(function (row, index) {
      select.appendChild(
        el("option", { value: String(index), text: dsName(row.entity) })
      );
    });
    host.appendChild(select);

    var answer = el("div", { class: "impact-answer" });
    host.appendChild(answer);

    function show(index) {
      var row = ranked[index];
      answer.textContent = "";
      answer.appendChild(
        impactColumn(
          row.programs.length,
          "programs must run again",
          row.programs,
          "warnish"
        )
      );
      answer.appendChild(
        impactColumn(
          row.outputs.length,
          "results could move",
          row.outputs,
          row.outputs.length ? "badish" : "muted"
        )
      );
    }

    select.addEventListener("change", function () {
      show(Number(select.value));
    });
    show(0);
  }

/* What most of the study hangs off.
   *
   * Datasets only, before — which answered half the question. A shared macro
   * is the other half and often the sharper one: `%bign` is called by thirteen
   * programs and a mistake in it is wrong in thirteen tables at once, with
   * nothing in any of them pointing back at it. A dataset at least appears in
   * the lineage.
   *
   * The two are counted differently and the table says so rather than adding
   * them up. A dataset's reach is what reads it, directly or downstream; a
   * macro's is what calls it. One number over both would be a number that
   * means neither.
   */
  function viewReach(root) {
    var rows = (DATA.impact || [])
      .map(function (i) {
        var entity = byId[i.entity];
        return {
          entity: entity,
          kind: entity && entity.kind === "Output" ? "result" : "dataset",
          programs: (i.downstream_programs || []).length,
          outputs: (i.downstream_outputs || []).length,
        };
      })
      .filter(function (row) {
        return row.entity && row.programs;
      });

    entitiesOf("Macro").forEach(function (macro) {
      var callers = callersOf(macro);
      if (!callers.length) return;
      rows.push({
        entity: macro,
        kind: "shared code",
        programs: callers.length,
        outputs: null,
      });
    });

    if (!rows.length) return;

    rows.sort(function (a, b) {
      return b.programs - a.programs || b.outputs - a.outputs;
    });

    var host = section(
      "The things with the widest reach",
      "Change one of these and most of the study follows. A dataset's reach is everything that reads it, directly or further down; a macro's is everything that calls it."
    );

    var body = el("tbody");
    rows.slice(0, 10).forEach(function (row) {
      body.appendChild(
        el("tr", {}, [
          el("td", { class: "tight" }, [
            entityLink(
              row.entity,
              row.entity.kind === "Macro" ? "%" + row.entity.name.toLowerCase() : dsName(row.entity)
            ),
          ]),
          el("td", { class: "tight muted", text: row.kind }),
          el("td", { class: "num tight", text: String(row.programs) }),
          el("td", {
            class: "num tight" + (row.outputs ? " warnish" : ""),
            text: row.outputs === null ? "—" : String(row.outputs),
          }),
          el("td", { class: "pad" }),
        ])
      );
    });

    host.appendChild(
      el("table", { class: "grid grid-hug" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { class: "tight", text: "Change this" }),
            el("th", { class: "tight", text: "" }),
            el("th", { class: "num tight", text: "Programs affected" }),
            el("th", { class: "num tight", text: "Results affected" }),
            el("th", { class: "pad" }),
          ]),
        ]),
        body,
      ])
    );
    root.appendChild(host);
  }

  function impactColumn(n, label, ids, tone) {
    var host = el("div", { class: "impact-col" });
    host.appendChild(
      el("div", { class: "impact-head" }, [
        el("span", { class: "impact-n " + (n ? tone : "muted"), text: String(n) }),
        el("span", { class: "impact-label", text: label }),
      ])
    );
    host.appendChild(
      el(
        "div",
        { class: "linklist" },
        ids.length
          ? ids.map(function (id) {
              return entityLink(byId[id]);
            })
          : [el("span", { class: "muted", text: "none" })]
      )
    );
    return host;
  }

  // ================================================================== FIX

  /* The worklist. This is the report.
   *
   * Ranked by consequence, not by severity: the first question is "what do I
   * do now", and a severity badge never answered it. Each row carries what is
   * wrong, which file and line, the evidence itself — the log line, the code,
   * the two paths — and what it costs if nothing is done.
   *
   * A reader should be able to work down this list and stop when they run out
   * of time, knowing that what they skipped matters less than what they did. */
  /* The checklist. This is the report.
   *
   * It used to be a flat worklist of occurrences ranked by consequence, which
   * answered "what do I do next" and nothing else. What an audit needs before
   * that is the shape of the whole run: forty-five checks, what each one looks
   * for, and what it found. A check that passed is a fact worth printing —
   * "no dataset is written by two programs" is a claim somebody signs — and a
   * list of only the failures cannot make it.
   *
   * Ordered by importance, and inside an importance by whether anything was
   * found. So the first screen is every Critical check, the ones with findings
   * at the top of that band, and a reader can stop reading at any line and
   * know that everything below it matters less.
   *
   * Four statuses and no severity badges anywhere else on the row: the band
   * heading already said how much this one matters, and repeating it per row
   * is the thing that made the old page unreadable.
   */
  var LEVELS = [
    {
      key: "Critical",
      title: "Critical",
      what: "The deliverable is wrong, missing, or cannot be shown to be right.",
    },
    {
      key: "High",
      title: "High",
      what: "Easy to miss while programming, and it reaches the output badly.",
    },
    {
      key: "Medium",
      title: "Medium",
      what: "May reach the output. Checking and process findings sit here.",
    },
    {
      key: "Low",
      title: "Low",
      what: "Worth fixing. Little or no reach into what ships.",
    },
    {
      key: "Info",
      title: "Worth a look",
      what: "Nothing here reaches the output, and some of it will be a false positive.",
    },
  ];

  function viewFix(root) {
    var checks = DATA.checks || [];
    if (!checks.length) return;

    /* Rows from a previous visit to this screen are gone from the document.
     * Keeping them would mean redrawing nodes nobody can see, and the list
     * growing on every switch between screens. */
    ROWS = {};

    var byRule = {};
    worklist().forEach(function (item) {
      (byRule[item.finding.rule] = byRule[item.finding.rule] || []).push(item);
    });

    var found = checks.filter(function (c) {
      return c.ran && c.instances;
    });

    root.appendChild(
      el("div", { class: "page-head" }, [
        el("h1", { text: "Every check, worst first" }),
        el("p", {
          class: "lede",
          text:
            plural(checks.length, "check") +
            " ran over this study. " +
            found.length +
            " found something; the rest are printed too, because a check that passed is a claim somebody signs.",
        }),
      ])
    );

    LEVELS.forEach(function (level) {
      var mine = checks.filter(function (c) {
        return c.severity === level.key;
      });
      if (!mine.length) return;

      mine.sort(function (a, b) {
        return (b.instances || 0) - (a.instances || 0) || a.name.localeCompare(b.name);
      });

      var host = el("section", { class: "level level-" + level.key.toLowerCase() });
      host.appendChild(
        el("div", { class: "level-head" }, [
          el("h2", { class: "level-title", text: level.title }),
          el("span", {
            class: "level-count",
            text:
              mine.filter(function (c) {
                return c.instances;
              }).length +
              " of " +
              mine.length,
          }),
          el("span", { class: "level-what", text: level.what }),
        ])
      );

      mine.forEach(function (check) {
        host.appendChild(checkRow(check, byRule[check.rule] || []));
      });
      root.appendChild(host);
    });
  }

  function checkRow(check, items) {
    var open = items.length > 0;
    var host = el("details", { class: "check" + (open ? " check-found" : "") });

    host.appendChild(
      el("summary", { class: "check-head" }, [
        el("span", { class: "check-name", text: check.name || check.rule }),
        el("span", { class: "check-what", text: check.looks_for || "" }),
        el("span", { class: "check-status " + statusTone(check) }, [
          el("span", { text: statusWord(check) }),
        ]),
      ])
    );

    if (!items.length) {
      // "Found none" is a claim about the check, not about this list. A
      // Limitation outside Traceability is kept out of the worklist on
      // purpose — RISK005 is a statement about Klew's own coverage, not work
      // for a programmer — but the check still found something, and the badge
      // beside this line says so. Printing "Klew looked and found none" under
      // a badge reading "2 findings" is the one thing a checklist must never
      // do, because the checklist is what somebody signs.
      host.appendChild(
        el("p", {
          class: "check-empty",
          text: check.ran && check.instances ? elsewhereWords(check) : passWords(check),
        })
      );
      return host;
    }

    var list = el("ol", { class: "work" });
    items.forEach(function (item) {
      var node = workRow(item);
      /* Registered here rather than inside workRow, which is also called to
       * redraw: registering there would add a second entry for every row every
       * time one was clicked. */
      (ROWS[keyOf(item)] = ROWS[keyOf(item)] || []).push({
        node: node,
        item: item,
      });
      list.appendChild(node);
    });
    host.appendChild(list);
    return host;
  }

  /* Four words, and each says something different about why a line is quiet.
   * "Pass" is a result. "Not run" is an absence of one, and the two were the
   * same colour and the same wording for as long as this page existed. */
  function statusWord(check) {
    if (!check.ran) return "not run";
    if (!check.instances) return "pass";
    if (allClosed(check)) return "closed";
    return plural(check.instances, "finding");
  }

  function statusTone(check) {
    if (!check.ran) return "muted";
    if (!check.instances) return "ok";
    if (allClosed(check)) return "muted";
    return "badish";
  }

  /* A check whose every finding a reviewer has dispositioned.
   *
   * Not a pass — it found something, and saying "pass" would erase the
   * decision along with the finding. Quiet, because there is nothing left to
   * do on this line and it should stop competing with the lines that have.
   *
   * This branch used to read `check.accepted`, a field no CheckSummary has
   * ever carried, so it was dead from the day it was written and no screen
   * ever showed the word. */
  function allClosed(check) {
    var mine = FINDINGS.filter(function (f) {
      return f.rule === check.rule;
    });
    if (!mine.length) return false;
    return mine.every(findingClosed);
  }

  function passWords(check) {
    if (!check.ran) {
      // The reason comes from the run rather than being assumed. It used to
      // say "switched off in klew.toml" for every skip, which was a guess —
      // and wrong for a rule that could not be applied to this study at all.
      return (
        "Not checked: " +
        (check.skipped_because || "no reason recorded") +
        ". Nothing is known about it either way."
      );
    }
    return "Klew looked and found none: " + (check.looks_for || check.name) + ".";
  }

  /* The check found something, and the rows for it are not on this card.
   * Says where they are rather than pretending there were none. */
  function elsewhereWords(check) {
    return (
      plural(check.instances, "finding") +
      ", shown with what Klew could not follow rather than as work to do: " +
      (check.looks_for || check.name) +
      "."
    );
  }

  /* Rank. Four bands, and within a band the order the rules produced.
   *
   * The bands are about consequence to the study, which is the only ordering
   * a person can act on:
   *
   *   1  a number that ships may be wrong
   *   2  something that should ship is missing or empty
   *   3  a result cannot be traced back to its source
   *   4  everything else — real, and it can wait
   */
  function rankOf(f) {
    var name = checkName(f.rule);
    var wrongNumber = [
      "Runs that did not do what the code says",
      "Comparisons that allow differences",
      "Comparisons whose result nothing reads",
      "Datasets written by more than one program",
      "Data read before the program that builds it runs",
      "Steps that use whatever ran before them",
      "Datasets rebuilt from themselves",
      "Files joined without saying what to match on",
      "Checking programs that look copied from the program they check",
      "Value lists defined in two places",
      "Two files that need each other",
      "Programs run in an order the data contradicts",
      "Files Klew could not read to the end",
    ];
    var missing = [
      "Results that were produced and are not there",
      "Files that exist and hold nothing",
      "Programs with no run log",
      "Comparisons with nothing kept to show for them",
      "Programs nothing runs",
      "Value lists used but never defined",
      "Runs with the log switched off",
      "Logs belonging to no program",
    ];
    if (wrongNumber.indexOf(name) > -1) return 1;
    if (missing.indexOf(name) > -1) return 2;
    if (f.category === "Traceability") return 3;
    return 4;
  }

  /* ---- Review: where each finding stands with the person reading it ----
   *
   * Two places hold it, and they are not equals. `klew-review.json` beside the
   * study is the record: it is what the next run reads, what a colleague sees,
   * and what an inspector is shown. The browser's storage holds edits that
   * have not been saved to that file yet, so that closing a tab halfway
   * through a review does not lose the morning's work.
   *
   * So the file always wins on load, and anything in storage that disagrees
   * with it is shown as unsaved rather than silently applied — a reviewer must
   * never be looking at a disposition that exists nowhere but their own
   * browser without being told. */
  var REVIEW_STATES = [
    { key: "open", word: "Open", hint: "Nobody has looked at this yet." },
    { key: "in_review", word: "In review", hint: "Being looked at. Still counts as a thing to fix." },
    { key: "closed", word: "Closed", hint: "Fixed, or reviewed and accepted. Needs a reason." },
  ];

  var REVIEW_STORE_KEY =
    "klew-review:" + ((DATA.project && DATA.project.root) || "") + ":" + ((DATA.project && DATA.project.name) || "");

  /* What the file said, by finding key. The baseline this session is measured
   * against. */
  /* What this report was saved holding.
   *
   * The report carries its own review record, in a block beside the data, and
   * rewrites that block when it is saved. So the reviewer handles one file and
   * never a JSON: they open a report, close findings, press Save, and hand on
   * a report — the way a P21 report is one file you send to somebody.
   *
   * Read from the block rather than assembled from the findings, because the
   * block is the whole record. It holds decisions about findings this run did
   * not produce as well, and those have to survive a save or the first person
   * to press it deletes them. */
  var REVIEWED_ON_DISK = {};
  (function () {
    var held = (window.KLEW_REVIEW || {}).reviews || [];
    held.forEach(function (entry) {
      if (!entry || !entry.key || !entry.status || entry.status === "open") return;
      REVIEWED_ON_DISK[entry.key] = {
        status: entry.status,
        reason: entry.reason || "",
        who: entry.who || "",
        date: entry.date || "",
      };
    });

    /* A report written before reports carried the block. The findings still
     * hold what matched them, which is most of it. */
    if (!held.length) {
      FINDINGS.forEach(function (f) {
        if (f.review && f.key) REVIEWED_ON_DISK[f.key] = f.review;
        (f.instances || []).forEach(function (i) {
          if (i.review && i.key) REVIEWED_ON_DISK[i.key] = i.review;
        });
      });
      (DATA.reviews_unmatched || []).forEach(function (entry) {
        if (entry && entry.key && entry.review) REVIEWED_ON_DISK[entry.key] = entry.review;
      });
    }
  })();

  var REVIEWS = {};
  Object.keys(REVIEWED_ON_DISK).forEach(function (key) {
    REVIEWS[key] = REVIEWED_ON_DISK[key];
  });

  /* Rows on screen, by finding key, so that setting a disposition on one
   * occurrence updates every row of the same finding. */
  var ROWS = {};

  function storage() {
    /* A report opened straight off a filesystem, or in a browser with storage
     * switched off, throws on the first access rather than returning null. The
     * review still works for the length of the session; only the autosave is
     * lost, and the banner tells the reader to save the file. */
    try {
      return window.localStorage || null;
    } catch (error) {
      return null;
    }
  }

  function loadUnsaved() {
    var store = storage();
    if (!store) return;
    var raw = null;
    try {
      raw = store.getItem(REVIEW_STORE_KEY);
    } catch (error) {
      return;
    }
    if (!raw) return;
    var held = null;
    try {
      held = JSON.parse(raw);
    } catch (error) {
      /* Storage this report wrote and cannot read back is not worth a stack
       * trace on the reader's screen; the file on disk is still authoritative
       * and the review starts from it. */
      return;
    }
    Object.keys(held.reviews || {}).forEach(function (key) {
      REVIEWS[key] = held.reviews[key];
    });
  }

  function saveUnsaved() {
    var store = storage();
    if (!store) return;
    try {
      store.setItem(REVIEW_STORE_KEY, JSON.stringify({ reviews: REVIEWS }));
    } catch (error) {
      /* Full, or private browsing. Nothing to do about it here — the reader
       * still has Save review, which is the copy that counts. */
    }
  }

  function reviewOf(key) {
    return (key && REVIEWS[key]) || null;
  }

  function statusOf(key) {
    var review = reviewOf(key);
    return (review && review.status) || "open";
  }

  function isClosed(key) {
    return statusOf(key) === "closed";
  }

  /* What this row is dispositioned as — the occurrence, not the finding.
   *
   * Nine duplicated blocks sit in nine files and are nine pieces of work,
   * fixed by different people on different days. One decision covering all of
   * them is not a decision anybody made. A finding with no occurrences is its
   * own single row and uses its own key. */
  function keyOf(item) {
    return item.key || item.finding.key || "";
  }

  /* A whole finding, for the checklist: closed only when every occurrence is,
   * because eight of nine closed is still one thing to fix. */
  function findingClosed(f) {
    if (f.instances && f.instances.length) {
      return f.instances.every(function (i) {
        return isClosed(i.key);
      });
    }
    return isClosed(f.key);
  }

  /* Whether this session has said anything the file on disk does not. */
  function unsavedKeys() {
    var same = function (a, b) {
      if (!a && !b) return true;
      if (!a || !b) return false;
      return (
        a.status === b.status && a.reason === b.reason && a.who === b.who && a.date === b.date
      );
    };
    var keys = {};
    Object.keys(REVIEWS).forEach(function (k) {
      keys[k] = true;
    });
    Object.keys(REVIEWED_ON_DISK).forEach(function (k) {
      keys[k] = true;
    });
    return Object.keys(keys).filter(function (k) {
      return !same(REVIEWS[k], REVIEWED_ON_DISK[k]);
    });
  }

  function setReview(key, status, reason, who) {
    if (status === "open") delete REVIEWS[key];
    else {
      REVIEWS[key] = {
        status: status,
        reason: reason || "",
        who: who || "",
        date: today(),
      };
    }
    saveUnsaved();
  }

  /* ISO, because it sorts and because it is the one format nobody misreads as
   * a different date. Klew does not parse this field; a person does. */
  function today() {
    var now = new Date();
    var pad = function (n) {
      return (n < 10 ? "0" : "") + n;
    };
    return now.getFullYear() + "-" + pad(now.getMonth() + 1) + "-" + pad(now.getDate());
  }

  var REVIEWER_KEY = "klew-reviewer";

  function reviewer() {
    var store = storage();
    if (!store) return "";
    try {
      return store.getItem(REVIEWER_KEY) || "";
    } catch (error) {
      return "";
    }
  }

  function rememberReviewer(name) {
    var store = storage();
    if (!store) return;
    try {
      store.setItem(REVIEWER_KEY, name);
    } catch (error) {
      /* Then they type their name again next time. */
    }
  }

  /* The bar that says what this session has changed and gets it onto disk.
   *
   * Present only once something has been said, because a report nobody has
   * reviewed does not need a save button explaining itself. */
  var reviewBar = null;

  function refreshReviewBar() {
    var unsaved = unsavedKeys().length;
    if (!unsaved) {
      if (reviewBar && reviewBar.parentNode) {
        reviewBar.parentNode.removeChild(reviewBar);
        reviewBar = null;
      }
      return;
    }

    if (!reviewBar) {
      reviewBar = el("div", { class: "review-bar", id: "klew-review-bar" });
      document.body.appendChild(reviewBar);
    }
    reviewBar.textContent = "";

    reviewBar.appendChild(
      el("span", {
        class: "review-bar-what",
        text:
          plural(unsaved, "finding") +
          " dispositioned in this browser and not yet saved into the report.",
      })
    );

    var save = el("button", { type: "button", class: "review-save", text: "Save report" });
    save.addEventListener("click", saveReport);
    reviewBar.appendChild(save);

    /* A copy somewhere else — the validation folder, a shared drive, an email
     * attachment. Only inside the app, because a browser cannot be asked where
     * to put a file; it only ever downloads. */
    if (window.ipc && window.ipc.postMessage) {
      var copy = el("button", { type: "button", class: "review-state", text: "Export a copy…" });
      copy.addEventListener("click", exportReport);
      reviewBar.appendChild(copy);
    }
  }

  /* The report, with this session's decisions in it, written wherever the
   * reader chooses. The app asks where and does the writing. */
  function exportReport() {
    window.klewExported = function (said) {
      savedWhere(said);
    };
    window.ipc.postMessage(
      JSON.stringify({ cmd: "export-report", reviews: decisionsForApp() })
    );
  }

  /* This session's decisions, in the shape the review record uses.
   *
   * A few KB. The application rebuilds the report around them from the audit
   * it already holds, so the page never sends a document back — sending one
   * was what took the process down. */
  function decisionsForApp() {
    return Object.keys(REVIEWS)
      .sort()
      .map(function (key) {
        var r = REVIEWS[key];
        return {
          key: key,
          status: r.status,
          reason: r.reason || "",
          who: r.who,
          date: r.date,
        };
      });
  }

  /* Saves the report, with the decisions inside it.
   *
   * One artifact. The reviewer opens a report, closes findings, presses this,
   * and gets a report back — no sidecar file to keep beside the study, to
   * remember to send, or to lose. The next run reads the decisions out of it.
   *
   * The trick is that the page can rebuild itself: everything on screen was
   * drawn from the data block at load, so emptying what was drawn leaves the
   * original document — head, data, review, script — and serialising that is a
   * report that opens and draws itself again. Without the emptying the saved
   * file would carry both the data and a copy of everything drawn from it, and
   * would grow every time it was saved. */
  function saveReport() {
    /* Inside the Klew window, the app writes the file — and it is handed the
     * decisions, never the report.
     *
     * The first version of this sent the whole serialised report back, 1.26 MB
     * as a single string on every save, and the application died. It was the
     * wrong shape as well as too big: the process on the other end is already
     * holding the audit these decisions belong to, so all it needs is what was
     * decided. What comes back is a few KB.
     *
     * A page in a browser has no such helper, and cannot write over the file
     * it was opened from — the best it can do is download a second copy, which
     * lands in Downloads under a name like "audit (1).html" and is not the file
     * the next run reads. So that path still serialises the whole document. */
    if (window.ipc && window.ipc.postMessage) {
      window.klewSaved = function (said) {
        if (String(said).indexOf("Could not save") === 0) {
          saidAfterSaving(said, null);
          return;
        }
        REVIEWED_ON_DISK = {};
        Object.keys(REVIEWS).forEach(function (key) {
          REVIEWED_ON_DISK[key] = REVIEWS[key];
        });
        /* Say where it went, with the whole path.
         *
         * The bar used to just disappear, and "I don't know where it is
         * saving" was the first thing anybody said about it. A save that does
         * not name the file it wrote is indistinguishable from one that did
         * nothing. */
        savedWhere(said);
      };
      window.ipc.postMessage(
        JSON.stringify({ cmd: "save-report", reviews: decisionsForApp() })
      );
      return;
    }

    var text = reportBytes();
    if (text === null) return;
    var name = reportName();
    try {
      var blob = new Blob([text], { type: "text/html" });
      var url = URL.createObjectURL(blob);
      var link = el("a", { href: url, download: name });
      document.body.appendChild(link);
      link.click();
      document.body.removeChild(link);
      window.setTimeout(function () {
        URL.revokeObjectURL(url);
      }, 0);
    } catch (error) {
      saidAfterSaving("This browser would not write the report: " + error.message, null);
      return;
    }

    REVIEWED_ON_DISK = {};
    Object.keys(REVIEWS).forEach(function (key) {
      REVIEWED_ON_DISK[key] = REVIEWS[key];
    });
    savedWhere("Downloaded " + name + ". Your browser puts it wherever downloads go.");
  }

  /* This report as a file, with the decisions of this session inside it.
   *
   * Returns null and says why when it cannot. Shared by Save and Export so the
   * two cannot drift into producing different bytes.
   *
   * The trick is that the page can rebuild itself: everything on screen was
   * drawn from the data block at load, so emptying what was drawn leaves the
   * original document — head, data, review, script — and serialising that is a
   * report that opens and draws itself again. Without the emptying the saved
   * file would carry both the data and a copy of everything drawn from it, and
   * would grow every time it was saved. */
  function reportBytes() {
    var block = document.getElementById("klew-review");
    if (!block) {
      saidAfterSaving(
        "This report was written by an older Klew that cannot hold a review. " +
          "Re-run the audit to get one that can.",
        null
      );
      return null;
    }

    var reviews = Object.keys(REVIEWS)
      .sort()
      .map(function (key) {
        var r = REVIEWS[key];
        return {
          key: key,
          status: r.status,
          reason: r.reason || "",
          who: r.who,
          date: r.date,
        };
      });

    /* Escaped exactly as klew-report escapes it, so a reason mentioning a
     * closing script tag cannot end the block and take the rest of the file
     * with it. The reader undoes this on the way back in. */
    block.textContent = JSON.stringify({ reviews: reviews }).split("</").join("<\\/");

    var app = document.getElementById("app");
    var drawer = document.getElementById("klew-detail");
    var bar = reviewBar;
    var text;
    try {
      /* The panel and the save bar are appended to <body>, so they are not
       * inside #app and have to be taken out by hand. A saved report that
       * opened with somebody else's source panel already on screen would be a
       * strange thing to hand to an inspector. */
      if (drawer && drawer.parentNode) drawer.parentNode.removeChild(drawer);
      if (bar && bar.parentNode) bar.parentNode.removeChild(bar);
      if (app) app.textContent = "";
      text = "<!DOCTYPE html>\n" + document.documentElement.outerHTML;
    } finally {
      /* Whatever happened, the reader gets their page back. */
      if (bar) document.body.appendChild(bar);
      if (drawer) document.body.appendChild(drawer);
      mount();
    }

    return text;
  }

  /* What the saved report is called.
   *
   * The name it already has, so saving over the original is one click in the
   * browser's own dialog. A browser that will not overwrite adds its own
   * "(1)", which is the browser's convention and not something to invent a
   * different one for. */
  function reportName() {
    var here = String(window.location && window.location.pathname ? window.location.pathname : "");
    var last = here.split("/").pop();
    return last && /\.html?$/i.test(last) ? last : "audit.html";
  }

  /* Where the file went, left on screen until the reader dismisses it.
   *
   * Not a toast that fades: the whole complaint was not knowing where the file
   * had gone, and an answer that disappears after three seconds is the same
   * complaint with extra steps. */
  function savedWhere(said) {
    if (!reviewBar) {
      reviewBar = el("div", { class: "review-bar", id: "klew-review-bar" });
      document.body.appendChild(reviewBar);
    }
    reviewBar.textContent = "";
    reviewBar.appendChild(el("span", { class: "review-bar-what saved", text: said }));

    var close = el("button", { type: "button", class: "review-state", text: "Dismiss" });
    close.addEventListener("click", function () {
      if (reviewBar && reviewBar.parentNode) {
        reviewBar.parentNode.removeChild(reviewBar);
        reviewBar = null;
      }
    });
    reviewBar.appendChild(close);
  }

  /* What the save did, said in the page.
   *
   * Not an alert: a dialog is suppressed in a sandboxed frame and under some
   * browser policies, and a save that silently appears to do nothing is how a
   * reviewer concludes the report is broken and stops using it. */
  function saidAfterSaving(message, text) {
    if (!reviewBar) return;
    var note = el("div", { class: "review-said" }, [el("span", { text: message })]);
    if (text) {
      var box = el("textarea", { class: "review-input", rows: "8", readonly: "readonly" });
      box.value = text;
      note.appendChild(box);
    }
    reviewBar.appendChild(note);
  }

  function worklist() {
    var out = [];

    FINDINGS.forEach(function (f) {
      if (f.kind === "Limitation" && f.category !== "Traceability") return;

      var rows = f.instances && f.instances.length ? f.instances : null;
      if (!rows) {
        out.push({
          finding: f,
          title: f.title,
          at: (f.locations || [])[0],
          label: "",
          key: f.key,
          rank: rankOf(f),
        });
        return;
      }
      rows.forEach(function (i) {
        out.push({
          finding: f,
          title: f.title,
          at: i.at,
          label: i.label,
          key: i.key,
          rank: rankOf(f),
        });
      });
    });

    var sev = { Critical: 0, High: 1, Medium: 2, Low: 3, Info: 4 };
    out.sort(function (a, b) {
      return (
        a.rank - b.rank ||
        sev[a.finding.severity] - sev[b.finding.severity] ||
        String(a.label).localeCompare(String(b.label))
      );
    });
    return out;
  }



  function workRow(item) {
    var f = item.finding;
    var host = el("li", { class: "work-row band-" + item.rank });

    // No band word on the row. The importance heading above the check says
    // it once for every occurrence under it, and saying it again on each was
    // the thing that turned this page into forty rows of shouting.
    host.appendChild(el("div", { class: "work-title", text: item.label || item.title }));

    /* Where. A file and a line, always — a programmer must be able to open it
     * without asking Klew a second question.
     *
     * Unless the finding is about a file rather than a line, in which case
     * the span is a placeholder the contract requires and pointing at it
     * sends the reader to an unrelated program. */
    if (item.at && !placeless(f)) {
      host.appendChild(el("div", { class: "work-at" }, [whereLink(item.at)]));
    }

    var said = evidenceOf(item);
    if (said) host.appendChild(el("pre", { class: "work-code", text: said }));

    host.appendChild(el("div", { class: "work-what", text: f.detail }));

    var cost = consequenceOf(item);
    if (cost) host.appendChild(el("div", { class: "work-cost", text: cost }));

    if (f.remedy) {
      host.appendChild(
        el("div", { class: "work-do" }, [
          el("b", { text: "Do" }),
          el("span", { text: f.remedy }),
        ])
      );
    }

    host.appendChild(reviewControl(f, host, item));

    var tech = el("details", { class: "tech" });
    tech.appendChild(el("summary", { text: "Check: " + checkName(f.rule) }));
    tech.appendChild(
      el("div", {
        class: "tech-body",
        text: f.rule + " · " + f.category + " · " + f.severity,
      })
    );
    host.appendChild(tech);

    if (isClosed(keyOf(item))) {
      host.setAttribute("class", host.getAttribute("class") + " is-closed");
    }
    return host;
  }

  /* Open / In review / Closed, on the row the reader is already looking at.
   *
   * The disposition belongs to the occurrence. This row and no other: nine
   * duplicated blocks are nine files, nine fixes and nine decisions, and the
   * first version of this set all nine from one click. */
  function reviewControl(finding, row, item) {
    var host = el("div", { class: "review" });
    var key = keyOf(item);
    var current = statusOf(key);
    var review = reviewOf(key);

    REVIEW_STATES.forEach(function (state) {
      var mine = state.key === current;
      var button = el("button", {
        type: "button",
        class: "review-state" + (mine ? " is-on" : ""),
        title: state.hint,
        text: state.word,
      });
      button.addEventListener("click", function () {
        if (mine) return;
        chooseStatus(key, state.key, row, item);
      });
      host.appendChild(button);
    });

    if (review) {
      var said = review.who + (review.date ? ", " + review.date : "");
      host.appendChild(el("span", { class: "review-who", text: said }));
      if (review.reason) {
        host.appendChild(el("div", { class: "review-why", text: review.reason }));
      }
    }
    return host;
  }

  /* Closing asks for a reason and a name; the other two do not.
   *
   * A close with no rationale is the thing the review record exists to
   * prevent, and the run refuses one — so the report must not be able to write
   * a file the next run will reject. In review asks only who, because
   * requiring a written justification to say "I am looking at this" is how you
   * get nobody saying it.
   *
   * Asked in the row rather than with window.prompt. A prompt is suppressed
   * outright in a sandboxed frame and by some browser policies, and a
   * suppressed prompt returns null — which is indistinguishable from the
   * reviewer pressing Cancel. The button then does nothing, says nothing, and
   * the reader is left believing the report is broken or, worse, that they
   * closed something they did not. */
  function chooseStatus(key, status, row, item) {
    if (status === "open") {
      setReview(key, "open");
      redrawRow(row, item);
      return;
    }
    openReviewForm(key, status, row, item);
  }

  function openReviewForm(key, status, row, item) {
    if (!row) return;
    var existing = row.querySelector ? row.querySelector(".review-form") : null;
    if (existing && existing.parentNode) existing.parentNode.removeChild(existing);

    var previous = reviewOf(key) || {};
    var host = el("form", { class: "review-form" });
    var problem = el("div", { class: "review-problem" });

    var who = el("input", {
      type: "text",
      class: "review-input",
      name: "who",
      placeholder: "Your name",
      "aria-label": "Your name, for the record",
    });
    who.value = previous.who || reviewer();
    host.appendChild(
      el("label", { class: "review-field" }, [
        el("span", { class: "review-label", text: "Who" }),
        who,
      ])
    );

    var why = null;
    if (status === "closed") {
      why = el("textarea", {
        class: "review-input",
        name: "reason",
        rows: "3",
        placeholder: "Fixed, or reviewed and accepted because —",
        "aria-label": "Why this is closed",
      });
      why.value = previous.reason || "";
      host.appendChild(
        el("label", { class: "review-field" }, [
          el("span", { class: "review-label", text: "Why" }),
          why,
        ])
      );
    }

    var save = el("button", {
      type: "submit",
      class: "review-save",
      text: status === "closed" ? "Close it" : "Mark in review",
    });
    var cancel = el("button", { type: "button", class: "review-state", text: "Cancel" });
    cancel.addEventListener("click", function () {
      if (host.parentNode) host.parentNode.removeChild(host);
    });
    host.appendChild(el("div", { class: "review-actions" }, [save, cancel]));
    host.appendChild(problem);

    var submit = function (event) {
      if (event && event.preventDefault) event.preventDefault();
      var name = String(who.value || "").trim();
      if (!name) {
        problem.textContent = "A disposition needs a name against it.";
        return;
      }
      var reason = why ? String(why.value || "").trim() : "";
      if (status === "closed" && !reason) {
        problem.textContent =
          "Closing needs a reason. It is the part an inspector reads, and a run " +
          "refuses a close without one.";
        return;
      }
      rememberReviewer(name);
      setReview(key, status, reason, name);
      redrawRow(row, item);
    };

    host.addEventListener("submit", submit);
    /* Older browsers do not fire submit on a button click inside a form built
     * this way, and this one has to work from a file:// path on whatever is
     * installed on the validation machine. */
    save.addEventListener("click", submit);

    row.appendChild(host);
    if (who.focus) who.focus();
  }

  /* Every row on screen for this occurrence, redrawn.
   *
   * Usually one. A key can appear twice where the same occurrence is listed on
   * two screens, and both have to agree — a reader who set a row on one screen
   * and saw it still Open on another would be right to distrust the page. */
  function redrawRow(row, item) {
    var mine = ROWS[keyOf(item)] || [];
    if (!mine.length && row && row.parentNode) {
      row.parentNode.replaceChild(workRow(item), row);
    }
    mine.forEach(function (entry) {
      if (!entry.node || !entry.node.parentNode) return;
      var fresh = workRow(entry.item);
      entry.node.parentNode.replaceChild(fresh, entry.node);
      entry.node = fresh;
    });
    refreshReviewBar();
  }

  /* The evidence itself: the log line, the code, the two paths.
   *
   * A programmer fixing something should not have to open the file to know
   * what they are looking at. Where Klew has the actual text it shows it. */
  function evidenceOf(item) {
    /* The log first, and the ordering matters.
     *
     * A finding about a log points its span at the *program*, so the source
     * snippet for it is whatever happens to be at the top of that file — on
     * the first build of this screen every log row showed the program's
     * header comment, which tells a reader nothing about the error. The lines
     * from the log are the evidence; the program is only where to go. */
    var log = (DATA.logs || []).find(function (l) {
      return item.label && String(item.label).indexOf(l.path) === 0;
    });
    if (log) {
      return (log.entries || [])
        .slice(0, 5)
        .map(function (e) {
          return log.path + ":" + e.line + "   " + e.text;
        })
        .join("\n");
    }

    /* This occurrence's lines, not the finding's.
     *
     * `finding.snippet` is captured once, from the first location. A finding
     * aggregating nine duplicated blocks has nine rows and had one snippet, so
     * all nine showed the first block's code — the same lines nine times, each
     * under a different path and line number. Where the file's source is in
     * the report the row builds its own; the finding-level snippet stays as
     * the fallback for a report written with --no-snippets. */
    if (item.at && sourceById[item.at.file] !== undefined) {
      var own = snippetAt(item.at);
      if (own) return own;
    }

    if (item.finding.snippet) return item.finding.snippet.trim();
    return null;
  }

  /* A few lines either side of a span, numbered as the file numbers them. */
  function snippetAt(span) {
    var text = sourceById[span.file];
    if (text === undefined) return null;

    var lines = String(text).split(/\r\n|\r|\n/);
    var context = 2;
    var first = Math.max(1, span.line_start - context);
    var last = Math.min(lines.length, (span.line_end || span.line_start) + context);
    var out = [];
    for (var number = first; number <= last; number++) {
      var label = String(number);
      while (label.length < 5) label = " " + label;
      out.push(label + " | " + lines[number - 1]);
    }
    return out.length ? out.join("\n") : null;
  }

  /* What it costs if nothing is done, in the study's own terms: the outputs
   * downstream of the program this is about. */
  function consequenceOf(item) {
    var program = programFor(item.at);
    if (!program) return null;

    var impact = (DATA.impact || []).find(function (i) {
      return i.entity === program.id;
    });
    var outputs = impact ? impact.downstream_outputs || [] : [];
    if (!outputs.length) return null;

    var names = outputs
      .slice(0, 4)
      .map(function (id) {
        return byId[id] ? dsName(byId[id]) : "?";
      })
      .join(", ");
    return (
      "Downstream: " + names + (outputs.length > 4 ? ", +" + (outputs.length - 4) + " more" : "")
    );
  }

  function programFor(span) {
    if (!span) return null;
    var path = fileById[span.file];
    return (DATA.entities || []).find(function (e) {
      return e.kind === "Program" && e.raw_name === path;
    });
  }

  // ================================================================= TRACE

  /* One block per output: every step from raw data to the file that ships.
   *
   * Built to be read by somebody who has been asked "where did this number
   * come from", and to be printed and put in a validation file. */
  /* Where each result comes from.
   *
   * Sixteen chains, each four to six steps, all open at once: a wall of two
   * hundred lines in which the two that break are indistinguishable from the
   * fourteen that do not. It is one card now, and each result is a line you
   * can open — name, what it is, whether it traces, and how many steps. The
   * broken ones sort first and stay open, because they are the reason anybody
   * opened this card.
   */
  function viewTrace(root) {
    var res = results();
    if (!res.length) return;

    var traced = res.filter(function (d) {
      return d.traceable;
    });

    var host = section(
      "Where each result comes from",
      traced.length +
        " of " +
        res.length +
        " results have a chain Klew could read end to end — every dataset name on the way here is written out in the code rather than built while the job runs. That is not the same as checking the data arrived: a step whose output name Klew cannot resolve leaves a gap it cannot see. WORK datasets are walked through and left out of the count — they are how a program gets from one step to the next, not a step."
    );

    res
      .sort(function (a, b) {
        return (
          (a.traceable === b.traceable ? 0 : a.traceable ? 1 : -1) ||
          a.name.localeCompare(b.name)
        );
      })
      .forEach(function (d) {
        host.appendChild(chainCard(d));
      });
    root.appendChild(host);
  }

  /* Where the study begins. Moved out of "where Klew stopped", which is what
   * these were filed under and is not what they are: a dataset with no
   * producer in this codebase is data that arrived from outside it, and the
   * chains above all terminate here. */
  /* Where the study begins — and two different things were in one list.
   *
   * `RAW.DEMOG` and `REF.LAB_RANGES` arrive from outside the codebase. That is
   * what a study input is, and there is nothing to fix about it.
   *
   * `WORK.BIGN` is not that. A WORK dataset read by a program that nothing in
   * this study writes means one of two things: it is built by a macro whose
   * name Klew could not resolve, or the program depends on something left in
   * WORK by whatever ran before it — which works when the driver runs in
   * order and fails the moment somebody runs that program on its own. Filed
   * under "where the data comes from" it read as a fact about the study; it
   * is a question about six programs.
   */
  /* Where the study begins.
   *
   * Only what arrives from outside the codebase. `RAW.DEMOG` and
   * `REF.LAB_RANGES` are study inputs and there is nothing to fix about them.
   *
   * WORK datasets are filtered out rather than listed. A WORK dataset read by
   * a program that nothing here writes is not where the data comes from — it
   * is a question about that program — and it had no business under this
   * heading. The instances are still in audit.json for a consumer that wants
   * them; the report does not ask the question.
   */
  function viewSources(root) {
    var rows = [];
    EXTERNAL_INPUTS.forEach(function (f) {
      (f.instances || []).forEach(function (i) {
        if (!isWork(i.label)) rows.push(i);
      });
    });
    if (!rows.length) return;

    var host = section(
      "Where the data comes from",
      plural(rows.length, "dataset") +
        " this study reads and nothing in it builds. Every chain ends at one of these, and what is inside them is outside what Klew can see."
    );

    var body = el("tbody");
    rows
      .sort(function (a, b) {
        return String(a.label).localeCompare(String(b.label));
      })
      .forEach(function (i) {
        body.appendChild(
          el("tr", {}, [
            el("td", { class: "mono tight", text: String(i.label).toLowerCase() }),
            el("td", { class: "tight" }, [whereLink(i.at)]),
            el("td", { class: "pad" }),
          ])
        );
      });

    host.appendChild(
      el("table", { class: "grid grid-hug" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { class: "tight", text: "Dataset" }),
            el("th", { class: "tight", text: "First read at" }),
            el("th", { class: "pad" }),
          ]),
        ]),
        body,
      ])
    );
    root.appendChild(host);
  }



  function isWork(name) {
    return String(name).toUpperCase().indexOf("WORK.") === 0;
  }



  function chainCard(d) {
    var steps = d.steps || [];
    var host = el("details", {
      class: "chain" + (d.traceable ? "" : " chain-broken"),
      // A broken chain opens itself. Everything else is one click, and a
      // reader who wants them all has the browser's find.
      open: d.traceable ? undefined : "",
    });

    host.appendChild(
      el("summary", { class: "chain-head" }, [
        el("span", { class: "chain-name", text: dsName(d.entity) }),
        el("span", { class: "chain-type muted", text: d.type }),
        el("span", {
          class: "chain-verdict " + (d.traceable ? "muted" : "badish"),
          text: d.traceable
            ? plural(steps.length, "step") + " back to raw data"
            : "the chain breaks",
        }),
      ])
    );

    if (!steps.length) {
      host.appendChild(
        el("p", { class: "state", text: "No program in this study writes it." })
      );
      return host;
    }

    var table = el("div", { class: "steps" });
    steps.forEach(function (step, index) {
      table.appendChild(
        el("div", { class: "step" }, [
          el("span", { class: "step-n muted", text: String(index + 1) }),
          el(
            "span",
            { class: "step-in" },
            (step.inputs || []).length
              ? (step.inputs || []).map(function (id, at) {
                  return el("span", {}, [
                    at ? el("span", { class: "muted", text: "  " }) : null,
                    el("span", { text: dsName(byId[id]) }),
                  ]);
                })
              : [el("span", { class: "muted", text: "nothing in this study" })]
          ),
          el("span", { class: "step-prog" }, [
            entityLink(byId[step.program], progName(byId[step.program])),
          ]),
          el("span", { class: "step-arrow muted", text: "→" }),
          el("span", { class: "step-out" }, [
            entityLink(byId[step.output], dsName(byId[step.output])),
          ]),
        ])
      );

      if (step.broken) {
        table.appendChild(
          el("div", { class: "step-break" }, [
            el("span", { class: "step-break-name mono", text: step.broken.raw_text }),
            el("span", { text: step.broken.why }),
            whereLink(step.broken.at),
          ])
        );
      }
    });

    host.appendChild(table);
    return host;
  }

  function dsName(entity) {
    return entity ? String(entity.name).toLowerCase() : "?";
  }

  function progName(entity) {
    return entity ? String(entity.raw_name || entity.name).replace(/^.*\//, "") : "?";
  }


  function outputKind(entity) {
    var name = String(entity.name || "").toUpperCase();
    if (name.indexOf("F_") === 0) return "figure";
    if (name.indexOf("L_") === 0) return "listing";
    if (name.indexOf("T_") === 0) return "table";
    if (/\.(CSV|XPT)$/.test(name)) return "transfer";
    return "output";
  }



  /* Every program, measured.
   *
   * Klew computes all of this and the report was showing almost none of it.
   * An audit is a document somebody signs; "how big, how much branching, how
   * well explained, how much depends on it" is the table they read first.
   *
   * Four of the seven columns used to be named for the thing that computes
   * them rather than the thing they tell you — "decision points", "deepest
   * nesting", "used by", "unresolved names". They are named for the question
   * they answer now, and the ones that still need a sentence get one in the
   * legend underneath: once, rather than in every row.
   *
   * "How involved" is gone as a column. It was the branch count drawn a second
   * time as a bar, in the column next to the number — a chart of one value
   * against itself, costing a column to say the same thing twice. The bar sits
   * under the number now.
   */
  function viewMetrics(root) {
    var programs = entitiesOf("Program")
      .filter(function (e) {
        return e.metrics;
      })
      .sort(function (a, b) {
        return b.metrics.cyclomatic_complexity - a.metrics.cyclomatic_complexity;
      });

    if (!programs.length) return;

    var busiest = Math.max.apply(
      null,
      programs.map(function (p) {
        return p.metrics.cyclomatic_complexity;
      })
    );

    var host = section(
      "Every program, measured",
      "Most branching first. A long program with deep nesting and almost no comments is the combination worth opening."
    );
    host.appendChild(metricsLegend());

    var body = el("tbody");
    programs.forEach(function (p) {
      var m = p.metrics;
      var comments = m.loc ? Math.round((m.comment_lines / m.loc) * 100) : 0;
      var share = busiest ? m.cyclomatic_complexity / busiest : 0;

      body.appendChild(
        el("tr", {}, [
          el("td", { class: "tight" }, [entityLink(p, progName(p))]),
          el("td", { class: "num tight", text: count(m.loc) }),
          // The number over its own bar. One column, both readings.
          el("td", { class: "num tight branch-cell" }, [
            el("span", { class: "branch-n", text: String(m.cyclomatic_complexity) }),
            el("span", {
              class: "branch-bar" + (comments < 5 && share > 0.25 ? " hot" : ""),
              style: "width:" + Math.round(share * 100) + "%",
            }),
          ]),
          el("td", {
            class: "num tight" + (comments < 5 ? " thin" : ""),
            text: comments + "%",
          }),
          el("td", { class: "num tight", text: String(m.max_nesting_depth) }),
          el("td", { class: "num tight", text: String(m.fan_in) }),
          el("td", {
            class: "num tight" + (m.unresolvable_ref_count ? " warnish" : ""),
            text: String(m.unresolvable_ref_count),
          }),
          el("td", { class: "pad" }),
        ])
      );
    });

    host.appendChild(
      el("table", { class: "grid grid-hug metrics" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { class: "tight", text: "Program" }),
            el("th", { class: "num tight", text: "Lines" }),
            el("th", { class: "num tight", text: "Branches" }),
            el("th", { class: "num tight", text: "Comments" }),
            el("th", { class: "num tight", text: "Nesting" }),
            el("th", { class: "num tight", text: "Read by" }),
            el("th", { class: "num tight", text: "Names built at run time" }),
            el("th", { class: "pad" }),
          ]),
        ]),
        body,
      ])
    );
    root.appendChild(host);
  }

  /* What each column is, in one clause each. Under the table rather than in a
   * tooltip: a reader who does not know what "branches" counts is not going to
   * discover it by hovering, and a reader who does know skips four lines. */
  function metricsLegend() {
    var host = el("dl", { class: "legend" });
    [
      [
        "Branches",
        "how many places the program can take a different path — every if, select, do-while and where. A high number is not a defect; it is how much has to be held in the head at once.",
      ],
      [
        "Nesting",
        "how deep the deepest if-inside-a-do-inside-an-if goes. Past about five, the condition a line runs under stops being readable from the line.",
      ],
      [
        "Read by",
        "how many other programs use something this one writes. A change here reaches all of them.",
      ],
      [
        "Names built at run time",
        "dataset names assembled from macro variables, so Klew cannot say what was read or written. Lineage through these lines is unverified.",
      ],
    ].forEach(function (row) {
      host.appendChild(el("dt", { text: row[0] }));
      host.appendChild(el("dd", { text: row[1] }));
    });
    return host;
  }


  /* Every log, every pattern, with counts.
   *
   * The shape a log check is read in: not "eleven problems" but two of one
   * kind and one of another, which is a morning's work with a place to start.
   */
  /* =========================================================== Run logs
   *
   * The same drawing: the program on the left, the log it wrote in the middle,
   * what SAS said about it on the right, and the lines themselves underneath.
   * One visual idea across the section rather than one per card.
   *
   * The lines are on the page. The thing a reader came here for is the log
   * line, and every previous version of this card made the log line the one
   * thing that would not fit — eleven expanders to read what a grep prints at
   * once. The section folds if somebody does not want it.
   *
   * They stay exactly as SAS printed them. Klew's own wording for the same
   * fact belongs in the worklist, where somebody is deciding what to do;
   * here they are checking what happened, and what they will search for and
   * paste into a ticket is the line itself.
   */
  function viewLogs(root) {
    var logs = DATA.logs || [];
    if (!logs.length) {
      root.appendChild(
        section(
          "Run logs",
          "Klew was given no logs for this study, so nothing here is known about what happened when it ran. That is not the same as a clean run."
        )
      );
      return;
    }

    var dirty = logs
      .filter(function (l) {
        return (l.entries || []).length > 0;
      })
      .map(function (l) {
        return { log: l, tally: sasTally(l) };
      })
      .sort(function (a, b) {
        return (
          b.tally.error - a.tally.error ||
          b.tally.warning - a.tally.warning ||
          b.tally.note - a.tally.note
        );
      });

    var host = section(
      "Run logs",
      plural(logs.length, "log") +
        " read, " +
        (logs.length - dirty.length) +
        " of them clean. The rest are below with their lines, worst first."
    );

    host.appendChild(
      countStrip([
        { n: logs.length, label: "logs read" },
        {
          n: dirty.filter(function (d) {
            return d.tally.error;
          }).length,
          label: "with an ERROR",
          tone: "badish",
        },
        {
          n: dirty.filter(function (d) {
            return d.tally.warning;
          }).length,
          label: "with a WARNING",
          tone: "warnish",
        },
        { n: logs.length - dirty.length, label: "with nothing to read" },
      ])
    );

    if (!dirty.length) {
      host.appendChild(
        el("p", { class: "state ok-strong", text: "Nothing worth reading in any of them." })
      );
      root.appendChild(host);
      return;
    }

    dirty.forEach(function (item) {
      host.appendChild(logFlow(item.log, item.tally));
    });
    root.appendChild(host);
  }

  function logFlow(log, tally) {
    var program = programByPath(log.program);
    var host = el("div", { class: "flow flow-log" });

    host.appendChild(
      el("div", { class: "flow-from" }, [
        program
          ? entityLink(program)
          : el("span", { class: "muted", text: "no program of this name" }),
      ])
    );
    host.appendChild(
      el("div", { class: "flow-hub" }, [
        el("span", { class: "flow-in" }),
        el("span", { class: "mono", text: log.path }),
        el("span", { class: "flow-out" }),
      ])
    );
    host.appendChild(el("div", { class: "flow-to" }, tallyWords(tally)));

    var code = el("code");
    (log.entries || []).forEach(function (entry) {
      var tone = lineTone(entry);
      code.appendChild(el("span", { class: "log-line", text: String(entry.line) }));
      code.appendChild(
        el("span", {
          class: "log-text " + tone,
          text: "  " + String(entry.text || "").trim() + "\n",
        })
      );
    });
    host.appendChild(el("pre", { class: "log-lines" }, [code]));
    return host;
  }

  /* Only the counts that are not zero. Across eleven logs the three columns
   * this replaces were thirty-three cells of which twenty-six held a zero, and
   * the zeros were the loudest thing in the card. */
  function tallyWords(tally) {
    var out = [];
    [
      { n: tally.error, word: "error", tone: "badish" },
      { n: tally.warning, word: "warning", tone: "warnish" },
      { n: tally.note, word: "note", tone: "muted" },
    ].forEach(function (part) {
      if (!part.n) return;
      out.push(el("span", { class: "fact " + part.tone, text: plural(part.n, part.word) }));
    });
    return out;
  }

  function lineTone(entry) {
    var text = String(entry.text || "");
    if (/^\s*ERROR/i.test(text)) return "log-bad";
    if (/^\s*WARNING/i.test(text)) return "log-warn";
    return "";
  }

  /* What SAS wrote at the start of the line, not how Klew banded it. The two
   * disagree on purpose and both are true: an uninitialised variable is a
   * `NOTE:` that means a number is wrong, so it counts as a note here and is
   * High on the worklist. */
  function sasTally(log) {
    var tally = { error: 0, warning: 0, note: 0 };
    (log.entries || []).forEach(function (entry) {
      var text = String(entry.text || "");
      if (/^\s*ERROR/i.test(text)) tally.error += 1;
      else if (/^\s*WARNING/i.test(text)) tally.warning += 1;
      else tally.note += 1;
    });
    return tally;
  }

  function programByPath(path) {
    if (!path) return null;
    return (DATA.entities || []).find(function (e) {
      return e.kind === "Program" && e.raw_name === path;
    });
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

  /* A location, as something you can click to see the code at it.
   *
   * Every location in this report is a path and a line number, and for as long
   * as the only thing behind one was the program's summary page, reading a
   * finding meant leaving the report, finding the study folder and opening the
   * .sas at the right line. Where the source was carried, the line itself is
   * one click away; where it was not, the program page is still better than
   * nothing. */
  function whereLink(span) {
    if (!span) return el("span", {});
    var path = fileById[span.file];
    var program = (DATA.entities || []).find(function (e) {
      return e.kind === "Program" && (e.raw_name === path || e.name === String(path).toUpperCase());
    });

    if (sourceById[span.file] !== undefined) {
      var open = el("button", {
        type: "button",
        class: "where elink",
        title: "Show this line",
        text: where(span),
      });
      open.addEventListener("click", function () {
        openSource(span);
      });
      return open;
    }

    if (!program) return el("span", { class: "where", text: where(span) });

    var node = el("button", { type: "button", class: "where elink", text: where(span) });
    node.addEventListener("click", function () {
      openDetail(program.id);
    });
    return node;
  }

  /* The file, with the span's lines marked, in the detail panel.
   *
   * Whole file rather than a window around the line: the question a reader has
   * at a finding is rarely answered by the five lines it names. A `set` with no
   * `by` is understood by looking at the `proc sort` above it, and a hardcoded
   * subject id by reading the block it sits in. */
  function openSource(span) {
    var text = sourceById[span.file];
    if (text === undefined) return;

    var path = fileById[span.file] || "?";
    var host = detailHost();
    host.textContent = "";
    host.removeAttribute("hidden");
    document.body.classList.add("has-detail");

    var close = el("button", { type: "button", class: "detail-close", text: "Close" });
    close.addEventListener("click", closeDetail);

    host.appendChild(
      el("div", { class: "detail-head" }, [
        el("div", {}, [
          el("div", { class: "detail-kind", text: "source" }),
          el("h2", { text: path }),
        ]),
        close,
      ])
    );

    var body = el("div", { class: "detail-body" });
    host.appendChild(body);
    safely(function (into) {
      var program = (DATA.entities || []).find(function (e) {
        return (
          e.kind === "Program" && (e.raw_name === path || e.name === String(path).toUpperCase())
        );
      });
      if (program) {
        var toDetail = el("button", {
          type: "button",
          class: "elink",
          text: "What this program reads and writes",
        });
        toDetail.addEventListener("click", function () {
          openDetail(program.id);
        });
        into.appendChild(el("p", {}, [toDetail]));
      }
      into.appendChild(sourceListing(text, span));
    }, body);
  }

  /* The lines, numbered, with the span's own lines marked.
   *
   * Numbered from the file rather than from the window, because the number in
   * the finding is a file line number and two numbering schemes on one screen
   * is how a reader ends up looking at the wrong statement. */
  function sourceListing(text, span) {
    var lines = String(text).split(/\r\n|\r|\n/);
    var first = span ? span.line_start : 0;
    var last = span ? span.line_end || span.line_start : 0;
    var host = el("pre", { class: "source" });
    var marked = null;

    lines.forEach(function (line, index) {
      var number = index + 1;
      var hit = number >= first && number <= last;
      var row = el("span", { class: hit ? "source-line is-here" : "source-line" }, [
        el("span", { class: "source-number", text: String(number) }),
        el("span", { class: "source-text", text: line }),
      ]);
      if (hit && !marked) marked = row;
      host.appendChild(row);
    });

    /* Scrolled after the panel has the node, or there is nothing to scroll
     * within. A file shorter than the panel simply does not move. */
    if (marked && marked.scrollIntoView) {
      window.setTimeout(function () {
        try {
          marked.scrollIntoView({ block: "center" });
        } catch (error) {
          /* A stub DOM has no layout to scroll. The lines are on the screen
           * either way, which is the part that matters. */
        }
      }, 0);
    }
    return host;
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

  // ============================================================== INVENTORY

  /* What is actually here.
   *
   * The reference half of the report: a lead opens this to answer "where is
   * that defined" and "what do I pass it", not to be told anything is wrong.
   * Nothing here is a finding; the flags link across to the worklist. */
  function viewMacros(root) {
    var macros = entitiesOf("Macro");
    if (!macros.length) return;

    var used = macros.filter(function (m) {
      return callersOf(m).length > 0;
    });

    var host = section(
      "Macros",
      used.length + " of " + macros.length + " are called somewhere in this study."
    );

    var body = el("tbody");
    macros
      .slice()
      .sort(function (a, b) {
        return a.name.localeCompare(b.name);
      })
      .forEach(function (macro) {
        var callers = callersOf(macro).length;
        body.appendChild(
          el("tr", { class: callers ? "" : "dimmed" }, [
            el("td", {}, [entityLink(macro, "%" + macro.name.toLowerCase())]),
            // The signature, not a count. The first question about a macro you
            // did not write is what to pass it.
            el("td", { class: "mono args", text: "(" + (macro.params || []).join(", ") + ")" }),
            el("td", {
              class: "mono",
              text: macro.defined_at
                ? shortWhere(macro.defined_at)
                : macro.is_external
                  ? "outside this study"
                  : "not found",
            }),
            el("td", { class: "num", text: callers ? String(callers) : "—" }),
          ])
        );
      });

    host.appendChild(
      el("table", { class: "grid" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { text: "Macro" }),
            el("th", { text: "Arguments" }),
            el("th", { text: "Defined at" }),
            el("th", { class: "num", text: "Called" }),
          ]),
        ]),
        body,
      ])
    );
    root.appendChild(host);
  }

  /* What a program writes, in one cell. Names it can, counts what it cannot:
   * "work.dm, sdtm.dm, +1 built at run time" is honest about both halves,
   * where listing the fabricated identity would put Klew's internals on the
   * page and dropping it silently would overstate what is known. */
  /* "+1 built at run time" was Klew talking to itself. It means a dataset is
   * written here whose name is assembled from macro variables, so Klew knows
   * that a write happened and not what was written. Said plainly it is a fact
   * about this program that a reader can act on; in four words it was a
   * riddle. */
  function writesText(names, unresolved) {
    var parts = names.slice(0, 3);
    if (names.length > 3) parts.push("+" + (names.length - 3) + " more");
    if (unresolved) {
      parts.push(
        "+" + plural(unresolved, "dataset") + " whose name is built while it runs"
      );
    }
    return parts.join(", ") || "nothing that outlives the run";
  }

  function callersOf(entity) {
    return (edgesTo[entity.id] || []).filter(function (e) {
      return e.kind === "Calls";
    });
  }

  function shortWhere(span) {
    var path = fileById[span.file] || "?";
    return path.replace(/^.*\//, "") + ":" + span.line_start;
  }

  function viewFormats(root) {
    var formats = entitiesOf("Format");
    if (!formats.length) return;

    /* Two definitions of one format is the finding worth having here, and the
     * value counts are what make it concrete: `$AGEGRP` with six values in one
     * file and five in another is a real difference, visible without opening
     * either file. */
    var defined = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind !== "Defines") return;
      var target = byId[e.to];
      if (!target || target.kind !== "Format") return;
      (defined[target.id] = defined[target.id] || []).push(e);
    });

    var host = section(
      "Formats",
      "Defined by PROC FORMAT. A format applied but never defined here is a run that will stop, or a value that silently shows as a code."
    );

    var body = el("tbody");
    formats
      .slice()
      .sort(function (a, b) {
        return a.name.localeCompare(b.name);
      })
      .forEach(function (format) {
        var places = defined[format.id] || [];
        body.appendChild(
          el("tr", {}, [
            el("td", {}, [entityLink(format, format.name.toLowerCase())]),
            el("td", {
              class: "mono",
              text: places.length
                ? places
                    .map(function (e) {
                      return shortWhere(e.at);
                    })
                    .join("   ")
                : "used, not defined here",
            }),
            el("td", {
              class: "num",
              text: format.value_count === null || format.value_count === undefined
                ? "—"
                : String(format.value_count),
            }),
          ])
        );
        if (places.length > 1) {
          body.appendChild(
            el("tr", { class: "flag-note" }, [
              el("td", { colspan: "3" }, [
                el("span", {
                  class: "muted",
                  text:
                    "Defined in " +
                    places.length +
                    " places — whichever loads last is the one a table uses.",
                }),
              ]),
            ])
          );
        }
      });

    host.appendChild(
      el("table", { class: "grid" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { text: "Format" }),
            el("th", { text: "Defined at" }),
            el("th", { class: "num", text: "Values" }),
          ]),
        ]),
        body,
      ])
    );
    root.appendChild(host);
  }

  function viewMacroVariables(root) {
    var vars = entitiesOf("MacroVariable");
    if (!vars.length) return;

    var host = section(
      "Macro variables",
      "Set by %let or passed as a parameter. One assigned while the job runs cannot be read from the code at all."
    );
    host.appendChild(
      el(
        "div",
        { class: "linklist" },
        vars
          .slice()
          .sort(function (a, b) {
            return a.name.localeCompare(b.name);
          })
          .map(function (v) {
            return entityLink(v, "&" + v.name.toLowerCase());
          })
      )
    );
    root.appendChild(host);
  }

  function viewPrograms(root) {
    var programs = entitiesOf("Program");
    if (!programs.length) return;

    var logged = {};
    (DATA.artifacts || []).forEach(function (a) {
      if (a.kind === "log" && a.program) logged[a.program] = a.path;
    });

    var host = section(
      "Programs",
      plural(programs.length, "file") + ", with what each one is for and whether it left a log."
    );

    var body = el("tbody");
    programs
      .slice()
      .sort(function (a, b) {
        return String(a.raw_name).localeCompare(String(b.raw_name));
      })
      .forEach(function (p) {
        // Synthetic entities are identities Klew fabricated for a name it
        // could not resolve, like `&out@macros/m_core.sas:42`. They belong in
        // the graph and in no list a person reads.
        /* What survives the run.
         *
         * WORK held 188 of this study's 250 datasets and filled this column
         * with scratch nobody can act on. A WORK dataset is how a program gets
         * from one step to the next; what belongs here is what it leaves
         * behind — an SDTM or ADaM dataset, or a file in the output folder.
         *
         * An unqualified name counts as WORK, which is what SAS does: a bare
         * "data adsl;" writes WORK.ADSL. Filtering on "did the programmer
         * write a library prefix" instead would be wrong for exactly the
         * studies that use both spellings in one file. */
        var writes = (edgesFrom[p.id] || [])
          .filter(function (e) {
            return e.kind === "Writes";
          })
          .map(function (e) {
            return byId[e.to];
          })
          .filter(function (target) {
            if (!target || target.is_synthetic) return false;
            if (target.kind === "Output") return true;
            return String(target.name).split(".")[0].toUpperCase() !== "WORK";
          })
          .map(dsName);
        var unresolved = (edgesFrom[p.id] || []).filter(function (e) {
          return e.kind === "Writes" && byId[e.to] && byId[e.to].is_synthetic;
        }).length;

        body.appendChild(
          el("tr", {}, [
            el("td", {}, [entityLink(p, progName(p))]),
            el("td", { text: ROLE_WORDS[p.role] || "—" }),
            el("td", { class: "mono", text: writesText(writes, unresolved) }),
            el("td", {
              class: logged[p.raw_name] ? "" : "muted",
              text: logged[p.raw_name] ? "yes" : "no log",
            }),
          ])
        );
      });

    host.appendChild(
      el("table", { class: "grid" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { text: "Program" }),
            el("th", { text: "What it is" }),
            el("th", { text: "Writes" }),
            el("th", { text: "Log" }),
          ]),
        ]),
        body,
      ])
    );
    root.appendChild(host);
  }

  // ========================================================= CODEBASE HEALTH

  /* Duplicated blocks, as pairs with both line ranges.
   *
   * "6 blocks of duplicated code" is a category. Two file:line ranges and a
   * size is a decision somebody can make in a minute — and when one copy is
   * corrected and the other is not, the ranges say which two files start
   * disagreeing. */
  function viewDuplication(root) {
    var clones = DATA.clones || [];
    if (!clones.length) return;

    var host = section(
      "Duplicated code",
      plural(clones.length, "block") + " appearing in more than one place, largest first."
    );

    var body = el("tbody");
    clones
      .slice()
      .sort(function (a, b) {
        return b.lines - a.lines;
      })
      .forEach(function (group) {
        body.appendChild(
          el("tr", {}, [
            el("td", { class: "num", text: plural(group.lines, "line") }),
            el(
              "td",
              { class: "mono" },
              group.occurrences.map(function (span, index) {
                return el("span", { class: "dup-place" }, [
                  index ? el("span", { class: "dup-eq", text: "  =  " }) : null,
                  whereRange(span),
                ]);
              })
            ),
          ])
        );
      });

    host.appendChild(
      el("table", { class: "grid" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { class: "num", text: "Size" }),
            el("th", { text: "Where" }),
          ]),
        ]),
        body,
      ])
    );
    root.appendChild(host);
  }

  /* A duplicated block, as a range you can open.
   *
   * Its own builder rather than whereLink because the label is a range — the
   * size of the block is the point. That separateness is also how it was
   * missed: whereLink learned to open the source and this did not, so 114 rows
   * on xyz001 went on opening the program's summary page. Whoever adds a third
   * of these should make it open the code as well. */
  function whereRange(span) {
    var path = (fileById[span.file] || "?").replace(/^.*\//, "");
    var text = path + ":" + span.line_start + "-" + span.line_end;

    if (sourceById[span.file] !== undefined) {
      var open = el("button", {
        type: "button",
        class: "where elink",
        title: "Show these lines",
        text: text,
      });
      open.addEventListener("click", function () {
        openSource(span);
      });
      return open;
    }

    var program = (DATA.entities || []).find(function (e) {
      return e.kind === "Program" && e.raw_name === fileById[span.file];
    });
    if (!program) return el("span", { text: text });
    var node = el("button", { type: "button", class: "where elink", text: text });
    node.addEventListener("click", function () {
      openDetail(program.id);
    });
    return node;
  }

  // ================================================================ THE RUN

  /* ================================================= Independent checking
   *
   * Drawn rather than tabulated, in the same left-to-right language as the
   * pipeline diagram: what built the dataset on one side, what checked it on
   * the other, the dataset itself in the middle, and underneath it the two
   * questions a reader actually has — how strictly were they compared, and did
   * the check leave anything behind.
   *
   * A check *is* this shape. Two programs converging on one dataset is the
   * whole idea of independent QC, and a table of four columns spent its width
   * hiding it. Drawing it means the row with nothing on its right-hand side
   * reads as an unchecked dataset without a word being spent saying so.
   */
  function viewQcCoverage(root) {
    var qc = {};
    (DATA.qc_coverage || []).forEach(function (q) {
      qc[q.dataset] = q.qc_programs || [];
    });
    var keys = Object.keys(qc);
    if (!keys.length) return;

    var byProgram = {};
    (DATA.comparisons || []).forEach(function (c) {
      (byProgram[c.program] = byProgram[c.program] || []).push(c);
    });
    var listings = {};
    (DATA.artifacts || []).forEach(function (a) {
      if (a.kind === "listing" && a.program) listings[a.program] = a;
    });

    var rows = keys
      .map(function (key) {
        return qcRow(key, qc[key], byProgram, listings);
      })
      .sort(function (a, b) {
        return (
          (b.checkers.length ? 1 : 0) - (a.checkers.length ? 1 : 0) ||
          a.name.localeCompare(b.name)
        );
      });

    var checked = rows.filter(function (r) {
      return r.checkers.length;
    });

    var host = section(
      "Independent checking",
      "Two people program the same dataset from the specification and the results are compared. Whether a comparison passed is not something Klew can tell you — it reads the code and the folder, not the .lst."
    );

    host.appendChild(
      countStrip([
        { n: checked.length + " of " + rows.length, label: "programmed twice" },
        {
          // The same test the verdict uses, so the count and the lines under
          // it can never disagree.
          n: checked.filter(function (r) {
            return unfairness(r).length;
          }).length,
          label: "unfair comparison",
          tone: "badish",
        },
        {
          n: checked.filter(function (r) {
            return !r.listing || !r.listing.bytes;
          }).length,
          label: "left no usable .lst",
          tone: "badish",
        },
      ])
    );

    rows.forEach(function (row) {
      host.appendChild(checkFlow(row));
    });
    root.appendChild(host);
  }

  function checkFlow(row) {
    var unchecked = !row.checkers.length;
    var host = el("div", { class: "flow" + (unchecked ? " flow-open" : "") });

    host.appendChild(
      el("div", { class: "flow-from" }, [
        row.producer
          ? entityLink(byId[row.producer])
          : el("span", { class: "muted", text: "built outside this study" }),
      ])
    );
    /* The markers sit against the box rather than spanning the gap. A line
     * drawn between two left-aligned names of different lengths starts at a
     * different x on every row and connects nothing — it was a 14px stub
     * floating in a 60px space. Touching the hub, it reads as an arrival. */
    host.appendChild(
      el("div", { class: "flow-hub" }, [
        el("span", { class: "flow-in" }),
        entityLink(byId[row.key], row.name),
        unchecked ? null : el("span", { class: "flow-out" }),
      ])
    );
    host.appendChild(
      el(
        "div",
        { class: "flow-to" },
        unchecked
          ? [el("span", { class: "muted", text: "nobody checked it" })]
          : row.checkers.map(function (id) {
              return entityLink(byId[id]);
            })
      )
    );

    if (!unchecked) host.appendChild(el("div", { class: "flow-under" }, checkFacts(row)));
    return host;
  }

  /* Two facts and no more: was the comparison fair, and is there a listing.
   *
   * Fair means the compare could actually have failed. Five things stop it
   * being able to, and the reader does not need them spelled out in sentences
   * — they need the verdict, and the short name of what caused it:
   *
   *   criterion   a difference below it counts as equal
   *   method      changes how "equal" is measured at all
   *   id          pairs rows by key, so a different order — or a row missing
   *               from one side — can pass
   *   keep drop   variables removed from the comparison entirely
   *   no listall  the log names no values, so a failure leaves no record of
   *               what differed
   *
   * The last one is not like the others: it narrows nothing. It goes in the
   * same list because the question being answered is "could this check have
   * caught a difference, and could anybody tell afterwards" — and a compare
   * that fails silently fails that question as surely as one that was allowed
   * to pass.
   */
  function checkFacts(row) {
    var why = unfairness(row);

    return [
      el("span", { class: "verdict " + (why.length ? "badish" : "ok") }, [
        el("b", { text: why.length ? "unfair compare" : "fair compare" }),
        why.length
          ? el("span", { class: "verdict-why", text: why.join(" · ") })
          : null,
      ]),
      listingFact(row.listing),
    ];
  }

  /* Read, not recomputed.
   *
   * This function used to decide for itself what made a comparison unfair,
   * and QC020 decided separately in Rust. They disagreed about `id` and
   * `keep=`/`drop=`, so the same five comparisons were 5 unfair on this card
   * and 1 finding on the checklist — two true statements about one thing,
   * with nothing to tell a reader there were two definitions. The answer
   * arrives on the comparison now. */
  function unfairness(row) {
    return row.unfair;
  }

  function listingFact(listing) {
    if (!listing) return el("span", { class: "fact badish", text: "no listing" });
    if (!listing.bytes) {
      return el("span", { class: "fact badish" }, [
        el("span", { class: "mono", text: listing.path }),
        el("span", { text: " is empty" }),
      ]);
    }
    return el("span", { class: "fact mono muted", text: listing.path });
  }

  function qcRow(key, checkers, byProgram, listings) {
    var row = {
      key: key,
      name: dsName(byId[key]),
      checkers: checkers,
      producer: null,
      unfair: [],
      listing: null,
    };

    (edgesTo[key] || []).forEach(function (edge) {
      if (edge.kind === "Writes" && !row.producer) row.producer = edge.from;
    });

    checkers.forEach(function (id) {
      var entity = byId[id];
      if (entity && entity.raw_name && listings[entity.raw_name]) {
        row.listing = listings[entity.raw_name];
      }
      (byProgram[id] || []).forEach(function (c) {
        (c.unfair_because || []).forEach(function (reason) {
          if (row.unfair.indexOf(reason) === -1) row.unfair.push(reason);
        });
      });
    });
    return row;
  }

  /* A row of counts above the drawing. The drawing answers "which ones"; this
   * answers "how many, and is any of it bad" without reading one. */
  function countStrip(items) {
    return el(
      "div",
      { class: "strip" },
      items.map(function (item) {
        return el("div", { class: "strip-item" }, [
          el("div", {
            class: "strip-n " + (item.tone && item.n ? item.tone : ""),
            text: String(item.n),
          }),
          el("div", { class: "strip-label", text: item.label }),
        ]);
      })
    );
  }

  /* How much each QC program resembles the program it checks.
   *
   * **The pair matters.** This used to list every QC program against every
   * production program it shared any code with, so `30_qc_adsl.sas` appeared
   * beside `16_adam_adex.sas` — two programs that have nothing to do with each
   * other, whose 3% overlap is a `%include` and a footnote. Rows like that are
   * not wrong, they are irrelevant, and they buried the one comparison anybody
   * wants: the QC program against the program it is supposed to be checking.
   *
   * The real pair is found through the data rather than the filename: the QC
   * program checks a dataset, some program writes that dataset, and that is
   * the program to compare it with. A naming convention would have been easier
   * and would break on the first study that does not use ours.
   *
   * Every real pair is listed, not only the ones over a threshold. A table
   * showing 74% beside one program and nothing beside the others reads as
   * though the others were never measured. */
  function viewIndependence(root) {
    var pairs = realPairs();
    if (!pairs.length) return;

    var host = section(
      "Are the checks independent?",
      "A check only proves something if the second program was written from scratch. If it was copied from the first, the comparison always passes and proves nothing. Each QC program is measured against the program that builds what it checks."
    );

    var body = el("tbody");
    pairs
      .sort(function (a, b) {
        return b.similarity - a.similarity;
      })
      .forEach(function (p) {
        var pct = Math.round(p.similarity * 100);
        var band = shareBand(pct);
        body.appendChild(
          el("tr", { class: band.row }, [
            el("td", { class: "tight" }, [
              entityLink(byId[p.qc_program], progName(byId[p.qc_program])),
            ]),
            el("td", { class: "tight" }, [
              entityLink(byId[p.production_program], progName(byId[p.production_program])),
            ]),
            el("td", { class: "mono tight", text: dsName(byId[p.dataset]) }),
            el("td", { class: "num tight " + band.ink, text: pct + "%" }),
            // A word in its own colour rather than a pill. With every other
            // value in the table now set as text, an uppercase capsule was
            // the only box left and read as the loudest thing on the row.
            el("td", { class: "tight " + band.ink, text: band.word }),
            el("td", { class: "pad" }),
          ])
        );
      });

    host.appendChild(
      el("table", { class: "grid grid-hug" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { class: "tight", text: "QC program" }),
            el("th", { class: "tight", text: "Checks the work of" }),
            el("th", { class: "tight", text: "On" }),
            el("th", { class: "num tight", text: "Shared code" }),
            el("th", { class: "tight", text: "" }),
            el("th", { class: "pad" }),
          ]),
        ]),
        body,
      ])
    );
    host.appendChild(howMeasured());
    root.appendChild(host);
  }

  /* How the number was arrived at.
   *
   * A percentage with no method behind it is a number a reader can neither
   * trust nor argue with, and this one will be argued with — it is the figure
   * that says somebody's independent check was not independent. So the method
   * is stated: what is compared, what is ignored, and what the number cannot
   * see. */
  function howMeasured() {
    var host = el("details", { class: "tech" });
    host.appendChild(el("summary", { text: "How this is measured" }));
    var body = el("div", { class: "tech-body" });
    body.appendChild(
      el("p", {
        text:
          "Both programs are reduced to their tokens and cut into overlapping runs of eight. " +
          "The number is the share of runs the two have in common — Jaccard overlap, the same " +
          "measure used for copied code elsewhere in this report.",
      })
    );
    body.appendChild(
      el("p", {
        text:
          "Names are normalised first, so renaming a variable or changing a threshold does not " +
          "disguise a copy. Comments and whitespace are not tokens and do not count either way.",
      })
    );
    body.appendChild(
      el("p", {
        text:
          "What it cannot see: two programmers who worked from the same specification will write " +
          "similar code honestly, and one who reimplemented the logic from memory will score low " +
          "while having copied the reasoning. A high score is evidence worth acting on. A low one " +
          "is the absence of that evidence, not proof of independence.",
      })
    );
    host.appendChild(body);
    return host;
  }

  /* QC program → the program that builds what it checks.
   *
   * `qc_coverage` says which datasets a QC program checks; the graph says who
   * writes them. A pair survives only if the same two programs already appear
   * in the measured similarities — the measurement is the model's, this only
   * decides which of them is worth showing. */
  function realPairs() {
    var measured = {};
    (DATA.independence || []).forEach(function (p) {
      measured[p.qc_program + ">" + p.production_program] = p.similarity;
    });

    var out = [];
    var seen = {};
    (DATA.qc_coverage || []).forEach(function (q) {
      (q.qc_programs || []).forEach(function (checker) {
        (edgesTo[q.dataset] || []).forEach(function (edge) {
          if (edge.kind !== "Writes") return;
          var key = checker + ">" + edge.from;
          if (seen[key] || !(key in measured)) return;
          seen[key] = true;
          out.push({
            qc_program: checker,
            production_program: edge.from,
            dataset: q.dataset,
            similarity: measured[key],
          });
        });
      });
    });
    return out;
  }

  /* Four bands rather than a threshold.
   *
   * A single line at 40% makes 39% and 41% look like different kinds of thing,
   * which they are not, and says nothing about 90% — which is not "worth
   * reviewing", it is a check that cannot fail. The words carry the meaning
   * and the colour repeats it, so the table survives being printed. */
  function shareBand(pct) {
    if (pct >= 75) {
      return { row: "flagged", ink: "badish", word: "not an independent check" };
    }
    if (pct >= 50) {
      return { row: "flagged", ink: "warnish", word: "mostly the same code" };
    }
    if (pct >= 25) {
      return { row: "", ink: "warnish", word: "worth a look" };
    }
    return { row: "", ink: "muted", word: "written separately" };
  }

  /* What the run left behind, in three sections rather than one paragraph.
   *
   * "Files on disk" was a heading and a tally. The tally is the least useful
   * thing here: a reader arriving at this section wants the two answers that
   * need acting on — which files are empty, and which have no program behind
   * them — and both were a footnote under a count of everything. */
  function viewArtifacts(root) {
    var artifacts = DATA.artifacts || [];
    if (!artifacts.length) return;

    /* A count per kind, not a row per file.
     *
     * The full table was every artifact in the study — sixty here and several
     * thousand on a real Phase III, which is a month of scrolling past files
     * that are exactly as expected. Nobody reads a list to confirm that 340
     * logs exist; they read it to find the one that does not.
     *
     * So the summary is the section, the two things that need acting on get
     * their own sections below, and the full list is one click away for the
     * reader who genuinely wants to page through it. */
    var kinds = {};
    artifacts.forEach(function (a) {
      var kind = (kinds[a.kind] = kinds[a.kind] || { count: 0, bytes: 0, empty: 0 });
      kind.count += 1;
      kind.bytes += Number(a.bytes || 0);
      if (!a.bytes) kind.empty += 1;
    });

    var host = section(
      "What the run produced",
      plural(artifacts.length, "file") + " in the output and log folders.",
      artifacts.length
    );

    var body = el("tbody");
    Object.keys(kinds)
      .sort()
      .forEach(function (kind) {
        var it = kinds[kind];
        body.appendChild(
          el("tr", {}, [
            el("td", { text: KIND_WORDS[kind] || kind }),
            el("td", { class: "num tight", text: count(it.count) }),
            el("td", { class: "num tight", text: fileSize(it.bytes) }),
            el("td", { class: "tight" }, [
              it.empty
                ? el("span", { class: "tag tag-bad", text: plural(it.empty, "empty file") })
                : el("span", { class: "muted", text: "none empty" }),
            ]),
            el("td", { class: "pad" }),
          ])
        );
      });
    host.appendChild(
      el("table", { class: "grid grid-hug" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { class: "tight", text: "What it is" }),
            el("th", { class: "num tight", text: "Files" }),
            el("th", { class: "num tight", text: "Total size" }),
            el("th", { class: "tight", text: "" }),
            el("th", { class: "pad" }),
          ]),
        ]),
        body,
      ])
    );
    host.appendChild(everyFile(artifacts));

    /* Inside the section, not beside it. These are three headings in one card
     * and collapsing the card should take all three — a disclosure that folds
     * its own heading and leaves the two below it standing is the same bug
     * the run order had. */
    emptyFiles(host, artifacts);
    orphanFiles(host);

    root.appendChild(host);
  }

  function everyFile(artifacts) {
    var host = el("details", { class: "tech" });
    host.appendChild(
      el("summary", { text: "List all " + count(artifacts.length) + " of them" })
    );

    var body = el("tbody");
    artifacts
      .slice()
      .sort(function (a, b) {
        return String(a.path).localeCompare(String(b.path));
      })
      .forEach(function (a) {
        var program = programByPath(a.program);
        body.appendChild(
          el("tr", { class: a.bytes ? "" : "flagged" }, [
            el("td", { class: "mono", text: a.path }),
            el("td", { class: "num tight" + (a.bytes ? "" : " badish"), text: fileSize(a.bytes) }),
            el("td", {}, [
              program
                ? entityLink(program)
                : el("span", { class: "muted", text: "nothing here builds it" }),
            ]),
          ])
        );
      });

    host.appendChild(
      el("table", { class: "grid" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { text: "File" }),
            el("th", { class: "num", text: "Size" }),
            el("th", { text: "Written by" }),
          ]),
        ]),
        body,
      ])
    );
    return host;
  }

  /* Its own section because it is its own problem. A zero-byte file is worse
   * than a missing one: it is present in every folder listing and in every
   * transfer manifest, so it passes an eyeball check that a gap would fail. */
  function emptyFiles(root, artifacts) {
    var empty = artifacts.filter(function (a) {
      return !a.bytes;
    });
    if (empty.length) {
      var host2 = section(
        "Empty files",
        "Zero bytes. Worse than a file that is missing — this one is present in the folder listing, so nothing looking for gaps will find it."
      );
      host2.appendChild(
        el(
          "div",
          { class: "linklist" },
          empty
            .slice()
            .sort(function (a, b) {
              return String(a.path).localeCompare(String(b.path));
            })
            .map(function (a) {
              return el("span", { class: "chip bad", text: a.path });
            })
        )
      );
      root.appendChild(host2);
    }

  }

  /* A hand-drawn figure and a table whose program was deleted look identical
   * from here, so this asks rather than accuses. */
  function orphanFiles(root) {
    var orphans = [];
    ORPHAN_FILES.forEach(function (f) {
      (f.instances || []).forEach(function (i) {
        orphans.push(i.label);
      });
    });
    if (!orphans.length) return;

    var host3 = section(
      "Files with no program behind them",
      "Nothing in this study writes these. Either they came from outside it — a hand-drawn figure, a compiled CSR — or they are left over from a program that has since been renamed or deleted."
    );
    host3.appendChild(
      el(
        "div",
        { class: "linklist" },
        orphans.sort().map(function (path) {
          return el("span", { class: "chip", text: path });
        })
      )
    );
    root.appendChild(host3);
  }

  var KIND_WORDS = {
    log: "run log",
    listing: "listing (.lst)",
    output: "deliverable",
  };

  function fileSize(bytes) {
    var n = Number(bytes || 0);
    if (!n) return "empty";
    if (n < 1024) return n + " B";
    if (n < 1024 * 1024) return Math.round(n / 1024) + " KB";
    return (n / (1024 * 1024)).toFixed(1) + " MB";
  }

  // ============================================================ ABOUT THIS RUN

  /* A threshold table listing `DOC003.comment_ratio_threshold  0.05` tells a
   * reader what the setting is called, which is the one thing they could have
   * guessed. What it decides is the part worth printing. */
  var THRESHOLD_WORDS = {
    "DOC001.header_lines":
      "How far into a file to look for a header comment",
    "DOC003.comment_ratio_threshold":
      "Below this share of comment lines, a program counts as undocumented",
    "DOC003.min_loc":
      "Programs shorter than this are not asked for comments",
    "QC010.shingle_tokens":
      "How long a run of code has to match before it counts as shared between a QC program and the one it checks",
    "QC010.notable_ratio":
      "Share of matching code at which a QC program is worth a second look",
    "QC010.review_ratio":
      "Share at which a QC program is close enough to the original that the comparison proves little",
    "DUP001.min_tokens":
      "The shortest run of code that counts as a duplicate",
    "MAINT001.max_params":
      "Parameters a macro may take before it is called hard to use",
    "MAINT002.max_nesting_depth":
      "How deep do-blocks and conditions may nest",
    "RISK001.fan_in_threshold":
      "Programs depending on one macro before a change there is called risky",
    "RISK002.comment_ratio_threshold":
      "Comment share under which a complex program is also called under-documented",
    "RISK002.complexity_threshold":
      "The complexity score at which a program is called complex",
    "risk.staleness_days":
      "Days since a file changed at which staleness contributes its full weight",
    "risk.unresolvable_refs":
      "Unresolvable references in one program at which that part of the score maxes out",
  };

  /* How to change any of it. Written into the report rather than a manual,
   * because the reader who disagrees with a number is looking at the number,
   * not at the docs folder. */
  function configHelp() {
    var host = el("details", { class: "tech" });
    host.appendChild(
      el("summary", { text: "How to change these, and how to switch a check off" })
    );
    var body = el("div", { class: "tech-body" });
    body.appendChild(
      el("p", {
                text:
          "Klew reads klew.toml from the study folder. Anything not named there keeps the value above. " +
          "Every setting the run used is printed in this report, so a report always says which numbers produced it.",
      })
    );
    body.appendChild(
      el("pre", { class: "snippet" }, [
        el("code", {
          text:
            "# klew.toml, beside the study\n" +
            "\n" +
            "[rules.RISK002]\n" +
            "complexity_threshold = 30      # a number from the table above\n" +
            "severity_override    = \"low\"    # info, low, medium, high, critical\n" +
            "ignore_entities      = [\"%bign\"]  # this check, these names only\n" +
            "\n" +
            "[rules]\n" +
            "disabled = [\"DOC003\"]          # switched off entirely\n",
        }),
      ])
    );
    body.appendChild(
      el("p", {
                text:
          "A switched-off check is reported as switched off rather than as passing — a report that stayed silent about it would read as a study with nothing to fix.",
      })
    );
    host.appendChild(body);
    return host;
  }

  /* When the run happened, in the reader's own time.
   *
   * The report stores UTC seconds and nothing else. No timezone is recorded
   * and no date library is bundled: the zone that matters is the one the
   * report is being read in, the browser already knows it, and a report opened
   * in Basel should say Basel time whichever machine produced it. The zone is
   * named beside the time so nobody has to assume which one they are looking
   * at. */
  function producedAt() {
    var seconds = Number(DATA.generated_at || 0);
    if (!seconds) return "clock pinned for a reproducible run";

    var when = new Date(seconds * 1000);
    var zone = "";
    try {
      zone = Intl.DateTimeFormat().resolvedOptions().timeZone || "";
    } catch (error) {
      zone = "";
    }
    return (
      when.toLocaleString(undefined, {
        year: "numeric",
        month: "short",
        day: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      }) +
      (zone ? "  ·  " + zone : "") +
      "  ·  " +
      when.toISOString().replace("T", " ").slice(0, 16) +
      " UTC"
    );
  }

  /* How long it took, and how fast that is. The duration alone means nothing
   * without the size of the thing it chewed through — half a second is quick
   * for a thousand programs and slow for four. */
  function tookLong(files, lines) {
    var ms = Number(DATA.duration_ms || 0);
    if (!ms) return "not recorded";

    var spent = ms < 1000 ? ms + " ms" : (ms / 1000).toFixed(1) + " s";
    if (!lines) return spent;
    return spent + "  ·  " + count(Math.round((lines * 1000) / ms)) + " lines a second";
  }

/* The rule list, in Run details rather than on the checklist.
   *
   * The checklist answers "what did this study do". This answers "what does
   * Klew look at", which is a different question and one asked once — when
   * somebody is deciding whether to trust the tool, or writing the section of
   * a validation plan that names what was checked. It carries the rule's
   * identifier, which appears nowhere else in the report: a reader needs it to
   * switch a rule off or override its level in klew.toml, and nowhere else.
   */
  function viewRuleList(root) {
    var checks = (DATA.checks || []).slice();
    if (!checks.length) return;

    var order = { Critical: 0, High: 1, Medium: 2, Low: 3, Info: 4 };
    checks.sort(function (a, b) {
      return (
        order[a.severity] - order[b.severity] ||
        a.rule.localeCompare(b.rule)
      );
    });

    var host = section(
      "Every rule Klew has",
      plural(checks.length, "check") +
        ", with the identifier each is known by. Use it to change a level or switch one off in klew.toml — the identifiers appear nowhere else in this report, because a rule number is not something a reader should have to learn to read a finding."
    );

    var body = el("tbody");
    checks.forEach(function (check) {
      body.appendChild(
        el("tr", {}, [
          el("td", { class: "mono tight", text: check.rule }),
          el("td", { class: "tight", text: check.name || "" }),
          el("td", { class: "tight", text: check.looks_for || "" }),
          el("td", { class: "tight " + levelTone(check.severity), text: check.severity }),
          el("td", { class: "num tight " + statusTone(check), text: statusWord(check) }),
          el("td", { class: "pad" }),
        ])
      );
    });

    host.appendChild(
      el("table", { class: "grid grid-hug" }, [
        el("thead", {}, [
          el("tr", {}, [
            el("th", { class: "tight", text: "Rule" }),
            el("th", { class: "tight", text: "Check" }),
            el("th", { class: "tight", text: "What it looks for" }),
            el("th", { class: "tight", text: "Importance" }),
            el("th", { class: "num tight", text: "Here" }),
            el("th", { class: "pad" }),
          ]),
        ]),
        body,
      ])
    );
    root.appendChild(host);
  }

  function levelTone(severity) {
    if (severity === "Critical") return "badish";
    if (severity === "High") return "warnish";
    return "muted";
  }

  function viewAbout(root) {
    var config = DATA.config || {};
    var project = DATA.project || {};

    var host = section(
      "This run",
      "What Klew read, when, and how long it took. A report has to explain its own numbers six months later."
    );

    var files = project.file_count || (DATA.files || []).length;
    var lines = (DATA.metrics || {}).total_loc || 0;

    host.appendChild(
      plainRows([
        ["Project", project.root || "—"],
        ["Produced", producedAt()],
        ["Took", tookLong(files, lines)],
        ["Read", plural(files, "file") + (lines ? ", " + count(lines) + " lines" : "")],
        ["Ran on", DATA.platform || "not recorded"],
        ["Klew version", DATA.klew_version || "—"],
        ["Report format", DATA.schema_version || "—"],
      ])
    );
    root.appendChild(host);

    /* A number nobody could act on until it said what it was for. It is one
     * hash over the text of every file Klew read, so it answers one question
     * and answers it exactly: is this report describing the code I am holding? */
    var id = section("Code identity");
    id.appendChild(
      el("p", { class: "big-id mono", text: project.code_identity || "not recorded" })
    );
    id.appendChild(
      el("p", {}, [
        el("span", {
          text:
            "A single fingerprint of the text of all " +
            (project.file_count || (DATA.files || []).length) +
            " files, by " +
            (project.hash_algorithm || "hash") +
            ". Two runs showing the same value read exactly the same code, byte for byte; " +
            "one changed character anywhere gives a different value. ",
        }),
        el("b", {
          text:
            "Use it to prove a report belongs to a snapshot of the code — " +
            "in a validation file, or when someone asks whether a finding was fixed before or after a report was produced.",
        }),
      ])
    );
    root.appendChild(id);

    var thresholds = config.thresholds || {};
    var keys = Object.keys(thresholds);
    if (keys.length) {
      var t = section(
        "Numbers the checks compare against",
        "None of these is a validated standard. They are where Klew draws the line by default, and a study is entitled to draw it somewhere else."
      );
      var body = el("tbody");
      keys.sort().forEach(function (k) {
        var rule = k.split(".")[0];
        body.appendChild(
          el("tr", {}, [
            el("td", { text: THRESHOLD_WORDS[k] || k }),
            el("td", { class: "num", text: String(thresholds[k]) }),
            el("td", { text: rule === "risk" ? "the risk score" : checkName(rule) }),
            el("td", { class: "mono", text: k }),
          ])
        );
      });
      t.appendChild(
        el("table", { class: "grid" }, [
          el("thead", {}, [
            el("tr", {}, [
              el("th", { text: "What it sets" }),
              el("th", { class: "num", text: "Value" }),
              el("th", { text: "Used by" }),
              el("th", { text: "Name in klew.toml" }),
            ]),
          ]),
          body,
        ])
      );
      t.appendChild(configHelp());
      root.appendChild(t);
    }

    var disabled = config.disabled_rules || [];
    if (disabled.length) {
      root.appendChild(
        section(
          "Checks switched off",
          disabled.join(", ") + " did not run for this study, so nothing is known about them."
        )
      );
    }

    /* Suppressions that bit nothing.
     *
     * A study's ignore list is echoed back in this report, which makes it
     * look confirmed. An entry with a typo in it leaves somebody believing a
     * rule is switched off for one file while it keeps firing, and until now
     * nothing on the page said otherwise. */
    var stale = [];
    (DATA.checks || []).forEach(function (check) {
      (check.unmatched_ignores || []).forEach(function (name) {
        stale.push({ rule: check.rule, name: name });
      });
    });

    if (stale.length) {
      var host = section(
        "Suppressions that matched nothing",
        "Named in klew.toml under ignore_entities, and nothing in this study answers to them. Either the name is wrong, or what it referred to has gone — and either way the rule is still reporting everything else."
      );
      var body = el("tbody");
      stale.forEach(function (row) {
        body.appendChild(
          el("tr", {}, [
            el("td", { class: "mono tight", text: row.rule }),
            el("td", { class: "mono tight warnish", text: row.name }),
            el("td", { class: "pad" }),
          ])
        );
      });
      host.appendChild(
        el("table", { class: "grid grid-hug" }, [
          el("thead", {}, [
            el("tr", {}, [
              el("th", { class: "tight", text: "Rule" }),
              el("th", { class: "tight", text: "Name in klew.toml" }),
              el("th", { class: "pad" }),
            ]),
          ]),
          body,
        ])
      );
      root.appendChild(host);
    }
  }

  // ================================================== THE PIPELINE DIAGRAM

  /* Collected → SDTM → ADaM → results, drawn.
   *
   * Four columns, because that is how a study is built and how everybody in it
   * already talks. Left to right is the direction data moves, so no legend is
   * needed to say which way to read it, and the column *is* the stage — no
   * colour is spent saying what position already says.
   *
   * Drawn as inline SVG rather than through a diagram library: the report has
   * to open from a file:// path with the network off (CONSTRAINTS.md C7), and
   * every mermaid-style renderer wants a CDN.
   *
   * The one thing colour is spent on: a link Klew could not verify is dashed
   * and in the warn ink. That is the single distinction a reader has to act
   * on, and it survives being printed in black and white as a dash.
   */
  var SVG_NS = "http://www.w3.org/2000/svg";

  function svg(tag, attrs) {
    var node = document.createElementNS(SVG_NS, tag);
    Object.keys(attrs || {}).forEach(function (key) {
      node.setAttribute(key, attrs[key]);
    });
    return node;
  }

  var STAGE_COLUMNS = [
    { stage: "collected", title: "Collected" },
    { stage: "standardised", title: "SDTM" },
    { stage: "analysis", title: "ADaM" },
    { stage: "result", title: "Results" },
  ];

  function viewDiagram(root) {
    var nodes = diagramNodes();
    if (nodes.total < 2) return;

    var host = section(
      "The pipeline",
      "Every dataset that is kept, and every output, in the four stages a study is built in. A dashed line is a link Klew could not verify."
    );
    host.appendChild(drawPipeline(nodes));
    root.appendChild(host);
  }

  /* Which datasets and outputs belong in which column.
   *
   * Permanent datasets only, plus the outputs. WORK is scratch space: putting
   * it in makes the picture a hairball and says nothing about the study's
   * design. */
  function diagramNodes() {
    var columns = [[], [], [], []];
    var index = {};

    (DATA.entities || []).forEach(function (e) {
      if (e.is_synthetic) return;
      var column = -1;
      if (e.kind === "Output") column = 3;
      else if (e.kind === "Dataset") {
        column = STAGE_COLUMNS.findIndex(function (c) {
          return c.stage === e.stage;
        });
      }
      if (column < 0 || column > 3) return;
      index[e.id] = { entity: e, column: column, row: 0 };
      columns[column].push(index[e.id]);
    });

    var total = columns.reduce(function (n, c) {
      return n + c.length;
    }, 0);
    return { columns: columns, index: index, total: total, links: diagramLinks(index) };
  }

  /* Dataset-to-dataset links, through the programs that make them.
   *
   * A program is not drawn: it is how the study gets from one dataset to the
   * next, and drawing fifty of them turns four readable columns into a mesh.
   * The program is on the link instead, so hovering says which one. */
  function diagramLinks(index) {
    var reads = {};
    var writes = {};
    (DATA.edges || []).forEach(function (e) {
      if (e.kind === "Reads") (reads[e.from] = reads[e.from] || []).push(e);
      else if (e.kind === "Writes") (writes[e.from] = writes[e.from] || []).push(e);
    });

    var seen = {};
    var links = [];
    Object.keys(writes).forEach(function (program) {
      writes[program].forEach(function (out) {
        if (!index[out.to]) return;
        (reads[program] || []).forEach(function (input) {
          if (!index[input.to] || input.to === out.to) return;
          if (index[input.to].column >= index[out.to].column) return;

          var key = input.to + ">" + out.to;
          if (seen[key]) return;
          seen[key] = true;

          links.push({
            from: input.to,
            to: out.to,
            program: Number(program),
            // Either end being a name Klew could not work out makes the link
            // unverified, and that is what the dash says.
            verified:
              isVerified(input.resolution) && isVerified(out.resolution),
          });
        });
      });
    });
    return links;
  }

  function isVerified(resolution) {
    var kind = resolution && resolution.kind;
    return kind === "Literal" || kind === "ResolvedMacroVar";
  }

  /* Orders each column so lines cross as little as possible.
   *
   * One barycentre sweep per pass: a node moves to the average height of what
   * it connects to. Four passes settles it — this is the cheap half of
   * Sugiyama and it is enough for a picture of this size. Without it the
   * columns come out in whatever order the graph was built in, and the result
   * is unreadable however carefully it is drawn.
   */
  function order(columns, links) {
    columns.forEach(function (column) {
      column.forEach(function (node, i) {
        node.row = i;
      });
    });

    for (var pass = 0; pass < 4; pass += 1) {
      var forward = pass % 2 === 0;
      for (var c = 1; c < columns.length; c += 1) {
        var index = forward ? c : columns.length - 1 - c;
        var column = columns[index];
        if (!column.length) continue;

        column.forEach(function (node) {
          var neighbours = links
            .filter(function (l) {
              return forward ? l.to === node.entity.id : l.from === node.entity.id;
            })
            .map(function (l) {
              return forward ? l.from : l.to;
            });
          if (!neighbours.length) return;

          var sum = 0;
          var count = 0;
          neighbours.forEach(function (id) {
            var other = nodeById(columns, id);
            if (other) {
              sum += other.row;
              count += 1;
            }
          });
          if (count) node.row = sum / count;
        });

        column.sort(function (a, b) {
          return a.row - b.row;
        });
        column.forEach(function (node, i) {
          node.row = i;
        });
      }
    }
  }

  function nodeById(columns, id) {
    for (var c = 0; c < columns.length; c += 1) {
      for (var i = 0; i < columns[c].length; i += 1) {
        if (columns[c][i].entity.id === id) return columns[c][i];
      }
    }
    return null;
  }

  function drawPipeline(model) {
    order(model.columns, model.links);

    var COL_W = 250;
    var ROW_H = 30;
    var BOX_W = 178;
    var BOX_H = 21;
    var TOP = 44;

    var rows = Math.max.apply(
      null,
      model.columns.map(function (c) {
        return c.length;
      })
    );
    var width = COL_W * 4;
    var height = TOP + rows * ROW_H + 20;

    var root = svg("svg", {
      viewBox: "0 0 " + width + " " + height,
      class: "pipeline",
      role: "img",
      "aria-label": "Data flowing from collected data through SDTM and ADaM to results",
    });

    var x = function (column) {
      return column * COL_W + 20;
    };
    var y = function (node) {
      return TOP + node.row * ROW_H;
    };

    STAGE_COLUMNS.forEach(function (col, i) {
      var label = svg("text", { x: x(i), y: 22, class: "pipe-head" });
      label.textContent = col.title + "  (" + model.columns[i].length + ")";
      root.appendChild(label);
    });

    // Links first, so a box always sits on top of the lines that reach it.
    model.links.forEach(function (link) {
      var from = model.index[link.from];
      var to = model.index[link.to];
      if (!from || !to) return;

      var x1 = x(from.column) + BOX_W;
      var y1 = y(from) + BOX_H / 2;
      var x2 = x(to.column);
      var y2 = y(to) + BOX_H / 2;
      var mid = (x1 + x2) / 2;

      var path = svg("path", {
        d: "M" + x1 + "," + y1 + " C" + mid + "," + y1 + " " + mid + "," + y2 + " " + x2 + "," + y2,
        class: "pipe-link" + (link.verified ? "" : " unverified"),
        "data-from": String(link.from),
        "data-to": String(link.to),
      });
      var title = svg("title", {});
      title.textContent =
        (byId[link.program] ? progName(byId[link.program]) : "?") +
        (link.verified ? "" : "  —  Klew could not verify this link");
      path.appendChild(title);
      root.appendChild(path);
    });

    model.columns.forEach(function (column) {
      column.forEach(function (node) {
        var group = svg("g", {
          class: "pipe-node",
          tabindex: "0",
          "data-id": String(node.entity.id),
        });

        group.appendChild(
          svg("rect", {
            x: x(node.column),
            y: y(node),
            width: BOX_W,
            height: BOX_H,
            rx: 5,
            class: "pipe-box",
          })
        );

        var text = svg("text", {
          x: x(node.column) + 9,
          y: y(node) + 15,
          class: "pipe-label",
        });
        text.textContent = clip(dsName(node.entity), 26);
        group.appendChild(text);

        var title = svg("title", {});
        title.textContent = dsName(node.entity);
        group.appendChild(title);

        /* Hovering a name lights its own lines and dims the rest. Without it
         * the picture answers "how tangled is this study" rather than "where
         * does this one thing go", which is the question people arrive with. */
        var light = function () {
          highlight(root, node.entity.id);
        };
        var clear = function () {
          highlight(root, null);
        };
        group.addEventListener("mouseenter", light);
        group.addEventListener("focus", light);
        group.addEventListener("mouseleave", clear);
        group.addEventListener("blur", clear);
        group.addEventListener("click", function () {
          openDetail(node.entity.id);
        });

        root.appendChild(group);
      });
    });

    var frame = el("div", { class: "pipe-frame" });
    frame.appendChild(root);
    return frame;
  }

  function clip(text, max) {
    return text.length > max ? text.slice(0, max - 1) + "…" : text;
  }

  /* Dims everything not touching `id`. Passing null clears it. */
  function highlight(root, id) {
    var links = root.querySelectorAll(".pipe-link");
    var nodes = root.querySelectorAll(".pipe-node");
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

    for (var j = 0; j < nodes.length; j += 1) {
      var node = nodes[j];
      var own = node.getAttribute("data-id");
      node.setAttribute(
        "class",
        "pipe-node" + (id === null ? "" : lit[own] || own === String(id) ? " lit" : " dim")
      );
    }
  }

  // ------------------------------------------------------------------ mount

  /* Six menus, from docs/REPORT-PLAN.md.
   *
   * Everything Klew computes appears exactly once. The menus link into each
   * other rather than repeating: the inventory flags a format defined twice
   * and the worklist says what to do about it, and neither restates the
   * other.
   *
   * Each menu is one scroll — its sections are all built when it opens, so
   * inside a menu there is nothing further to choose. Five sections or fewer
   * in each, which is the rule that keeps a menu readable rather than
   * scanned.
   */
  var MENUS = [
    {
      id: "issues",
      title: "Issues & fixes",
      lede: "Every check that ran, worst first — what it looks for, and what it found here.",
      sections: [viewFix],
    },
    {
      id: "trace",
      title: "Traceability",
      lede: "Where every result came from, and what moves if something changes.",
      sections: [viewDiagram, viewTrace, viewSources, viewImpact, viewReach],
    },
    {
      id: "health",
      title: "Codebase health",
      lede: "Whether this code is in a state somebody can keep working on.",
      sections: [viewMetrics, viewDuplication, viewCensus],
    },
    {
      id: "inventory",
      title: "Inventory",
      lede: "What is actually here.",
      sections: [viewPrograms, viewMacros, viewFormats, viewMacroVariables, viewLibraries],
    },
    {
      id: "run",
      title: "Execution & evidence",
      lede: "The order things run in, and the proof that they did.",
      sections: [viewRunOrder, viewQcCoverage, viewIndependence, viewLogs, viewArtifacts],
    },
    {
      id: "about",
      title: "Run details",
      lede: "When this ran, over what, and the numbers the checks were measured against.",
      /* Off the menu bar and linked from the footer. Five menus are the study;
       * this one is the tool describing its own run, and a tab of equal weight
       * beside "Issues & fixes" claimed it was equally worth opening. Still
       * one click away, still reachable by search. */
      footerOnly: true,
      footerLabel: "Run details",
      sections: [viewAbout, viewRuleList],
    },
  ];

  /* Split out of the old "what's in this study" screen so each menu gets the
   * part that belongs to it: the library table is inventory, the step census
   * is a health measure. */
  /* Libraries only.
   *
   * "What this study produces" used to be appended here — a second section
   * inside the libraries card, which is why collapsing the card left it
   * standing. It has gone rather than moved: every deliverable it listed is
   * named in the Writes column of the programs table above, and whether the
   * file reached the folder is answered in Execution & evidence, where the
   * rest of the run's files are. Two lists of the same sixteen outputs, in
   * one report, is one list too many. */
  function viewLibraries(root) {
    var host = section(
      "Libraries",
      "Every libname this study assigns, where it is assigned, and how many datasets Klew found in it."
    );
    host.appendChild(libraryTable());
    root.appendChild(host);
  }

/* What kind of work this study does.
   *
   * The three tiles that used to lead this card — programs, macros, datasets
   * kept — are the header line at the top of every page, and repeating them
   * here said nothing new. What is left is the part the header cannot carry:
   * the mix of steps, which is the one place a reader can see at a glance that
   * this study is 121 DATA steps and 51 PROC SQLs rather than the other way
   * round. That is a fact about how it was written, and it is what belongs in
   * a card about the health of the code.
   *
   * Shown as a proportion, not a count. "PROC SORT 60" is a number nobody has
   * a reference for; sixty sorts against a hundred and twenty-one data steps
   * is a shape somebody recognises.
   */
  function viewCensus(root) {
    var census = (DATA.metrics || {}).step_census || {};
    var steps = Object.keys(census).map(function (name) {
      return { name: name, n: census[name] };
    });
    if (!steps.length) return;

    var total = steps.reduce(function (sum, step) {
      return sum + step.n;
    }, 0);

    var host = section(
      "What kind of work this study does",
      count(total) + " steps in all. The mix is what tells you how it was written."
    );

    var widest = Math.max.apply(
      null,
      steps.map(function (step) {
        return step.n;
      })
    );

    var list = el("div", { class: "mix" });
    steps
      .sort(function (a, b) {
        return b.n - a.n;
      })
      .forEach(function (step) {
        list.appendChild(
          el("div", { class: "mix-row" }, [
            el("span", { class: "mix-name mono", text: step.name.toLowerCase() }),
            el("span", { class: "mix-track" }, [
              el("span", {
                class: "mix-fill",
                style: "width:" + Math.round((step.n / widest) * 100) + "%",
              }),
            ]),
            el("span", { class: "mix-n", text: String(step.n) }),
            el("span", {
              class: "mix-pct muted",
              text: Math.round((step.n / total) * 100) + "%",
            }),
          ])
        );
      });
    host.appendChild(list);
    root.appendChild(host);
  }


  // ================================================================ SEARCH

  /* One box, filtering everything.
   *
   * A report about fifty programs is a reference document, and the question a
   * reader arrives with is almost always about one thing: `adlb`, `%bign`,
   * `t_14_3_1`. Making them find it by reading is the difference between a
   * document and a document somebody uses.
   *
   * Two decisions that make it worth having:
   *
   * Every menu is built at mount rather than on click. It costs a few hundred
   * milliseconds once and buys instant menu switching — and, more to the
   * point, it lets a search count matches in menus the reader is not looking
   * at. Typing `adlb` and seeing `Inventory 4` tells them where else to go,
   * which a filter over one page cannot.
   *
   * Filtering is by row, not by section. Hiding a whole table because one row
   * matched would be a search that answers "is it here" when the question is
   * "where is it".
   */
  var FILTER_UNITS = [
    "tbody tr",
    ".work-row",
    ".chain",
    ".band",
    ".check-row",
    ".clear-row",
    ".tile",
    ".broken",
    ".linklist > *",
  ].join(", ");

  function matches(node, query) {
    return String(node.textContent || "").toLowerCase().indexOf(query) !== -1;
  }

  /* Filters one menu and returns how many units survived.
   *
   * A `.flag-note` row is the explanation printed under the row above it, so
   * it follows that row's fate rather than being matched on its own — shown
   * alone it is a sentence about nothing. */
  function filterMenu(root, query) {
    var units = root.querySelectorAll(FILTER_UNITS);
    var hits = 0;

    for (var i = 0; i < units.length; i += 1) {
      var unit = units[i];
      var cls = String(unit.getAttribute("class") || "");

      if (cls.indexOf("flag-note") !== -1) continue;

      var show = !query || matches(unit, query);
      unit.classList.toggle("filtered-out", !show);
      if (show && query) hits += 1;
    }

    // Explanation rows follow the row they explain.
    var notes = root.querySelectorAll("tr.flag-note");
    for (var n = 0; n < notes.length; n += 1) {
      var previous = notes[n].previousElementSibling;
      var hidden = previous && previous.classList.contains("filtered-out");
      notes[n].classList.toggle("filtered-out", !!hidden);
    }

    /* Empty containers go too, innermost first.
     *
     * Blocks before sheets, because one sheet can hold several blocks — the
     * inventory's libraries and outputs share one — and hiding only at sheet
     * level left a table header with no rows under it, which reads as a
     * rendering fault rather than as a filter.
     *
     * A container with no filterable units at all is left alone: a lone
     * paragraph or the pipeline was never something the filter looked at, and
     * hiding it would be hiding an answer nobody asked about. */
    hideEmpty(root, ".block", query);
    hideEmpty(root, ".sheet", query);

    /* A folded section holding matches is a search that found nothing as far
     * as the reader can tell, so a query opens what it filtered into and
     * closing up again is left to them — reverting the fold on clear would
     * shut a section somebody had just opened by hand. */
    if (query) {
      var blocks = root.querySelectorAll(".block");
      for (var b = 0; b < blocks.length; b += 1) {
        if (!blocks[b].classList.contains("filtered-out")) {
          blocks[b].setAttribute("open", "");
        }
      }
    }

    dimDiagram(root, query);
    return hits;
  }

  function hideEmpty(root, selector, query) {
    var boxes = root.querySelectorAll(selector);
    for (var i = 0; i < boxes.length; i += 1) {
      var box = boxes[i];
      var inside = box.querySelectorAll(FILTER_UNITS);
      if (!inside.length) continue;

      var anyVisible = false;
      for (var u = 0; u < inside.length; u += 1) {
        if (!inside[u].classList.contains("filtered-out")) {
          anyVisible = true;
          break;
        }
      }
      box.classList.toggle("filtered-out", !!query && !anyVisible);
    }
  }

  /* The pipeline cannot be filtered by hiding boxes — a column with holes in
   * it stops being a picture of the study. Matching nodes are lit and the
   * rest dimmed, which is what the hover already does and reads the same way. */
  function dimDiagram(root, query) {
    var nodes = root.querySelectorAll(".pipe-node");
    var links = root.querySelectorAll(".pipe-link");
    var lit = {};

    for (var i = 0; i < nodes.length; i += 1) {
      var node = nodes[i];
      var hit = !query || matches(node, query);
      node.setAttribute("class", "pipe-node" + (query ? (hit ? " lit" : " dim") : ""));
      if (hit) lit[node.getAttribute("data-id")] = true;
    }

    for (var j = 0; j < links.length; j += 1) {
      var link = links[j];
      var base = (link.getAttribute("class") || "").replace(/ (lit|dim)/g, "");
      if (!query) {
        link.setAttribute("class", base);
        continue;
      }
      var touches =
        lit[link.getAttribute("data-from")] && lit[link.getAttribute("data-to")];
      link.setAttribute("class", base + (touches ? " lit" : " dim"));
    }
  }

  function mount() {
    var app = document.getElementById("app") || document.body;
    app.textContent = "";

    /* Before anything is drawn, so the first paint already shows dispositions
     * this browser is holding and has not yet written to the file. */
    loadUnsaved();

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

    var m = DATA.metrics || {};
    var top = el("header", { class: "top" });

    var search = el("input", {
      type: "search",
      class: "search",
      placeholder: "Search",
      "aria-label": "Filter everything in this report",
      autocomplete: "off",
      spellcheck: "false",
    });

    top.appendChild(
      el("div", { class: "top-line" }, [
        el("div", { class: "top-id" }, [
          el("div", { class: "study", text: (DATA.project || {}).name || "study" }),
          el("div", {
            class: "study-facts",
            text:
              plural(m.program_count || 0, "program") +
              "  ·  " +
              count(m.total_loc || 0) +
              " lines  ·  " +
              plural(m.macro_count || 0, "macro") +
              "  ·  " +
              plural(m.permanent_dataset_count || 0, "dataset") +
              "  ·  " +
              plural((DATA.deliverables || []).length, "output"),
          }),
        ]),
        el("div", { class: "top-tools" }, [search]),
      ])
    );

    var tabs = el("nav", { class: "tabs" });
    var buttons = {};
    var panels = {};
    var counters = {};

    var main = el("main", { class: "main" });

    MENUS.forEach(function (menu) {
      /* Empty at rest. The resting numbers were 51 programs on "Codebase
       * health" and 98 on "Inventory" -- a count of whatever that menu happened
       * to list, which is not a fact about the study and not something anybody
       * would quote. What a count is genuinely for here is a search: typing
       * "adlb" and seeing "Inventory 4" is the whole reason to filter every
       * menu rather than only the visible one. So it appears then, and only
       * then. */
      var counter = el("span", { class: "tab-count" });
      var button = el("button", { type: "button", class: "tab" }, [
        el("span", { class: "tab-name", text: menu.title }),
        counter,
      ]);
      button.addEventListener("click", function () {
        select(menu.id);
      });
      buttons[menu.id] = button;
      counters[menu.id] = counter;
      if (!menu.footerOnly) tabs.appendChild(button);

      /* Built now, not on click. It costs a few hundred milliseconds once and
       * buys instant switching — and it is what lets a search say how many
       * matches are waiting in the menus the reader is not looking at. */
      var panel = el("div", { class: "menu" });
      panel.appendChild(el("p", { class: "menu-lede", text: menu.lede }));
      menu.sections.forEach(function (build) {
        var host = el("section", { class: "sheet" });
        safely(build, host);
        panel.appendChild(host);
      });
      // Issues stays open whatever its length: it is the one menu somebody
      // came to read, and folding it would hide the answer behind a click.
      fold(panel, menu.id === "issues");

      panel.appendChild(
        el("p", { class: "no-hits", text: "Nothing in this menu matches." })
      );
      panels[menu.id] = panel;
      main.appendChild(panel);
    });

    top.appendChild(tabs);

    var current = "issues";

    function select(id) {
      if (!panels[id]) return;
      current = id;
      Object.keys(buttons).forEach(function (key) {
        buttons[key].setAttribute("class", "tab" + (key === id ? " on" : ""));
        panels[key].setAttribute("class", "menu" + (key === id ? " on" : ""));
      });
      closeDetail();
      window.scrollTo(0, 0);
    }

    /* Filtering every menu on every keystroke, not only the visible one. The
     * counts on the tabs are the point: they turn "not on this page" into
     * "four of them are in Inventory". */
    function runSearch() {
      var query = String(search.value || "").trim().toLowerCase();
      document.body.classList.toggle("searching", !!query);

      MENUS.forEach(function (menu) {
        var hits = filterMenu(panels[menu.id], query);
        panels[menu.id].classList.toggle("empty", !!query && hits === 0);
        if (!counters[menu.id]) return;
        counters[menu.id].textContent = query ? String(hits) : "";
        counters[menu.id].classList.toggle("zero", !!query && hits === 0);
      });
    }

    search.addEventListener("input", runSearch);
    search.addEventListener("keydown", function (event) {
      if (event.key === "Escape") {
        search.value = "";
        runSearch();
        search.blur();
      }
    });

    // `/` and ⌘K, the two shortcuts everybody already tries.
    document.addEventListener("keydown", function (event) {
      var typing = document.activeElement === search;
      if ((event.key === "k" && (event.metaKey || event.ctrlKey)) || (event.key === "/" && !typing)) {
        event.preventDefault();
        search.focus();
        search.select();
      }
    });

    app.appendChild(top);
    app.appendChild(main);

    /* The footer-only menus, as quiet links. The code identity is printed
     * here too, and it is now a link to the place that explains it — a
     * sixteen-character hash in a footer is furniture until a reader can find
     * out in one click what it is for. */
    var footLinks = el("span", { class: "foot-links" });
    MENUS.filter(function (menu) {
      return menu.footerOnly;
    }).forEach(function (menu) {
      var link = el("button", { type: "button", class: "foot-link" }, [
        el("span", { text: menu.footerLabel || menu.title }),
        counters[menu.id],
      ]);
      link.addEventListener("click", function () {
        select(menu.id);
      });
      footLinks.appendChild(link);
    });

    app.appendChild(
      el("footer", { class: "foot" }, [
        el("span", {
          text:
            "Klew " +
            (DATA.klew_version || "") +
            "  ·  code identity " +
            ((DATA.project || {}).code_identity || "not recorded") +
            "  ·  " +
            plural(
              (DATA.checks || []).filter(function (c) {
                return c.ran;
              }).length,
              "check"
            ) +
            " ran" +
            // Down here rather than beside the study name. When a report was
            // read is a fact about the report, not about the study, and it was
            // sitting in the one line a reader looks at to learn what they are
            // holding.
            readOn(),
        }),
        footLinks,
      ])
    );

    select(current);
    refreshReviewBar();
  }

  /* The date the report was read, where there is one. `--now 0` pins the clock
   * for a reproducible run and gives 1970, and a report headed with a date
   * from 1970 reads as broken. */
  function readOn() {
    var seconds = Number(DATA.generated_at || 0);
    if (!seconds) return "";
    return "  ·  read " + new Date(seconds * 1000).toISOString().slice(0, 10);
  }

  /* Everything opens for print. A folded section is a reading convenience,
   * and a printed report that omits half its content is a different document
   * — which, for something that goes in a validation file, matters. CSS
   * cannot do this: a closed <details> hides its children whatever it is told
   * to display. */
  if (window.matchMedia) {
    var printing = window.matchMedia("print");
    var openAll = function () {
      var blocks = document.querySelectorAll(".block");
      for (var i = 0; i < blocks.length; i += 1) blocks[i].setAttribute("open", "");
    };
    if (printing.addEventListener) {
      printing.addEventListener("change", function (event) {
        if (event.matches) openAll();
      });
    }
    window.addEventListener("beforeprint", openAll);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", mount);
  } else {
    mount();
  }
})();
