// Executes viewer/app.js against a real audit.json under a stub DOM.
//
// Why this exists: a ReferenceError in one renderer shipped a report with a
// single tab, and the whole Rust suite passed — nothing in it runs JavaScript.
// The viewer is half the product and had no execution coverage at all.
//
// Deliberately not a browser and not a framework. It needs enough DOM to let
// every render function run to completion, which is exactly the class of bug
// that was getting through: undefined identifiers, wrong property names, a
// helper renamed in one place.
//
//     node viewer/smoke.mjs <audit.json> [more.json ...]
//
// Exits non-zero on the first failure, listing every tab that threw.

import { readFileSync } from "node:fs";
import { queryAll } from "./smoke-select.mjs";

function element(tag) {
  const node = {
    tagName: tag,
    children: [],
    attributes: {},
    style: {},
    dataset: {},
    // A real `<input>` and `<select>` have these. Without them the filter
    // renderers throw on `.value.trim()` and the test reports a failure the
    // browser does not have — a false alarm is as bad as a missed one.
    value: "",
    checked: false,
    options: [],
    _text: "",
    classList: { add() {}, remove() {}, toggle() {}, contains: () => false },
    setAttribute(name, value) {
      this.attributes[name] = value;
    },
    getAttribute(name) {
      return this.attributes[name];
    },
    removeAttribute(name) {
      delete this.attributes[name];
    },
    hasAttribute(name) {
      return name in this.attributes;
    },
    appendChild(child) {
      this.children.push(child);
      return child;
    },
    _handlers: {},
    addEventListener(event, handler) {
      (this._handlers[event] ||= []).push(handler);
    },
    click() {
      for (const handler of this._handlers.click ?? []) handler();
    },
    focus() {},
    select() {},
    blur() {},
    querySelectorAll(selector) {
      return queryAll(this, selector);
    },
    querySelector(selector) {
      return queryAll(this, selector)[0] ?? null;
    },
    get textContent() {
      return this._text;
    },
    set textContent(value) {
      this._text = value;
      if (value === "") this.children = [];
    },
    get innerText() {
      return this._text;
    },
  };
  return node;
}

