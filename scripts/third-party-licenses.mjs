// The licence text of every library compiled into the klew binary, for one
// platform. Their licences ask for it to travel with the binary.
//
//   node scripts/third-party-licenses.mjs x86_64-pc-windows-msvc

import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";

const target = process.argv[2];
if (!target) {
  console.error("usage: node scripts/third-party-licenses.mjs <target>");
  process.exit(2);
}

const metadata = JSON.parse(
  execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", target], {
    encoding: "utf8",
    maxBuffer: 1 << 28,
    stdio: ["ignore", "pipe", "ignore"],
  })
);
const packages = new Map(metadata.packages.map((p) => [p.id, p]));
const nodes = new Map(metadata.resolve.nodes.map((n) => [n.id, n]));

// Normal dependencies only: build and test tools are not in the binary.
const root = metadata.packages.find((p) => p.name === "klew-cli").id;
const shipped = new Set([root]);
const queue = [root];
while (queue.length) {
  for (const dep of nodes.get(queue.pop()).deps) {
    if (!dep.dep_kinds.some((k) => k.kind === null) || shipped.has(dep.pkg)) continue;
    shipped.add(dep.pkg);
    queue.push(dep.pkg);
  }
}

const libraries = [...shipped]
  .map((id) => packages.get(id))
  .filter((p) => p.source)
  .sort((a, b) => a.name.localeCompare(b.name));

console.log(`Klew includes the ${libraries.length} libraries below. Each keeps its own licence.\n`);
let missing = 0;
for (const p of libraries) {
  const folder = dirname(p.manifest_path);
  const files = readdirSync(folder).filter((f) => /^(licen[sc]e|copying|notice|unlicense)/i.test(f));
  if (!files.length) {
    console.error(`${p.name} ${p.version} carries no licence file`);
    missing += 1;
  }
  console.log(`${"=".repeat(78)}\n${p.name} ${p.version} (${p.license})\n${p.repository ?? ""}\n`);
  for (const file of files) {
    try {
      console.log(readFileSync(join(folder, file), "utf8").trim() + "\n");
    } catch (error) {
      if (error.code !== "EISDIR") throw error;
    }
  }
}
process.exit(missing ? 1 : 0);
