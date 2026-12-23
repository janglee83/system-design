import fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { ChallengeRecord, LessonRecord, ProgressCause, ProgressEvent } from "@/features/account/contracts";
import { learnerState, revealedHints } from "./learner";

let n = 0;
const id = () => `00000000-0000-4000-8000-${String(++n).padStart(12, "0")}`;

function lesson(lessonId: string, over: Partial<LessonRecord> = {}): LessonRecord {
  return {
    lessonId, state: "in-progress", stepIndex: 0, stepsSeen: [], experiment: null, check: null,
    completedWithoutLab: false, startedAt: 1, doneAt: null, updatedAt: 1, ...over,
  };
}
const challenge = (challengeId: string, hints: string[], updatedAt = 1): ChallengeRecord => ({ challengeId, modes: {}, hintsRevealed: hints, updatedAt });
const ev = (cause: ProgressCause, change: ProgressEvent["change"], occurredAt = 1, eid = id()): ProgressEvent => ({ id: eid, v: 1, occurredAt, cause, change });

const check = (answers: Record<string, string | number>, misconceptions: string[] = []) => ({
  attempts: 1, bestCorrect: 1, total: 2, passMark: 2, passedAt: null, misconceptions, lastAnswers: answers,
});
const experiment = (misconceptions: string[]) => ({
  prediction: null, predictionCorrect: null, observedAt: null, runs: 1, matchedChoices: [], misconceptions,
  passedAt: null, passingValues: null, values: {},
});

describe("revealedHints", () => {
  it("is the sorted union of hints for that challenge only", () => {
    const events = [
      ev("hint.revealed", { type: "challenge", record: challenge("c-l0-a", ["h2"]) }),
      ev("hint.revealed", { type: "challenge", record: challenge("c-l0-a", ["h1", "h2"]) }),
      ev("hint.revealed", { type: "challenge", record: challenge("c-l0-b", ["h3"]) }),
    ];
    expect(revealedHints(events, "c-l0-a")).toEqual(["h1", "h2"]);
    expect(revealedHints(events, "c-l0-z")).toEqual([]);
  });
});

describe("learnerState", () => {
  const L = "l0-client-server";

  it("reads the latest step of the subject lesson", () => {
    const events = [
      ev("lesson.step-viewed", { type: "lesson", record: lesson(L, { stepIndex: 1, updatedAt: 10 }) }),
      ev("lesson.step-viewed", { type: "lesson", record: lesson(L, { stepIndex: 3, updatedAt: 30 }) }),
      ev("lesson.step-viewed", { type: "lesson", record: lesson("l0-other", { stepIndex: 7, updatedAt: 99 }) }),
    ];
    expect(learnerState(events, { kind: "lesson", lessonId: L, stepIndex: 0 }).lessonStep).toBe(3);
  });

  it("collects misconceptions from experiments and checks of the subject lesson", () => {
    const events = [
      ev("experiment.ran", { type: "lesson", record: lesson(L, { experiment: experiment(["M2"]) }) }),
      ev("check.submitted", { type: "lesson", record: lesson(L, { check: check({ q1: "a" }, ["M1"]) }) }),
    ];
    expect(learnerState(events, { kind: "lesson", lessonId: L, stepIndex: 0 }).misconceptionsSeen).toEqual(["M1", "M2"]);
  });

  it("gives no quiz answers before a submission", () => {
    const viewed = ev("lesson.step-viewed", { type: "lesson", record: lesson(L, { check: check({ q1: "b" }) }) });
    const s = learnerState([viewed], { kind: "lesson", lessonId: L, stepIndex: 0 });
    expect(s.submittedAnswers).toBeNull();
    const submitted = ev("check.submitted", { type: "lesson", record: lesson(L, { check: check({ q1: "c" }), updatedAt: 5 }) });
    expect(learnerState([viewed, submitted], { kind: "lesson", lessonId: L, stepIndex: 0 }).submittedAnswers).toEqual({ q1: "c" });
  });

  it("gives revealed hints for a challenge subject and nothing lesson-specific", () => {
    const events = [ev("hint.revealed", { type: "challenge", record: challenge("c-l0-a", ["h1"]) })];
    expect(learnerState(events, { kind: "challenge", challengeId: "c-l0-a", modeId: "standard", attemptId: null })).toEqual({
      revealedHints: ["h1"], lessonStep: null, misconceptionsSeen: [], submittedAnswers: null,
    });
    expect(learnerState(events, { kind: "lab" })).toEqual({ revealedHints: [], lessonStep: null, misconceptionsSeen: [], submittedAnswers: null });
  });

  it("does not depend on event order or duplicates", () => {
    const pool = [
      ev("lesson.step-viewed", { type: "lesson", record: lesson(L, { stepIndex: 2, updatedAt: 20 }) }),
      ev("lesson.step-viewed", { type: "lesson", record: lesson(L, { stepIndex: 4, updatedAt: 20 }) }),
      ev("check.submitted", { type: "lesson", record: lesson(L, { check: check({ q1: "a" }, ["M3"]), updatedAt: 8 }) }),
      ev("check.passed", { type: "lesson", record: lesson(L, { check: check({ q1: "b" }), updatedAt: 8 }) }),
      ev("experiment.ran", { type: "lesson", record: lesson(L, { experiment: experiment(["M1"]) }) }),
    ];
    const subject = { kind: "lesson", lessonId: L, stepIndex: 0 } as const;
    const expected = learnerState(pool, subject);
    fc.assert(
      fc.property(fc.shuffledSubarray(pool, { minLength: pool.length }), fc.array(fc.nat({ max: pool.length - 1 }), { maxLength: 6 }), (order, dups) => {
        const withDups = [...order, ...dups.map((i) => pool[i]!)];
        expect(learnerState(withDups, subject)).toEqual(expected);
      }),
      { numRuns: 300 },
    );
  });
});
