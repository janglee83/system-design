import type { Goal, Verdict } from "@sd/sim";
import { describe, expect, it } from "vitest";
import { verdictView } from "./verdict-model";

const GOALS: Goal[] = [
  { id: "fast", metric: "p95", op: "<=", value: 50 },
  { id: "no-drops", metric: "requestsRejected", op: "<=", value: 0 },
  { id: "up", metric: "availability", op: ">=", value: 0.98 },
];
const cause = { kind: "busy" as const, nodeId: "web-server-1", peakBusy: 1.3 };
const FINE = { availability: 1, requestsRejected: 0, requestsTimedOut: 0 };

describe("verdictView (design-system §7.3)", () => {
  it("is neutral without goals (the free Lab)", () => {
    expect(verdictView({ goals: [], verdict: null, cause, metrics: FINE })).toEqual({ kind: "neutral", trouble: null });
  });

  it("counts met goals and keeps the goal order for the chips", () => {
    const verdict: Verdict = {
      passed: false,
      score: 40,
      stars: 1,
      goals: [
        { id: "up", passed: true, measured: 0.99 },
        { id: "fast", passed: false, measured: 184 },
        { id: "no-drops", passed: false, measured: 2000 },
      ],
    };
    const v = verdictView({ goals: GOALS, verdict, cause, metrics: FINE });
    if (v.kind !== "graded") throw new Error(v.kind);
    expect(v.passed).toBe(false);
    expect([v.met, v.total]).toEqual([1, 3]);
    expect(v.chips.map((c) => [c.id, c.passed, c.measured])).toEqual([
      ["fast", false, 184],
      ["no-drops", false, 2000],
      ["up", true, 0.99],
    ]);
    // The first failed goal, with the cause the evidence ranked first (failure-cause.test.ts).
    expect(v.failing).toEqual({ goalId: "fast", cause });
  });

  it("has no failing node when every goal is met", () => {
    const verdict: Verdict = { passed: true, score: 100, stars: 3, goals: GOALS.map((g) => ({ id: g.id, passed: true, measured: 1 })) };
    const v = verdictView({ goals: GOALS, verdict, cause, metrics: FINE });
    expect(v).toMatchObject({ kind: "graded", passed: true, met: 3, total: 3, failing: null });
  });

  it("has no failing entry when the run gave no cause to blame", () => {
    const verdict: Verdict = { passed: false, score: 0, stars: 0, goals: [{ id: "fast", passed: false, measured: 90 }] };
    expect(verdictView({ goals: GOALS.slice(0, 1), verdict, cause: null, metrics: FINE })).toMatchObject({ failing: null });
  });

  it("flags a free-Lab run that went wrong, with its cause (QA: 17% availability still showed a green tick)", () => {
    const down = { kind: "down" as const, nodeId: "web-server-1", atMs: 3000 };
    const free = (metrics: typeof FINE, c: typeof cause | typeof down | null) => verdictView({ goals: [], verdict: null, cause: c, metrics });
    expect(free({ ...FINE, availability: 0.17 }, cause)).toEqual({ kind: "neutral", trouble: cause });
    expect(free({ ...FINE, availability: 0.995, requestsRejected: 3 }, cause)).toEqual({ kind: "neutral", trouble: cause });
    expect(free({ ...FINE, requestsTimedOut: 1 }, cause)).toEqual({ kind: "neutral", trouble: cause });
    expect(free(FINE, down)).toEqual({ kind: "neutral", trouble: down });
    // A healthy run stays neutral even though some node was the busiest.
    expect(free(FINE, cause)).toEqual({ kind: "neutral", trouble: null });
  });
});

