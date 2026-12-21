import type { SimEvent, ValidationIssue } from "@sd/sim";

/** Why a run went wrong, and where: the node "Hỏng ở đâu?" points at and the sentence it says. */
export type FailureCause =
  | { kind: "down"; nodeId: string; atMs: number }
  | { kind: "unreachable"; nodeId: string }
  | { kind: "rejected"; nodeId: string; atMs: number }
  | { kind: "partial"; nodeId: string; atMs: number }
  | { kind: "busy"; nodeId: string; peakBusy: number };

export interface CauseInput {
  events: readonly SimEvent[];
  timeline: { nodeIds: readonly string[]; frameMs: number; series(nodeId: string, field: string): Float32Array };
  warnings: readonly ValidationIssue[];
  requestsUnreachable: number;
}

/** Fault events that take instances of a node out; `remaining` says how many are left. */
const DOWN_EVENTS = new Set(["instance.down", "lb.node-down", "db.primary-down"]);

/**
 * Blame by evidence, strongest first (QA): a node that was fully down (earliest first), a node
 * clients could not reach when requests were lost that way, the node that rejected the most, a
 * partial outage, and only then the busiest node. Ties keep timeline order. Pure.
 */
export function failureCause({ events, timeline, warnings, requestsUnreachable }: CauseInput): FailureCause | null {
  const ids = timeline.nodeIds;
  if (ids.length === 0) return null;
  const firstFrame = (s: Float32Array, test: (v: number) => boolean) => {
    for (let i = 0; i < s.length; i++) if (test(s[i]!)) return i;
    return -1;
  };

  // 1. Fully down: the up series reaches 0, or a down event leaves nothing.
  let down: { nodeId: string; atMs: number } | null = null;
  for (const id of ids) {
    const event = events.find((e) => e.node === id && DOWN_EVENTS.has(e.code) && (e.params.remaining ?? e.params.replicas ?? 1) <= 0);
    const frame = firstFrame(timeline.series(id, "up"), (v) => v <= 0);
    const at = event ? event.atMs : frame >= 0 ? frame * timeline.frameMs : null;
    if (at !== null && (!down || at < down.atMs)) down = { nodeId: id, atMs: at };
  }
  if (down) return { kind: "down", ...down };

  // 2. Unreachable, when the run actually lost requests that way.
  if (requestsUnreachable > 0) {
    const w = warnings.find((x) => x.code === "node.unreachable" && x.nodeId && ids.includes(x.nodeId));
    if (w?.nodeId) return { kind: "unreachable", nodeId: w.nodeId };
  }

  // 3. The most rejections, from when they started.
  let rejected: { nodeId: string; total: number; atMs: number } | null = null;
  for (const id of ids) {
    const s = timeline.series(id, "rejected");
    let total = 0;
    for (const v of s) total += v;
    if (total > 0 && (!rejected || total > rejected.total)) rejected = { nodeId: id, total, atMs: firstFrame(s, (v) => v > 0) * timeline.frameMs };
  }
  if (rejected) return { kind: "rejected", nodeId: rejected.nodeId, atMs: rejected.atMs };

  // 4. A partial outage (some instances left).
  const partial = events.find((e) => e.node && ids.includes(e.node) && DOWN_EVENTS.has(e.code));
  if (partial?.node) return { kind: "partial", nodeId: partial.node, atMs: partial.atMs };

  // 5. The busiest node.
  let best: string | null = null;
  let peak = -Infinity;
  for (const id of ids) {
    let p = 0;
    for (const v of timeline.series(id, "busy")) if (v > p) p = v;
    if (p > peak) [best, peak] = [id, p];
  }
  return best === null ? null : { kind: "busy", nodeId: best, peakBusy: peak };
}
