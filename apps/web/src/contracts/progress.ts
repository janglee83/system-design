// Cross-sub-project progress contract (docs/superpowers/specs/2026-12-23-cross-contracts.md §3).
// Types only. Owner: sub-project 4 implements the store and the reducer; sub-project 5 writes
// challenge changes; sub-project 6 syncs events. A change here needs a note in the contracts spec.
import type { ConfigValue } from "@sd/sim";

export type ProgressFormatVersion = 1;
export type ProgressEventVersion = 1;

export type LevelId = "L0" | "L1" | "L2" | "L3" | "L4" | "L5" | "L6";
export type LessonState = "not-started" | "in-progress" | "done";
export type Stars = 0 | 1 | 2 | 3;

/** Size and count caps every implementation enforces (parse, store, server). */
export interface ProgressLimits {
  /** Serialized `ProgressEvent` (UTF-8 JSON), checked by the store before append and by the server. */
  eventMaxBytes: 4096;
  /** Events per sync request, both directions. */
  syncBatchMax: 500;
  lessonsMax: 2000;
  challengesMax: 500;
  /** Entries per id list (stepsSeen, matchedChoices, misconceptions, hints) and per value map. */
  listMax: 64;
  stringMax: 200;
}

export interface ExperimentRecord {
  /** Structured prediction before the first run; earliest non-null wins. */
  prediction: { meetsGoals: boolean; at: number } | null;
  /** Whether the Observe run matched the prediction; null before Observe; earliest non-null wins. */
  predictionCorrect: boolean | null;
  observedAt: number | null;
  /** Runs on the device that ran most (max), not a sum. */
  runs: number;
  /** Authored choice ids matched (union, first-hit order of the earlier record). */
  matchedChoices: string[];
  /** Misconception ids surfaced by wrong choices (sorted union). */
  misconceptions: string[];
  passedAt: number | null;
  /** Control values of the first passing run (travels with the earliest passedAt). */
  passingValues: Record<string, ConfigValue> | null;
  /** Last control values (last-writer-wins, §3.4). */
  values: Record<string, ConfigValue>;
}

export interface CheckRecord {
  attempts: number;
  bestCorrect: number;
  total: number;
  passMark: number;
  passedAt: number | null;
  misconceptions: string[];
  /** Last submitted answers (last-writer-wins): question id -> option id or number. */
  lastAnswers: Record<string, string | number>;
}

export interface LessonRecord {
  lessonId: string;
  state: LessonState;
  /** 0-based index of the last step viewed (last-writer-wins). */
  stepIndex: number;
  stepsSeen: number[];
  experiment: ExperimentRecord | null;
  check: CheckRecord | null;
  /** A blocked experiment lesson finished by reading. */
  completedWithoutLab: boolean;
  startedAt: number;
  doneAt: number | null;
  updatedAt: number;
}

/** Best result of one challenge mode. Every field merges monotonically. */
export interface ModeRecord {
  passed: boolean;
  /** Engine verdict score 0–100. */
  bestScore: number;
  /** 3-star scale (owner decision A7); 1 = goals met over budget (not passed). */
  bestStars: Stars;
  firstPassedAt: number | null;
  /** Official graded runs on the device that ran most (max). */
  attempts: number;
}

/** Written by sub-project 5 through `ProgressStore.apply`. Read by 4 (gating, milestones) and 6. */
export interface ChallengeRecord {
  challengeId: string;
  modes: Record<string, ModeRecord>;
  /** Revealed hint ids (`h1`, `h2`, …), sorted union. Pacing state stays local to sub-project 5. */
  hintsRevealed: string[];
  updatedAt: number;
}

export interface LevelReviewRecord {
  levelId: LevelId;
  /** Best score 0..1. */
  bestScore: number;
  attempts: number;
  updatedAt: number;
}

export interface ProgressSnapshot {
  formatVersion: ProgressFormatVersion;
  lessons: Record<string, LessonRecord>;
  challenges: Record<string, ChallengeRecord>;
  levelReviews: Partial<Record<LevelId, LevelReviewRecord>>;
  /** Last lesson touched (last-writer-wins by `at`, ties by lesson id). */
  lastLesson: { lessonId: string; at: number } | null;
}

/** A state delta. Applying it merges with the stored record (§3.4 laws). */
export type ProgressChange =
  | { type: "lesson"; record: LessonRecord }
  | { type: "challenge"; record: ChallengeRecord }
  | { type: "levelReview"; record: LevelReviewRecord }
  | { type: "lastLesson"; lessonId: string; at: number };

export type ProgressChangeType = ProgressChange["type"];