function run(path) {
  const data = JSON.parse(readFileSync(path, "utf8"));

  // The viewer mounts everything inside #app: a rail of buttons and a main
  // panel. One slot is all the stub needs.
  const slots = new Map();
  slots.set("app", element("div"));

  globalThis.window = {
    KLEW_DATA: data,
    scrollTo() {},
    // The print hook binds these; without them the module throws before a
    // single menu is built, which is a failure the browser does not have.
    addEventListener() {},
    matchMedia: () => ({ matches: false, addEventListener() {} }),
  };
  globalThis.getSelection = () => ({ removeAllRanges() {}, addRange() {} });
  globalThis.document = {
    createElement: element,
    createElementNS: (_ns, tag) => element(tag),
    getElementById: (id) => slots.get(id) ?? element("div"),
    createRange: () => ({ selectNodeContents() {} }),
    // The keyboard shortcuts bind on document; the search box focuses and
    // selects. Without these the module throws before a single menu is built,
    // which is a failure the browser does not have.
    addEventListener() {},
    activeElement: null,
    body: element("body"),
  };

  const source = readFileSync(new URL("./app.js", import.meta.url), "utf8");

  // The IIFE renders the first tab on load; the rest render on click, which
  // the stub cannot fire. So each tab's renderer is invoked directly below.
  const failures = [];
  try {
    new Function(source)();
  } catch (error) {
    failures.push(`module body: ${error.message}`);
  }

  // Walk the mounted tree for the rail buttons and the main panel.
  //
  // Classes are read from `attributes.class`, not from `className`: the viewer
  // sets them with setAttribute, and a stub property that is always undefined
  // makes every check here quietly pass.
  // The report is one scrolling document: every section is built at mount,
  // so there is nothing to click and every section is exercised on load.
  const classOf = (node) => String(node.attributes?.class ?? "");
  const found = { sheets: [], tabs: [], footLinks: [], main: null };
  const walk = (node) => {
    const cls = classOf(node);
    if (cls.split(" ").includes("tab")) found.tabs.push(node);
    if (cls.split(" ").includes("foot-link")) found.footLinks.push(node);
    if (cls === "sheet") found.sheets.push(node);
    if (cls === "main") found.main = node;
    for (const child of node.children ?? []) walk(child);
  };
  walk(slots.get("app"));

  if (!found.main) failures.push("the document was never mounted");
  if (found.tabs.length < 5) {
    failures.push(`only ${found.tabs.length} menus were built`);
  }
  // The small print is off the menu bar and reached from the footer. It is
  // still a menu and still has to render — a screen nothing opens is a screen
  // nobody tests.
  if (found.footLinks.length < 1) {
    failures.push("the footer link to the small print is missing");
  }

  // Every card starts closed, so a menu opens as a list of headings a reader
  // can steer from rather than four hundred rows they have to scroll past.
  // The worklist is the exception: it is the answer, not the index.
  const openBlocks = [];
  const scanBlocks = (node) => {
    const cls = classOf(node);
    if (cls.split(" ").includes("block") && node.attributes.open !== undefined) {
      openBlocks.push(node.querySelectorAll("h2")[0]?.textContent ?? "?");
    }
    for (const child of node.children ?? []) scanBlocks(child);
  };
  for (const panel of found.main?.children ?? []) {
    // The worklist has no cards of its own, so anything found here belongs to
    // one of the other menus whatever order they were built in.
    if (!JSON.stringify(panel).includes("What to fix")) scanBlocks(panel);
  }
  if (openBlocks.length) {
    const names = openBlocks.slice(0, 3).join(", ");
    failures.push(
      `${openBlocks.length} card(s) outside the worklist start open: ${names}`
    );
  }

  // Every menu, not only the one that opens. Without clicking through, this
  // exercises one menu out of six and proves almost nothing — which is exactly
  // what an earlier version of this harness did, reporting "ok" against a
  // deliberately broken renderer.
  const rendered = [];
  for (const tab of [...found.tabs, ...found.footLinks]) {
    const menu = tab.textContent;
    try {
      tab.click();
    } catch (error) {
      failures.push(`${menu}: ${error.message}`);
      continue;
    }
    rendered.push([menu, JSON.stringify(found.main)]);
  }

  // The guard that swallows a throw into the page. A try/catch turning a
  // crash into a polite message is right for the reader and invisible to a
  // test unless the test looks for the message — which is how the last bug
  // survived.
  for (const [screen, text] of rendered) {
    if (text.includes("could not be drawn")) {
      const detail = text.match(/"_text":"([^"]*(?:Error|error)[^"]*)"/);
      failures.push(`${screen} threw: ${detail ? detail[1] : "see report"}`);
    }
  }

  // `name` is the normalised matching key — `PROGRAMS/01_SDTM_DM.SAS`.
  // `raw_name` is what the programmer typed. Anywhere the uppercase form
  // reaches the page is a rendering that reached for the wrong field.
  const SHOUTED = /[A-Z0-9_]+\/[A-Z0-9_]+\.SAS/g;
  for (const [screen, text] of rendered) {
    const shouted = [...new Set(text.match(SHOUTED) ?? [])];
    if (shouted.length) {
      failures.push(`${screen}: normalised names on screen: ${shouted.slice(0, 2).join(", ")}`);
    }
  }

  // No rule identifier on screen. A check has a name; the ID lives behind the
  // technical-detail expander, where a reader only lands on purpose.
  const BARE_ID = /"_text":"(?:DEAD|RISK|SAFE|TRACE|DUP|HARD|MAINT|DOC|FMT|LOG|RUN|QC|GPP|EFF)[0-9]{3}"/g;
  for (const [screen, text] of rendered) {
    // One screen publishes the identifiers on purpose: the rule list in Run
    // details exists so somebody can name a rule in klew.toml. Everywhere else
    // a rule number is a thing a reader would have to learn before they could
    // read a finding, which is the whole reason for this assertion.
    if (text.includes("Every rule Klew has")) continue;
    const bare = text.match(BARE_ID);
    if (bare) failures.push(`${screen}: a rule identifier is on screen: ${bare[0]}`);
  }

  // And the exemption is not a hole: that screen must actually carry them, so
  // a rule list that quietly stopped rendering would fail here rather than
  // pass by being empty.
  const ruleList = rendered.find(([, text]) => text.includes("Every rule Klew has"));
  if (ruleList && !BARE_ID.test(ruleList[1])) {
    failures.push("the rule list renders no rule identifiers");
  }

  // No screen may say a check found nothing when the data says it found
  // something.
  //
  // RISK005 did exactly that: the badge beside the line read "2 findings" and
  // the body underneath read "Klew looked and found none". Its findings are
  // Limitations outside Traceability, which the worklist drops on purpose, and
  // the empty list was read as an empty result. A checklist is what somebody
  // signs, so a false pass on it is the worst thing this page can print — and
  // it survived every structural check because the page rendered perfectly.
  const foundSomething = new Map(
    (data.checks ?? [])
      .filter((c) => c.ran && c.instances > 0)
      .map((c) => [c.name ?? c.rule, { rule: c.rule, instances: c.instances }])
  );

  // Walked as a tree rather than searched as text: the rendered pages are
  // stored as serialized DOM, so a substring window cannot tell a claim under
  // one check's line from the same words three checks further down.
  const everyText = (node, into) => {
    if (node?._text && String(node._text).trim()) into.push(String(node._text).trim());
    for (const child of node?.children ?? []) everyText(child, into);
    return into;
  };
  const walkChecks = (node) => {
    if (node?.tagName === "details") {
      const texts = everyText(node, []);
      const claimsNone = texts.some((t) => t.includes("found none"));
      if (claimsNone) {
        for (const [name, check] of foundSomething) {
          if (texts.some((t) => t === name)) {
            // One message per rule, not one per menu it appears on.
            const said = `${check.rule} found ${check.instances}, and its row says "found none"`;
            if (!failures.includes(said)) failures.push(said);
          }
        }
      }
    }
    for (const child of node?.children ?? []) walkChecks(child);
  };
  for (const tab of [...found.tabs, ...found.footLinks]) {
    try {
      tab.click();
    } catch {
      continue;
    }
    walkChecks(found.main);
  }

  // A dataset something here writes was not built outside the study.
  //
  // ADAM.ADAE was reported that way because its producer is the first program
  // in the study, entity 0, and the card tested the id for truthiness. Every
  // other row was right, so it read as a fact about ADAE.
  const kindOf = new Map((data.entities ?? []).map((e) => [e.id, e]));
  const writtenHere = new Set(
    (data.edges ?? [])
      .filter((e) => e.kind === "Writes" && kindOf.get(e.from)?.kind === "Program")
      .map((e) => String(kindOf.get(e.to)?.name).toLowerCase())
  );
  const walkFlows = (node) => {
    if (classOf(node).split(" ").includes("flow")) {
      const texts = everyText(node, []);
      if (texts.includes("built outside this study")) {
        const name = texts.find((t) => writtenHere.has(t.toLowerCase()));
        if (name) failures.push(`${name} is written here and shown as built outside this study`);
      }
    }
    for (const child of node?.children ?? []) walkFlows(child);
  };
  walkFlows(found.main);

  // A row's code must be the code at that row's line.
  //
  // The snippet was captured once per finding, from its first location, while
  // a finding aggregating nine duplicated blocks renders nine rows. All nine
  // showed the first block — the same lines nine times, each under a different
  // path and line number, which is worse than no code at all: it is evidence
  // for a claim about somewhere else. Nothing structural caught it, because
  // every row rendered perfectly.
  const rowsWithCode = [];
  const walkRows = (node) => {
    const cls = node?.attributes?.class ?? "";
    if (typeof cls === "string" && cls.split(" ").includes("work-row")) {
      const texts = [];
      const gather = (n) => {
        const c = n?.attributes?.class ?? "";
        const classes = typeof c === "string" ? c.split(" ") : [];
        if (classes.includes("work-at")) texts.push(["at", allText(n)]);
        if (classes.includes("work-code")) texts.push(["code", allText(n)]);
        for (const child of n?.children ?? []) gather(child);
      };
      gather(node);
      const at = texts.find((t) => t[0] === "at")?.[1];
      const code = texts.find((t) => t[0] === "code")?.[1];
      if (at && code) rowsWithCode.push({ at, code });
    }
    for (const child of node?.children ?? []) walkRows(child);
  };
  const allText = (node) => {
    const out = [];
    const walk = (n) => {
      if (n?._text) out.push(String(n._text));
      for (const child of n?.children ?? []) walk(child);
    };
    walk(node);
    return out.join("\n");
  };

  // Every location link must open the code it names.
  //
  // A link that falls back to the program's summary page looks like a working
  // link until it is clicked — the panel opens, a heading appears, and only a
  // reader who knew what to expect can tell it is the wrong thing. On a
  // full-pipeline study fixture that was 306 of 1,050 links: source was
  // carried for files with findings only, while a location is also rendered
  // for a duplicated block, a
  // PROC COMPARE, a macro definition, a graph edge and a broken chain. A
  // further 114 were a second builder, whereRange, that nobody updated.
  const linkFailures = [];
  const walkLinks = (node, into) => {
    const cls = String(node?.attributes?.class ?? "");
    const classes = cls.split(" ");
    if (classes.includes("elink") && classes.includes("where")) into.push(node);
    for (const child of node?.children ?? []) walkLinks(child, into);
    return into;
  };

  let linksClicked = 0;
  for (const tab of [...found.tabs, ...found.footLinks]) {
    try {
      tab.click();
    } catch {
      continue;
    }
    walkRows(found.main);

    for (const link of walkLinks(found.main, [])) {
      const label = allText(link).trim();
      if (!/^.*:\d+(-\d+)?$/.test(label)) continue;
      try {
        link.click();
      } catch (error) {
        linkFailures.push(`${label} threw: ${error.message}`);
        continue;
      }
      linksClicked++;
      // The panel is appended to document.body, outside `main`.
      const panel = globalThis.document.body.children.find(
        (node) => node.attributes?.id === "klew-detail"
      );
      const opened = panel ? everyText(panel, []) : [];
      const said = `${label} opened something other than the code`;
      if (!opened.includes("source") && !linkFailures.includes(said)) {
        linkFailures.push(said);
      }
    }
  }
  for (const failure of linkFailures.slice(0, 8)) failures.push(failure);
  if (process.env.KLEW_SMOKE_ROWS) {
    console.error(`${path}: ${linksClicked} location link(s) clicked`);
  }

  // A check that matches nothing passes, and reads exactly like a check that
  // matched everything. This prints what it actually looked at.
  if (process.env.KLEW_SMOKE_ROWS) {
    console.error(`${path}: ${rowsWithCode.length} row(s) with a numbered listing`);
  }

  for (const row of rowsWithCode) {
    const line = Number(String(row.at).trim().split(":").pop());
    // Only the numbered listings this check can read. A log excerpt is
    // evidence of a different shape and carries no line gutter.
    const numbers = [...String(row.code).matchAll(/^\s*(\d+) \|/gm)].map((m) => Number(m[1]));
    if (!Number.isFinite(line) || !numbers.length) continue;
    if (line < numbers[0] || line > numbers[numbers.length - 1]) {
      const said = `a row at line ${line} shows code from lines ${numbers[0]}–${numbers[numbers.length - 1]}`;
      if (!failures.includes(said)) failures.push(said);
    }
  }

  // The wording is the product here, and it is the one thing no assertion can
  // check. KLEW_SMOKE_TEXT=1 prints what a reader actually sees on each
  // screen, so the sentences can be read against a real project rather than
  // reasoned about.
  if (process.env.KLEW_SMOKE_TEXT) {
    for (const tab of [...found.tabs, ...found.footLinks]) {
      tab.click();
      console.log("\n=== " + tab.textContent + " ===");
      const say = (node, depth) => {
        if (depth > 4) return;
        const text = node._text;
        if (text && String(text).trim()) console.log("  ".repeat(depth) + text);
        for (const child of node.children ?? []) say(child, depth + 1);
      };
      for (const child of found.main.children ?? []) say(child, 0);
    }
  }

  return { path, screens: found.tabs.length + found.footLinks.length, failures };
}

