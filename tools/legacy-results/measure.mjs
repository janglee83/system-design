// Prints the main metrics of each given fixture or input (a measuring aid for writing golden
// expectations; never used to set them blindly). Usage: node measure.mjs <sim-cli> files...
import { execFileSync } from "node:child_process";
const [bin, ...files] = process.argv.slice(2);
const keys = ["p50", "p95", "availability", "requestsRejected", "requestsUnreachable", "peakDbConnections", "peakBusy", "cacheOps", "cacheHitRatio", "cdnHitRatio", "peakQueueDepth", "lostMessages", "costPerMonth", "retriesSent", "requestsThrottled", "peakInstances", "lostSessions", "duplicateIds", "outOfOrderIds", "statusFlaps", "staleOnline", "inboxWritesPerSec"];
for (const f of files) {
  const r = JSON.parse(execFileSync(bin, ["result", f], { encoding: "utf8", maxBuffer: 1 << 28 }));
  const m = r.metrics;
  const parts = keys.filter((k) => m[k] !== null && m[k] !== undefined && m[k] !== 0).map((k) => `${k}=${+Number(m[k]).toPrecision(5)}`);
  const ev = [...new Set(r.events.map((e) => e.code))].join(",");
  console.log(`${f.split("/").pop()}: ${parts.join(" ")} | ${ev}`);
}
