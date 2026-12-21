// 30 nodes: 1 client, 2 load balancers, 20 web servers, 7 databases; 42 edges. Valid, no faults.
// Writes thirty-nodes.sdlab.json next to this file; rerun only if the design format changes.
import fs from "node:fs";

const nodes = [];
const edges = [];
let e = 0;
const node = (id, kind, x, y, extra = {}) => nodes.push({ id, kind, label: "", replicas: 1, config: {}, position: { x, y }, groupId: null, ...extra });
const edge = (from, to, kind) => edges.push({ id: `e${++e}`, from, to, kind });

node("client-1", "client", 64, 704);
for (let i = 1; i <= 2; i++) {
  node(`lb-${i}`, "lb", 336, 352 + (i - 1) * 704);
  edge("client-1", `lb-${i}`, "http");
}
for (let i = 1; i <= 20; i++) {
  node(`web-server-${i}`, "web-server", 608, 64 + (i - 1) * 176, { config: { cpu: 2 } });
  edge(`lb-${i <= 10 ? 1 : 2}`, `web-server-${i}`, "http");
}
for (let i = 1; i <= 7; i++) node(`postgres-${i}`, "postgres", 880, 64 + (i - 1) * 480, { config: { readReplicas: 1 } });
for (let i = 1; i <= 20; i++) edge(`web-server-${i}`, `postgres-${((i - 1) % 7) + 1}`, "db");

const design = {
  designFormatVersion: 1,
  engineVersion: "0.1.0",
  name: "Thirty components",
  nodes,
  edges,
  groups: [],
  workload: { profile: "mixed", baseRps: 40000, writeRatio: 0.2, clients: 20000, clientTimeoutMs: 1000, surge: null, params: {} },
  faults: [],
  calibration: {},
  durationMs: 10000,
  seed: 1,
  locked: [],
  challenge: null,
};
fs.writeFileSync(new URL("./thirty-nodes.sdlab.json", import.meta.url), `${JSON.stringify(design, null, 2)}\n`);