/** Why a change happened. Drives the profile activity feed (catalog `activity.<cause>`). */
export type ProgressCause =
  | "lesson.started"
  | "lesson.step-viewed"
  | "lesson.done"
  | "experiment.predicted"
  | "experiment.ran"
  | "experiment.passed"
  | "check.submitted"
  | "check.passed"
  | "review.submitted"
  | "challenge.attempted"
  | "challenge.passed"
  | "hint.revealed"
  | "import";

/** Which change types each cause may carry (checked by the store and the server). */
export interface CauseChangeMap {
  "lesson.started": "lesson" | "lastLesson";
  "lesson.step-viewed": "lesson" | "lastLesson";
  "lesson.done": "lesson";
  "experiment.predicted": "lesson";
  "experiment.ran": "lesson";
  "experiment.passed": "lesson";
  "check.submitted": "lesson";
  "check.passed": "lesson";
  "review.submitted": "levelReview";
  "challenge.attempted": "challenge";
  "challenge.passed": "challenge";
  "hint.revealed": "challenge";
  import: ProgressChangeType;
}

/** The unit of sync: one applied change, stamped by the local store. Append-only, dedup by `id`. */
export interface ProgressEvent {
  /** Client-generated UUID. Resending is safe. */
  id: string;
  v: ProgressEventVersion;
  /** Client clock, ms since epoch. Only a tie-break hint; merging never depends on clock order. */
  occurredAt: number;
  cause: ProgressCause;
  change: ProgressChange;
}

export interface ProgressStore {
  readonly backend: "local" | "memory";
  /** Whether writes survive a reload (false for memory, or when IndexedDB is blocked). */
  readonly persistent: boolean;
  /** Never rejects: damaged or missing data gives an empty snapshot. */
  load(): Promise<ProgressSnapshot>;
  /**
   * Merges the change into the snapshot and appends one `ProgressEvent` to the local log.
   * Idempotent on state: applying the same change twice leaves the snapshot unchanged.
   */
  apply(change: ProgressChange, cause: ProgressCause): Promise<ProgressSnapshot>;
  /** Merges a whole snapshot (file import, legacy backfill). Logged as one `import` event per record. */
  merge(snapshot: ProgressSnapshot): Promise<ProgressSnapshot>;
  /** After every change, from this tab, another tab or `ingest`. Returns an unsubscribe function. */
  subscribe(listener: (snapshot: ProgressSnapshot) => void): () => void;
  /** Removes the snapshot and the event log on this browser. */
  reset(): Promise<void>;
}

/** What the sync engine (sub-project 6) needs from the local store (sub-project 4 implements it). */
export interface ProgressSyncPort {
  /** Local events the server has not acknowledged, oldest first, at most `limit`. */
  pending(limit: number): Promise<ProgressEvent[]>;
  /** Marks events as stored on the server. Unknown ids are ignored. */
  acknowledge(ids: readonly string[]): Promise<void>;
  /** Applies remote events (dedup by id), notifies subscribers, returns the new snapshot. */
  ingest(events: readonly ProgressEvent[]): Promise<ProgressSnapshot>;
}

/** Pure, server-safe helpers exported by `apps/web/src/learn/progress/merge.ts` (sub-project 4). */
export interface ProgressReducer {
  emptySnapshot(): ProgressSnapshot;
  applyChange(snapshot: ProgressSnapshot, change: ProgressChange): ProgressSnapshot;
  /** Folds events in any order to the same snapshot; duplicate ids count once. */
  reduceProgress(events: readonly ProgressEvent[]): ProgressSnapshot;
  mergeSnapshot(a: ProgressSnapshot, b: ProgressSnapshot): ProgressSnapshot;
  parseSnapshot(raw: unknown): ProgressSnapshot | null;
  /** Validates one event (shape, caps, cause/change pairing); null when it must be dropped. */
  parseEvent(raw: unknown): ProgressEvent | null;
}

/** Read-only selectors other modules use instead of their own progress copies. */
export interface ProgressSelectors {
  doneLessonIds(s: ProgressSnapshot): string[];
  /** A challenge is passed when its primary mode is (exit mode, else the first mode). */
  challengePassed(s: ProgressSnapshot, challengeId: string, primaryMode: string): boolean;
  bestStars(s: ProgressSnapshot, challengeId: string): Stars;
  reviewMet(s: ProgressSnapshot, levelId: LevelId, minScore: number): boolean;
  /** The record (lesson or challenge) with the greatest `updatedAt`. */
  lastActivity(s: ProgressSnapshot): { kind: "lesson" | "challenge"; id: string; at: number } | null;
}
