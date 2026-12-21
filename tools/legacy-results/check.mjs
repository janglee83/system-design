// Legacy byte-identity guard (plan 1b, Task 1). Runs every input in inputs/ through
// `sim-cli result` and compares the full SimResult with expected/ (captured on main 7e0518e).
// The only allowed difference: metric keys that are absent in the expected file and null now
// (plan 1b ruling R4). Usage: node check.mjs <sim-cli binary> [--write]
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const dir = path.dirname(new URL(import.meta.url).pathname);
const [bin, flag] = process.argv.slice(2);
const write = flag === "--write";
const inputs = fs.readdirSync(path.join(dir, "inputs")).filter((f) => f.endsWith(".json")).sort();
let failed = 0;
for (const f of inputs) {
  const out = execFileSync(bin, ["result", path.join(dir, "inputs", f)], { encoding: "utf8", maxBuffer: 1 << 28 }).trim();
  const target = path.join(dir, "expected", f);
  if (write) {
    fs.writeFileSync(target, out + "\n");
    continue;
  }
  const expected = fs.readFileSync(target, "utf8").trim();
  if (out === expected) continue;
  const now = JSON.parse(out);
  const was = JSON.parse(expected);
  for (const [k, v] of Object.entries(now.metrics)) if (!(k in was.metrics) && v === null) delete now.metrics[k];
  if (JSON.stringify(now) === JSON.stringify(was)) continue;
  failed++;
  const diffs = [];
  for (const k of Object.keys({ ...was, ...now })) {
    if (JSON.stringify(was[k]) !== JSON.stringify(now[k])) diffs.push(k);
  }
  const mdiff = Object.keys({ ...was.metrics, ...now.metrics }).filter((k) => JSON.stringify(was.metrics[k]) !== JSON.stringify(now.metrics?.[k]));
  console.error(`CHANGED ${f}: sections ${diffs.join(", ")}; metrics ${mdiff.map((k) => `${k} ${was.metrics[k]} -> ${now.metrics?.[k]}`).join(", ")}`);
}
if (write) console.log(`wrote ${inputs.length} expected results`);
else if (failed) {
  console.error(`${failed} of ${inputs.length} legacy results changed`);
  process.exit(1);
} else console.log(`legacy results unchanged (${inputs.length} inputs)`);
