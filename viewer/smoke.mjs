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
    querySelectorAll() {
      return [];
    },
    querySelector() {
      return null;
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

  const slots = new Map();
  for (const id of ["klew-header", "klew-stats", "klew-tabs", "klew-main", "klew-coverage"]) {
    slots.set(id, element("div"));
  }

  globalThis.window = { KLEW_DATA: data };
  globalThis.getSelection = () => ({ removeAllRanges() {}, addRange() {} });
  globalThis.document = {
    createElement: element,
    createElementNS: (_ns, tag) => element(tag),
    getElementById: (id) => slots.get(id) ?? element("div"),
    createRange: () => ({ selectNodeContents() {} }),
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

  const nav = slots.get("klew-tabs");
  const main = slots.get("klew-main");

  if (nav.children.length === 0) {
    failures.push("no tabs were created at all");
  }

  // Only the first tab renders on load; the rest render on click. Without
  // firing those, this test exercises one view out of nine and proves almost
  // nothing — which is exactly what it did on its first run, reporting "ok"
  // against a deliberately broken renderer.
  for (const button of nav.children) {
    try {
      button.click();
    } catch (error) {
      failures.push(`${button.textContent}: ${error.message}`);
    }
  }

  // Both guards that swallow a throw into the page. A `try/catch` that turns a
  // crash into a polite message is right for the reader and invisible to a
  // test unless the test looks for the message — which is how the last bug
  // survived.
  for (const panel of main.children) {
    const text = JSON.stringify(panel);
    if (text.includes("This view could not be drawn")) {
      const detail = text.match(/"_text":"([^"]*(?:Error|error)[^"]*)"/);
      failures.push(
        `${panel.attributes.id ?? "?"} threw: ${detail ? detail[1] : "see report"}`
      );
    }
    if (text.includes("This section could not be drawn")) {
      failures.push(`${panel.attributes.id ?? "?"} has a section that threw`);
    }
  }

  // `name` is the normalised matching key — `PROGRAMS/01_SDTM_DM.SAS`.
  // `raw_name` is what the programmer typed. Anywhere the uppercase form
  // reaches the page is a rendering that reached for the wrong field, and
  // checking it by reading the source missed one for months.
  const rendered = JSON.stringify([main, slots.get("klew-stats")].map((n) => n));
  const shouted = [...new Set(rendered.match(/[A-Z0-9_]+\/[A-Z0-9_]+\.SAS/g) ?? [])];
  if (shouted.length) {
    failures.push(
      `normalised names reached the page: ${shouted.slice(0, 3).join(", ")}`
    );
  }

  // The header is the one thing every reader sees, and a count with a
  // nonsense qualifier under it reads as broken. KLEW_SMOKE_HEADER=1 prints
  // it so the wording can be checked against a real project.
  if (process.env.KLEW_SMOKE_HEADER) {
    for (const node of slots.get("klew-header").children) {
      if (node.className === "verdict-box") {
        for (const line of node.children) console.log("   " + line.textContent);
      }
    }
    for (const stat of slots.get("klew-stats").children) {
      console.log("   " + stat.children.map((c) => c.textContent).join("  |  "));
    }
    for (const node of slots.get("klew-coverage").children) {
      console.log("   footer: " + (node.children[0]?.textContent ?? ""));
    }
  }

  return { path, tabs: nav.children.length, failures };
}

const paths = process.argv.slice(2);
if (paths.length === 0) {
  console.error("usage: node viewer/smoke.mjs <audit.json> [...]");
  process.exit(2);
}

let bad = 0;
for (const path of paths) {
  const result = run(path);
  if (result.failures.length) {
    bad += 1;
    console.error(`FAIL ${result.path}`);
    for (const failure of result.failures) console.error(`       ${failure}`);
  } else {
    console.log(`ok   ${result.path} — ${result.tabs} tabs rendered`);
  }
}

process.exit(bad === 0 ? 0 : 1);
