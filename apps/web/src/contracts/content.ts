// Content rendering contract (cross-contracts spec §4). Types only.
// Owner: sub-project 4 (`src/learn/content/{prose,markdown}.ts`) is the one prose parser and
// renderer for lessons, concepts and challenges. Sub-project 5 keeps its own small parser until
// INT-C-6; sub-project 6 and 7 read the plain-text projection.
import type { Status } from "@sd/content";

export type ContentLang = "vi" | "en";

/** Lesson section roles (content spec §5). */
export type LessonSectionRole =
  | "outcome"
  | "picture"
  | "terms"
  | "misconceptions"
  | "experiment"
  | "questions"
  | "feedback"
  | "takeaways";

/** Challenge section roles (content spec §5: Bối cảnh/Scenario, Mục tiêu/Outcome, Gợi ý/Hints). */
export type ChallengeSectionRole = "scenario" | "outcome" | "hints";

/** Concept detail roles (lessons spec §7.3). */
export type ConceptSectionRole = "how-it-works" | "key-points" | "tradeoffs";

export type SectionRole = LessonSectionRole | ChallengeSectionRole | ConceptSectionRole | "free";

export type ProseDocKind = "lesson" | "challenge" | "concept";

/** The heading table: exact `##` text per language and role. One constant, shared by parser and lint. */
export type HeadingTable = {
  lesson: Record<ContentLang, Record<LessonSectionRole, string>>;
  challenge: Record<ContentLang, Record<ChallengeSectionRole, string>>;
  concept: Record<ContentLang, Record<ConceptSectionRole, string>>;
};

/** Keys of `- **KEY**: …` items. Feedback-section keys are stored as `feedback:<key>`. */
export type KeyedItemKey =
  | `M${number}`
  | `q${number}`
  | `q${number}.${string}`
  | "A" | "B" | "C" | "D" | "E" | "F"
  | `h${number}`;
export type StoredKey = KeyedItemKey | `feedback:${KeyedItemKey}`;

/**
 * Plain-text projection of one prose file. Built on the server by sub-project 4's parser
 * (`proseText(prose)`). Used by the tutor context (sub-project 6), search, and AI feedback.
 * Markdown is reduced to text: no markup, no URLs except in `sources`.
 */
export interface ProseText {
  id: string;
  kind: ProseDocKind;
  lang: ContentLang;
  title: string;
  status: Status | null;
  sections: { role: SectionRole; heading: string; text: string }[];
  /** Keyed items' text; hint keys only up to what the caller allows (`TutorContentSource`). */
  keyed: Partial<Record<StoredKey, string>>;
}

/** How the app shows an item's `status` (owner decision A8 + lessons D4). */
export interface StatusPolicy {
  /** Shown in lists and routes. */
  listed: Status[];
  /** Shown with the "Bản nháp" / "Draft" pill. */
  pill: "draft";
}

/** The renderer's guarantees, asserted by sub-project 4's hostile-corpus test. */
export interface RenderGuarantees {
  rendersOn: "server";
  dangerouslySetInnerHTML: never;
  allowedElements: "p" | "strong" | "em" | "code" | "pre" | "ul" | "ol" | "li" | "a" | "table" | "thead" | "tbody" | "tr" | "th" | "td" | "blockquote" | "h3" | "h4" | "br" | "hr" | "del";
  linkProtocols: "http" | "https";
}
