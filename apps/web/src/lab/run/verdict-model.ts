import type { Goal, Verdict } from "@sd/sim";
import type { FailureCause } from "./failure-cause";

export interface GoalChip extends Goal {
  passed: boolean;
  measured: number | null;
}

export type VerdictView =
  /** The free Lab: no goals. `trouble` is set when the run went wrong, with what to blame (QA). */
  | { kind: "neutral"; trouble: FailureCause | null }
  | {
      kind: "graded";
      passed: boolean;
      met: number;
      total: number;
      /** In the challenge's goal order. */
      chips: GoalChip[];
      /** The first failed goal and what to blame for it (failureCause: evidence first, QA). */
      failing: { goalId: string; cause: FailureCause } | null;
    };

/** What the verdict strip shows after a run (design-system §7.3). Pure and deterministic. */
export function verdictView(input: {
  goals: readonly Goal[];
  verdict: Verdict | null;
  cause: FailureCause | null;
  metrics: { availability: number; requestsRejected: number; requestsTimedOut: number };
}): VerdictView {
  const { goals, verdict, cause, metrics } = input;
  if (goals.length === 0 || !verdict) {
    // Without goals, a run went wrong when requests failed or a node went down.
    const bad = metrics.availability < 0.99 || metrics.requestsRejected > 0 || metrics.requestsTimedOut > 0 || cause?.kind === "down";
    return { kind: "neutral", trouble: bad ? cause : null };
  }
  const byId = new Map(verdict.goals.map((g) => [g.id, g]));
  const chips = goals.map((g) => ({ ...g, passed: byId.get(g.id)?.passed ?? false, measured: byId.get(g.id)?.measured ?? null }));
  const met = chips.filter((c) => c.passed).length;
  const first = chips.find((c) => !c.passed);
  const failing = first && cause ? { goalId: first.id, cause } : null;
  return { kind: "graded", passed: verdict.passed, met, total: chips.length, chips, failing };
}
