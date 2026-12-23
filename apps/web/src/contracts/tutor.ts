// AI tutor contract (cross-contracts spec §7). Types only.
// Owner: sub-project 6 (server, panel, button). Sub-projects 3, 4, 5 place buttons at integration.
import type { Fault, Graph } from "@sd/sim";
import type { ContentLang, ProseText } from "./content";

export type TutorMode = "ask" | "explain" | "chaos";

/** Owner decision A3. Implementations write `{ … } satisfies TutorLimits`. */
export interface TutorLimits {
  model: "claude-sonnet-5-5";
  monthlyCapUsd: 50;
  perUserHourly: 20;
  perUserDaily: 100;
  signedInOnly: true;
  maxQuestionChars: 2000;
  maxHistoryTurns: 10;
  maxDesignNodes: 100;
}

/** Where the learner is. Ids only: the server loads every text itself. */
export type TutorSubject =
  | { kind: "lesson"; lessonId: string; stepIndex: number }
  | { kind: "challenge"; challengeId: string; modeId: string; attemptId: string | null }
  | { kind: "lab" };

/** The only body the browser sends to `/api/tutor/*`. No prompt text, no client verdict. */
export interface TutorRequest {
  mode: TutorMode;
  locale: ContentLang;
  subject: TutorSubject;
  /** The learner's choice in `ask`; always true for `explain` and `chaos`. */
  includeDesign: boolean;
  /** Present only when `includeDesign`. The server re-runs it; it never trusts a result. */
  graph: Graph | null;
  question: string | null;
  history: { role: "learner" | "tutor"; text: string }[];
}

/** Server-side content access (implemented over sub-project 4's parser at integration). */
export interface TutorContentSource {
  lesson(lessonId: string, lang: ContentLang): Promise<ProseText | null>;
  /** Hint keys beyond `revealedHints` are removed. Never includes reference or naive designs. */
  challenge(challengeId: string, lang: ContentLang, revealedHints: readonly string[]): Promise<ProseText | null>;
}

/**
 * Learner state the server reads from the synced progress (never from the request).
 * Quiz answers are included only after the learner has submitted them.
 */
export interface TutorLearnerState {
  revealedHints: string[];
  lessonStep: number | null;
  misconceptionsSeen: string[];
  submittedAnswers: Record<string, string | number> | null;
}

/** What a page places. Renders disabled with a reason when the tutor is off or signed out. */
export interface TutorButtonProps {
  mode: TutorMode;
  subject: TutorSubject;
  /** Read only when the learner allows it, or for explain/chaos. */
  getGraph?: () => Graph;
  /** Chaos result for sub-project 5's mode picker; faults are validated against `capabilities()`. */
  onChaos?: (faults: Fault[]) => void;
}

export type TutorErrorCode =
  | "tutor.sign-in"
  | "tutor.rate-limited"
  | "tutor.resting"
  | "tutor.refused"
  | "tutor.unavailable"
  | "tutor.too-long"
  | "tutor.chaos-empty"
  | "feature.off";
