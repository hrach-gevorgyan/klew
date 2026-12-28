// The two things release.yml needs to know about a version.
//
//   node scripts/release.mjs check v0.2.0   the tag, Cargo.toml and CHANGELOG.md agree
//   node scripts/release.mjs notes v0.2.0   the text for the GitHub release

import { readFileSync } from "node:fs";

const [command, tag] = process.argv.slice(2);
const version = String(tag ?? "").replace(/^v/, "");
const fail = (message) => {
  console.error(`::error::${message}`);
  process.exit(1);
};
if (!/^\d+\.\d+\.\d+$/.test(version)) fail(`"${tag}" is not a version tag like v0.2.0`);

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8").replace(/\r\n/g, "\n");

const cargo = read("Cargo.toml").match(/^version = "(.+)"$/m)?.[1];
if (cargo !== version) fail(`the tag says ${version} and Cargo.toml says ${cargo}`);

const section = read("CHANGELOG.md")
  .split(/\n(?=## )/)
  .find((part) => part.startsWith(`## ${version} `) || part.startsWith(`## ${version}\n`));
const changes = section?.split("\n").slice(1).join("\n").trim();
if (!changes) fail(`CHANGELOG.md has nothing under "## ${version}"`);

if (command === "check") {
  console.log(`${version}: tag, Cargo.toml and CHANGELOG.md agree`);
} else if (command === "notes") {
  console.log(`${changes}

## Download

One file, nothing to install.

| System | File | First run |
|---|---|---|
| Windows | \`klew-${tag}-windows.zip\` | \`klew.exe audit path\\to\\study\` |
| Linux (x86-64) | \`klew-${tag}-linux.tar.gz\` | \`./klew audit path/to/study\` |
| macOS (Apple Silicon) | \`klew-${tag}-macos.tar.gz\` | Not signed by Apple: allow it once in System Settings, Privacy & Security |

Check a download against \`SHA256SUMS.txt\`.

Klew © 2026 Hrach Gevorgyan. Free to use, not to sell: see LICENSE.`);
} else {
  fail(`unknown command "${command}"`);
}
