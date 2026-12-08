import type { Goal, Verdict } from "@sd/sim";
import type { FailureCause } from "./failure-cause";

export interface GoalChip extends Goal {
  passed: boolean;
  measured: number | null;
}

export type VerdictView =
  | { kind: "neutral" }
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
}): VerdictView {
  const { goals, verdict, cause } = input;
  if (goals.length === 0 || !verdict) return { kind: "neutral" };
  const byId = new Map(verdict.goals.map((g) => [g.id, g]));
  const chips = goals.map((g) => ({ ...g, passed: byId.get(g.id)?.passed ?? false, measured: byId.get(g.id)?.measured ?? null }));
  const met = chips.filter((c) => c.passed).length;
  const first = chips.find((c) => !c.passed);
  const failing = first && cause ? { goalId: first.id, cause } : null;
  return { kind: "graded", passed: verdict.passed, met, total: chips.length, chips, failing };
}
