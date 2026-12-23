// Types of the challenges module (spec docs/superpowers/specs/2026-12-21-challenges-design.md §3, §9).
// Cross-module types live in @/contracts; this file holds what only this module needs.
import type { Status } from "@sd/content";
import type { Fault, Goal, Graph, Metrics, SimInput } from "@sd/sim";
import type { AttemptGrade, LevelId, Stars } from "@/contracts";

export type Inline = { type: "text" | "strong" | "code"; value: string };
export type Block = { type: "p"; children: Inline[] } | { type: "ul"; items: Inline[][] };

export interface ChallengeLimits {
  maxNodes: number | null;
  maxInstances: number | null;
  allowedKinds: string[] | null;
}

export interface PublicMode {
  id: string;
  budgetPerMonth: number;
  faults: Fault[];
  /** Shallow merge over the start workload; `null` removes a key (app-lab R24). */
  workloadOverride: Record<string, unknown>;
}

/** What the browser may know about an authored challenge. Never the reference or naive designs. */
export interface PublicChallenge {
  kind: "challenge";
  id: string;
  level: LevelId;
  status: Status;
  title: string;
  scenario: Block[];
  outcome: Block[];
  hints: { id: string; text: Inline[] }[];
  prerequisites: string[];
  lockedNodes: string[];
  limits: ChallengeLimits;
  /** Without the implicit budget goal. */
  goals: Goal[];
  modes: PublicMode[];
  /** Graph and scenario of the start, normalized with the engine's defaults. */
  start: SimInput;
  contentHash: string;
  exit: { mode: string } | null;
}

/** A roadmap entry (no folder yet): read-only preview from curriculum.json. */
export interface PublicChallengeStub {
  kind: "stub";
  id: string;
  level: LevelId;
  status: Status | null;
  title: string;
  brief: string | null;
  prerequisites: string[];
  allowedKinds: string[];
  goals: Goal[];
  modes: { id: string; budgetPerMonth: number; faults: Fault[] }[];
  exit: { mode: string } | null;
}

export type AttemptMetrics = Pick<
  Metrics,
  "p50" | "p95" | "p99" | "availability" | "throughputRps" | "costPerMonth" | "requestsRejected" | "requestsTimedOut"
>;

export interface DiagnosisAnswer {
  pickedNode: string;
  answerNode: string;
  pickedEvidence: string;
  evidenceCorrect: boolean;
  nodeCorrect: boolean;
}

export interface Attempt {
  /** `<createdAt base36>-<8 hex>` (plan R19). */
  id: string;
  challengeId: string;
  mode: string;
  createdAt: number;
  contentHash: string;
  engineVersion: string;
  /** Exactly the graph that ran. */
  graph: Graph;
  metrics: AttemptMetrics;
  goals: { id: string; passed: boolean; measured: number | null }[];
  grade: AttemptGrade;
  hintsUsed: number;
  diagnosis: DiagnosisAnswer | null;
}

export interface AttemptBrief {
  attemptId: string;
  passed: boolean;
  stars: Stars;
  score: number;
  costPerMonth: number;
  createdAt: number;
}

export interface ChallengeSummary {
  challengeId: string;
  /** The primary mode passed (plan R7). */
  passed: boolean;
  bestStars: Stars;
  modes: Record<string, { best: AttemptBrief; attempts: number }>;
  lastAttemptAt: number;
}

/** Local hint pacing (plan R3). Revealed ids also go to the shared progress store. */
export interface HintLog {
  revealed: { id: string; at: number; runsBefore: number }[];
  runsSinceLast: number;
}

/** Full attempts with graphs: this module's own store (spec §9). Accounts carry them via AttemptService. */
export interface ChallengeAttemptStore {
  /** Whether writes survive a reload. */
  readonly persistent: boolean;
  /** Adds or replaces (same id) an attempt, then prunes per challenge and mode. */
  addAttempt(a: Attempt): Promise<void>;
  /** Newest first. */
  listAttempts(challengeId: string, mode?: string): Promise<Attempt[]>;
  getAttempt(id: string): Promise<Attempt | null>;
  resetAttempts(challengeId: string, mode?: string): Promise<void>;
  /** One per challenge with attempts. */
  summaries(): Promise<ChallengeSummary[]>;
  hints(challengeId: string): Promise<HintLog>;
  /** Every challenge id with a hint log. */
  hintChallengeIds(): Promise<string[]>;
  revealHint(challengeId: string, hintId: string, at: number): Promise<HintLog>;
  /** Counts one graded run for hint pacing. */
  countRun(challengeId: string): Promise<HintLog>;
  resetHints(challengeId: string): Promise<void>;
  /** After any write, also from other tabs. Returns the unsubscribe function. */
  subscribe(listener: () => void): () => void;
}
