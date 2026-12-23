import type { Prose, Section } from "./prose";

export type StepId = "intro" | "terms" | "misconceptions" | `free-${number}` | "work" | "takeaways";

export interface Step {
  id: StepId;
  /** The first section's heading, so the title is always in the page language. */
  title: string;
  sections: Section[];
  /** The experiment or questions step. */
  interactive: boolean;
}

/**
 * Sections to steps (spec §4.3, plan R6): intro = outcome + picture; terms; misconceptions; each
 * other section before the experiment or questions; the interactive step; takeaways plus every
 * later section except feedback. Feedback is data for the bench and the quiz, never a step.
 */
export function lessonSteps(prose: Prose): Step[] {
  const steps: Step[] = [];
  const intro = prose.sections.filter((s) => s.role === "outcome" || s.role === "picture");
  if (intro.length) steps.push({ id: "intro", title: intro[0]!.heading, sections: intro, interactive: false });
  const workIndex = prose.sections.findIndex((s) => s.role === "experiment" || s.role === "questions");
  let free = 0;
  const tail: Section[] = [];
  prose.sections.forEach((s, i) => {
    if (s.role === "outcome" || s.role === "picture" || s.role === "feedback") return;
    if (s.role === "terms") steps.push({ id: "terms", title: s.heading, sections: [s], interactive: false });
    else if (s.role === "misconceptions") steps.push({ id: "misconceptions", title: s.heading, sections: [s], interactive: false });
    else if (s.role === "experiment" || s.role === "questions") steps.push({ id: "work", title: s.heading, sections: [s], interactive: true });
    else if (s.role === "takeaways") tail.unshift(s);
    else if (workIndex >= 0 && i > workIndex) tail.push(s);
    else steps.push({ id: `free-${++free}`, title: s.heading, sections: [s], interactive: false });
  });
  if (tail.length) {
    const first = tail.find((s) => s.role === "takeaways") ?? tail[0]!;
    steps.push({ id: "takeaways", title: first.heading, sections: tail, interactive: false });
  }
  return steps;
}

/** 1-based `?step=` to a 0-based index, clamped (R6). */
export function stepFromQuery(raw: string | string[] | undefined, count: number): number {
  const n = Number.parseInt(Array.isArray(raw) ? (raw[0] ?? "") : (raw ?? ""), 10);
  if (!Number.isFinite(n) || n < 1) return 0;
  return Math.min(n, count) - 1;
}
