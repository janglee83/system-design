import type { SimEvent } from "@sd/sim";
import { describe, expect, it } from "vitest";
import { failureCause, type CauseInput } from "./failure-cause";

/** A timeline of `frames` frames at 100 ms, from per-node series (missing series are zeros, up is 1). */
function input(series: Record<string, Partial<Record<"busy" | "rejected" | "up", number[]>>>, events: SimEvent[] = [], extra: Partial<CauseInput> = {}): CauseInput {
  const nodeIds = Object.keys(series);
  return {
    events,
    timeline: {
      nodeIds,
      frameMs: 100,
      series: (id, field) => {
        const s = series[id]?.[field as "busy" | "rejected" | "up"];
        return Float32Array.from(s ?? Array.from({ length: 6 }, () => (field === "up" ? 1 : 0)));
      },
    },
    warnings: [],
    requestsUnreachable: 0,
    ...extra,
  };
}

describe("failureCause: the evidence ranks the blame (QA: the callout blamed a busy database for a web outage)", () => {
  it("names a node that went down before one that was merely busy", () => {
    // c-l0-first-launch: the web server goes down at 3 s; PostgreSQL was the busiest node.
    const c = failureCause(
      input(
        {
          "client-1": {},
          "web-server-1": { busy: [0.5, 0.6, 0.6, 0, 0, 0], up: [1, 1, 1, 0, 0, 0] },
          "postgres-1": { busy: [0.7, 0.98, 0.9, 0, 0, 0] },
        },
        [{ atMs: 3000, node: "web-server-1", code: "instance.down", params: { remaining: 0 } }],
      ),
    );
    expect(c).toEqual({ kind: "down", nodeId: "web-server-1", atMs: 3000 });
  });

  it("takes the time from the up series when no event says so, and the earliest outage first", () => {
    const c = failureCause(input({ a: { up: [1, 1, 1, 1, 0, 0] }, b: { up: [1, 0, 0, 0, 0, 0] } }));
    expect(c).toEqual({ kind: "down", nodeId: "b", atMs: 100 });
  });

  it("puts rejections ahead of a partial outage and of peak busy", () => {
    const c = failureCause(
      input(
        { lb: { busy: [0.99, 0.99] }, web: { rejected: [0, 0, 40, 80, 10, 0], busy: [0.5, 1, 1, 1, 1, 0.5] }, db: { busy: [1, 1] } },
        [{ atMs: 1000, node: "lb", code: "lb.node-down", params: { remaining: 1 } }],
      ),
    );
    expect(c).toEqual({ kind: "rejected", nodeId: "web", atMs: 200 });
  });

  it("names a partial outage when nothing was rejected", () => {
    const c = failureCause(input({ web: { busy: [0.4] }, db: { busy: [0.9] } }, [{ atMs: 2500, node: "web", code: "instance.down", params: { remaining: 2 } }]));
    expect(c).toEqual({ kind: "partial", nodeId: "web", atMs: 2500 });
  });

  it("names an unreachable node when requests were lost as unreachable", () => {
    const c = failureCause(
      input({ web: { busy: [0.9] }, db: {} }, [], {
        warnings: [{ code: "node.unreachable", nodeId: "db", edgeId: null, field: null, blocking: false }],
        requestsUnreachable: 120,
      }),
    );
    expect(c).toEqual({ kind: "unreachable", nodeId: "db" });
  });

  it("falls back to peak busy, keeping timeline order on ties, and is null for an empty timeline", () => {
    expect(failureCause(input({ a: { busy: [0.5, 0.8] }, b: { busy: [0.8, 0.2] } }))).toEqual({ kind: "busy", nodeId: "a", peakBusy: expect.closeTo(0.8, 5) });
    expect(failureCause(input({}))).toBeNull();
  });
});
