// Reads SAS logs and decides whether the run actually worked.
//
// Why this is not `grep -c ERROR`: a SAS session routinely exits 0 after a
// step failed, so the exit code proves nothing and the log is the only
// verdict. And the lines that matter most in clinical code are not ERRORs at
// all — an implicit numeric-to-character conversion or a MERGE with repeats
// of BY values is how a dataset silently comes out wrong.
//
//     node fixtures/harness/check_logs.mjs out/*.log
//     node fixtures/harness/check_logs.mjs --self-test
//
// Exits non-zero if any log has a finding that is not expected for its
// project. Runs without SAS installed — which is the point of the self-test,
// since the machine this was written on has no SAS session.

import { readFileSync } from "node:fs";
import { basename } from "node:path";

// Ordered: the first pattern that matches a line wins, so the specific
// NOTE patterns are tested before anything general.
const PATTERNS = [
  {
    level: "error",
    what: "step failed",
    re: /^\s*ERROR[: ]/,
  },
  {
    level: "error",
    what: "session stopped early",
    re: /stopped processing this step because of errors/i,
  },
  {
    level: "error",
    what: "uninitialized variable",
    // A variable read before it is set. In a derivation this is a wrong
    // value, not a style problem.
    re: /NOTE: Variable .* is uninitialized/i,
  },
  {
    level: "error",
    what: "implicit type conversion",
    // The classic silent-wrong-answer note. `put`/`input` are the fix.
    re: /NOTE: (Numeric|Character) values have been converted to/i,
  },
  {
    level: "error",
    what: "merge with repeated BY values",
    // Many-to-many merge. The result is not what the programmer meant
    // often enough that this is treated as a failure.
    re: /MERGE statement has more than one data set with repeats of BY values/i,
  },
  {
    level: "warning",
    what: "invalid data",
    re: /NOTE: Invalid (data|numeric data|argument)/i,
  },
  {
    level: "warning",
    what: "format too small",
    re: /format was too small/i,
  },
  {
    level: "warning",
    what: "division by zero",
    re: /Division by zero detected/i,
  },
  {
    level: "warning",
    what: "missing values generated",
    re: /Missing values were generated as a result/i,
  },
  {
    level: "warning",
    what: "warning",
    re: /^\s*WARNING[: ]/,
  },
];

// broken_study exists to be broken; a clean log from it means the fixture
// stopped doing its job. Everything else must come out silent.
const EXPECTATIONS = {
  broken_study: { mustFail: true },
};

export function scan(text) {
  const findings = [];
  const lines = text.split(/\r?\n/);

  lines.forEach((line, index) => {
    const hit = PATTERNS.find((p) => p.re.test(line));
    if (hit) {
      findings.push({
        line: index + 1,
        level: hit.level,
        what: hit.what,
        text: line.trim().slice(0, 120),
      });
    }
  });

  return findings;
}

export function verdict(name, findings) {
  const expected = EXPECTATIONS[name] ?? {};
  const errors = findings.filter((f) => f.level === "error");

  if (expected.mustFail) {
    return errors.length > 0
      ? { ok: true, note: `${errors.length} error(s), as intended` }
      : { ok: false, note: "expected this project to fail, and it did not" };
  }
  return errors.length === 0
    ? { ok: true, note: `${findings.length} note(s), none fatal` }
    : { ok: false, note: `${errors.length} error(s)` };
}

// The project a log belongs to, from `out/simple_study.log`.
function projectOf(path) {
  return basename(path).replace(/\.log$/i, "");
}

function selfTest() {
  const cases = [
    {
      name: "a plain error is caught",
      log: "NOTE: The SAS System.\nERROR: File RAW.DEMOG does not exist.\n",
      expect: { errors: 1 },
    },
    {
      name: "an implicit conversion is treated as an error",
      log: "NOTE: Numeric values have been converted to character values at\n",
      expect: { errors: 1 },
    },
    {
      name: "a many-to-many merge is treated as an error",
      log: "NOTE: MERGE statement has more than one data set with repeats of BY values.\n",
      expect: { errors: 1 },
    },
    {
      name: "an uninitialized variable is treated as an error",
      log: "NOTE: Variable AGEGR1 is uninitialized.\n",
      expect: { errors: 1 },
    },
    {
      name: "a warning is not an error",
      log: "WARNING: Apparent symbolic reference CUTOFF not resolved.\n",
      expect: { errors: 0, total: 1 },
    },
    {
      name: "a clean log is clean",
      log: "NOTE: The data set SDTM.DM has 24 observations and 11 variables.\n" +
        "NOTE: DATA statement used (Total process time):\n",
      expect: { errors: 0, total: 0 },
    },
    {
      name: "the word error inside a title is not a finding",
      // Anchored to the start of the line, so prose does not trip it.
      log: 'title "Standard error of the mean";\n',
      expect: { errors: 0, total: 0 },
    },
    {
      name: "broken_study passes only when it fails",
      log: "ERROR: Statement is not valid.\n",
      project: "broken_study",
      expectOk: true,
    },
    {
      name: "broken_study fails when it is clean",
      log: "NOTE: fine.\n",
      project: "broken_study",
      expectOk: false,
    },
  ];

  let bad = 0;
  for (const test of cases) {
    const found = scan(test.log);
    const errors = found.filter((f) => f.level === "error").length;
    let ok = true;

    if (test.expect?.errors !== undefined && errors !== test.expect.errors) {
      ok = false;
    }
    if (test.expect?.total !== undefined && found.length !== test.expect.total) {
      ok = false;
    }
    if (test.expectOk !== undefined) {
      ok = verdict(test.project, found).ok === test.expectOk;
    }

    if (!ok) {
      bad += 1;
      console.error(`FAIL ${test.name}`);
      console.error(`       found ${JSON.stringify(found)}`);
    } else {
      console.log(`ok   ${test.name}`);
    }
  }
  return bad;
}

const args = process.argv.slice(2);

if (args.includes("--self-test")) {
  process.exit(selfTest() === 0 ? 0 : 1);
}

if (args.length === 0) {
  console.error("usage: node check_logs.mjs <log> [...] | --self-test");
  process.exit(2);
}

let bad = 0;
for (const path of args) {
  const name = projectOf(path);
  let findings;
  try {
    findings = scan(readFileSync(path, "utf8"));
  } catch (error) {
    console.error(`FAIL ${path} — ${error.message}`);
    bad += 1;
    continue;
  }

  const result = verdict(name, findings);
  if (!result.ok) {
    bad += 1;
    console.error(`FAIL ${path} — ${result.note}`);
    for (const f of findings.filter((x) => x.level === "error")) {
      console.error(`       line ${f.line}: ${f.what} — ${f.text}`);
    }
  } else {
    console.log(`ok   ${path} — ${result.note}`);
    for (const f of findings) {
      console.log(`       line ${f.line}: ${f.what} — ${f.text}`);
    }
  }
}

process.exit(bad === 0 ? 0 : 1);