/* No name may be defined twice, and nothing may be defined and never called.
 *
 * `app.js` is one long scope, so a second `function results()` silently
 * replaces the first for the whole file — no error, no warning, and the
 * surviving one may do something quite different. That happened: two
 * `results()` differed by a filter, and the one that won dropped the rule that
 * an analysis dataset which ships is not a table. The comment explaining the
 * decision sat above the dead copy.
 *
 * The dead half of the check is what catches it early. A function nothing
 * calls is usually residue from a rewritten card, and residue is where the
 * next shadowed name comes from.
 */
function auditSource() {
  const source = readFileSync(new URL("./app.js", import.meta.url), "utf8");
  const defined = new Map();
  for (const match of source.matchAll(/function\s+([A-Za-z_$][\w$]*)\s*\(/g)) {
    defined.set(match[1], (defined.get(match[1]) ?? 0) + 1);
  }

  const problems = [];
  for (const [name, count] of defined) {
    if (count > 1) {
      problems.push(`${name} is defined ${count} times — the last one silently wins`);
      continue;
    }
    const uses = source.match(new RegExp(`\\b${name.replace(/[\\^$.*+?()[\]{}|]/g, "\\$&")}\\b`, "g")) ?? [];
    if (uses.length <= count) problems.push(`${name} is defined and never called`);
  }
  return problems;
}

const paths = process.argv.slice(2);
if (paths.length === 0) {
  console.error("usage: node viewer/smoke.mjs <audit.json> [...]");
  process.exit(2);
}

const sourceProblems = auditSource();
if (sourceProblems.length) {
  console.error("FAIL viewer/app.js");
  for (const problem of sourceProblems) console.error(`       ${problem}`);
  process.exit(1);
}

let bad = 0;
for (const path of paths) {
  const result = run(path);
  if (result.failures.length) {
    bad += 1;
    console.error(`FAIL ${result.path}`);
    for (const failure of result.failures) console.error(`       ${failure}`);
  } else {
    console.log(`ok   ${result.path} — ${result.screens} menus rendered`);
  }
}

process.exit(bad === 0 ? 0 : 1);
