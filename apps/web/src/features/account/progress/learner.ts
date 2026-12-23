import type { LessonRecord, ProgressEvent, TutorLearnerState, TutorSubject } from "@/features/account/contracts";

/**
 * Learner state the tutor reads, folded from the user's synced progress events (cross-contracts §7).
 * Pure and server-safe. Every fold is a union or a max over a total order, so event order and
 * duplicates never change the result.
 */

const SUBMITTED = new Set<ProgressEvent["cause"]>(["check.submitted", "check.passed"]);

const sortedUnion = (lists: Iterable<readonly string[]>): string[] => {
  const all = new Set<string>();
  for (const l of lists) for (const x of l) all.add(x);
  return [...all].sort();
};

/** Greater wins: by `updatedAt`, then by event id (a total order, so the result is order-free). */
const later = (a: { at: number; id: string }, b: { at: number; id: string }): boolean => a.at > b.at || (a.at === b.at && a.id > b.id);

/** Revealed hint ids of one challenge: the sorted union over every challenge change. */
export function revealedHints(events: readonly ProgressEvent[], challengeId: string): string[] {
  return sortedUnion(
    events.flatMap((e) => (e.change.type === "challenge" && e.change.record.challengeId === challengeId ? [e.change.record.hintsRevealed] : [])),
  );
}

function lessonEvents(events: readonly ProgressEvent[], lessonId: string): { e: ProgressEvent; r: LessonRecord }[] {
  return events.flatMap((e) => (e.change.type === "lesson" && e.change.record.lessonId === lessonId ? [{ e, r: e.change.record }] : []));
}

export function learnerState(events: readonly ProgressEvent[], subject: TutorSubject): TutorLearnerState {
  if (subject.kind === "challenge") {
    return { revealedHints: revealedHints(events, subject.challengeId), lessonStep: null, misconceptionsSeen: [], submittedAnswers: null };
  }
  if (subject.kind === "lab") return { revealedHints: [], lessonStep: null, misconceptionsSeen: [], submittedAnswers: null };

  const mine = lessonEvents(events, subject.lessonId);
  let step: { at: number; id: string; value: number } | null = null;
  let answers: { at: number; id: string; value: Record<string, string | number> } | null = null;
  for (const { e, r } of mine) {
    const cand = { at: r.updatedAt, id: e.id };
    if (!step || later(cand, step)) step = { ...cand, value: r.stepIndex };
    if (SUBMITTED.has(e.cause) && r.check && (!answers || later(cand, answers))) answers = { ...cand, value: r.check.lastAnswers };
  }
  return {
    revealedHints: [],
    lessonStep: step ? step.value : null,
    misconceptionsSeen: sortedUnion(mine.flatMap(({ r }) => [r.experiment?.misconceptions ?? [], r.check?.misconceptions ?? []])),
    submittedAnswers: answers ? { ...answers.value } : null,
  };
}
