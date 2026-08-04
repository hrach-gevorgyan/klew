/* A selector engine, because `querySelectorAll` returning `[]` was a lie the
 * harness told about itself.
 *
 * Everything that reads the tree back — the folding, the row counts on a
 * card's header, the search filter — calls it, so with a stub that always
 * answered "nothing" none of that code had ever run under test. It reported
 * `ok` while `fold()` did nothing at all.
 *
 * Handles what the viewer uses and no more: comma-separated groups, tag and
 * `.class` simple selectors, descendant and `>` combinators, and `*`. Anything
 * else throws rather than silently matching nothing, which is the failure mode
 * this replaces.
 */
function parseSelector(selector) {
  return selector.split(",").map((group) => {
    const steps = [];
    let child = false;
    for (const token of group.trim().split(/\s+/)) {
      if (token === ">") {
        child = true;
        continue;
      }
      const parts = token.split(".");
      const tag = parts[0] && parts[0] !== "*" ? parts[0].toUpperCase() : null;
      const classes = parts.slice(1).filter(Boolean);
      if (!tag && !classes.length && token !== "*") {
        throw new Error(`smoke.mjs cannot parse selector: ${selector}`);
      }
      steps.push({ tag, classes, child });
      child = false;
    }
    return steps;
  });
}

function stepMatches(node, step) {
  if (step.tag && String(node.tagName).toUpperCase() !== step.tag) return false;
  const classes = String(node.attributes?.class ?? "").split(/\s+/);
  return step.classes.every((wanted) => classes.includes(wanted));
}

/* Walks the ancestry backwards. `chain` is the list of nodes from the search
 * root down to the candidate, so a descendant step may skip levels and a child
 * step may not. */
function chainMatches(chain, steps) {
  let at = chain.length - 1;
  for (let s = steps.length - 1; s >= 0; s -= 1) {
    const step = steps[s];
    if (at < 0) return false;
    if (s === steps.length - 1) {
      if (!stepMatches(chain[at], step)) return false;
      at -= 1;
      continue;
    }
    if (steps[s + 1].child) {
      if (at < 0 || !stepMatches(chain[at], step)) return false;
      at -= 1;
      continue;
    }
    while (at >= 0 && !stepMatches(chain[at], step)) at -= 1;
    if (at < 0) return false;
    at -= 1;
  }
  return true;
}

export function queryAll(root, selector) {
  const groups = parseSelector(selector);
  const found = [];
  const walk = (node, chain) => {
    for (const child of node.children ?? []) {
      const next = chain.concat([child]);
      if (groups.some((steps) => chainMatches(next, steps))) found.push(child);
      walk(child, next);
    }
  };
  walk(root, [root]);
  return found;
}
