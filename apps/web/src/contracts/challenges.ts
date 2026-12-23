// Challenge grading, attempts and leaderboard contract (cross-contracts spec §5, §8). Types only.
// Owner: sub-project 5 (grading, pure challenge rules); sub-project 6 (submission, verification).
import type { Graph, Goal, SimInput, Verdict } from "@sd/sim";
import type { Stars } from "./progress";

/** Star rule constants (owner decision A7). Implementations write `{ bonusRatio: 0.8 } satisfies StarRule`. */
export interface StarRule {
  /** ★★★ when passed and `costPerMonth <= bonusRatio × budgetPerMonth`. */
  bonusRatio: 0.8;
}

/** Engine verdict mapped to stars. Pass/fail per goal is always the engine's. */
export interface AttemptGrade {
  /** `verdict.passed`: every goal including the implicit `budget` goal. */
  passed: boolean;
  /** `verdict.score`, 0–100. */
  score: number;
  /** 0 = a goal missed; 1 = goals met, over budget; 2 = passed; 3 = passed at ≤ 80 % of budget. */
  stars: Stars;
  goalsMet: boolean;
  withinBudget: boolean;
  bonus: boolean;
}

/** The submission the browser sends. The server re-simulates; `claimed` is a signal only. */
export interface AttemptSubmission {
  /** The sub-project 5 attempt id (`<createdAt base36>-<8 hex>`); idempotent. */
  id: string;
  challengeId: string;
  modeId: string;
  /** Exactly the graph that ran. Workload, faults, seed, duration and goals come from the server's copy. */
  graph: Graph;
  contentHash: string;
  engineVersion: string;
  hintsUsed: number;
  claimed: { passed: boolean; score: number; stars: Stars; costPerMonth: number };
  createdAt: number;
}

export type AttemptRejectCode =
  | "attempt.overrides"
  | "attempt.locked"
  | "attempt.limits"
  | "attempt.stale"
  | "attempt.invalid"
  | "attempt.unknown-challenge";

export type AttemptStatus = "verified" | "rejected" | "stale";

export interface AttemptRecord {
  id: string;
  challengeId: string;
  modeId: string;
  status: AttemptStatus;
  rejectCode: AttemptRejectCode | null;
  /** The server's own result; null when rejected before running. */
  verified: { verdict: Verdict; grade: AttemptGrade; costPerMonth: number; p95: number } | null;
  /** Whether the claim matched the server's grade (mismatch is logged, never trusted). */
  claimMatched: boolean | null;
  createdAt: number;
}

export interface AttemptService {
  /** Queued (not sent) while signed out or offline; flushed on the next sync. */
  submit(a: AttemptSubmission): Promise<AttemptRecord | { queued: true }>;
  history(challengeId: string, modeId?: string): Promise<AttemptRecord[]>;
}

/** Pure, server-safe challenge rules (sub-project 5 implements; sub-project 6's verifier consumes). */
export interface ChallengeRules {
  /** From the server's content copy; null for an unknown or unplayable challenge. Never returns solutions. */
  get(challengeId: string): { contentHash: string; modes: string[]; lockedNodes: string[] } | null;
  /** The canonical input for a mode: the challenge's workload, faults, seed, duration and calibration, plus `graph`. */
  buildChallengeInput(challengeId: string, modeId: string, graph: Graph): SimInput | null;
  /** The mode's goals including the implicit `budget` goal. */
  challengeGoals(challengeId: string, modeId: string): Goal[] | null;
  /** Locked nodes present and unchanged, limits respected, no calibration or per-node override. */
  officialGraph(challengeId: string, modeId: string, graph: Graph): AttemptRejectCode | null;
}

export type LeaderboardBoard = { kind: "mode"; challengeId: string; modeId: string } | { kind: "global" };

export interface LeaderboardRow {
  rank: number;
  /** Pseudonymous handle (owner decision A5); never a real name or email. */
  handle: string;
  costPerMonth: number;
  p95: number;
  stars: Stars;
  achievedAt: number;
  isMe: boolean;
}

export interface LeaderboardClient {
  submit(s: AttemptSubmission): Promise<AttemptRecord | { queued: true }>;
  top(board: LeaderboardBoard, limit: number): Promise<{ rows: LeaderboardRow[]; me: LeaderboardRow | null }>;
}
