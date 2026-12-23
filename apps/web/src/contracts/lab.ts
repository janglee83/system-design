// Lab extension points (cross-contracts spec §6). Types only.
// Owner: sub-project 5 lands the host in LabApp; sub-project 4 and 6 contribute through it at integration.
import type { ReactNode } from "react";
import type { Design } from "@/lab/model/design";

/** Every query key that starts a Lab session. `dropStartQuery` deletes all of them once applied. */
export type LabStartQueryKey = "template" | "challenge" | "mode" | "attempt" | "lesson" | "v";

/** The page's search params, restricted to the start keys. */
export type LabStartQuery = Partial<Record<LabStartQueryKey, string>>;

/**
 * A server-side start resolver. `lab/page.tsx` tries resolvers in a fixed order
 * (challenge, lesson, template) and uses the first non-null design.
 */
export type LabStartResolver = (query: LabStartQuery, locale: "vi" | "en") => Promise<Design | null>;

/** Ids of the contributors. One contribution per id; a second registration replaces the first. */
export type LabExtensionId = "challenge" | "tutor";

/** One module's additions to the Lab's goals strip and verdict. All fields optional. */
export interface LabExtensionContribution {
  id: LabExtensionId;
  /** Lower first. Challenge = 0, tutor = 10. */
  order: number;
  goalsExtra?: ReactNode;
  /** The verdict's score slot. Only the lowest-order contribution that sets it is shown. */
  verdictScore?: ReactNode;
  verdictTag?: ReactNode;
  /** Rendered in order, before "Chạy lại". */
  verdictActions?: ReactNode;
  /** Wraps the "Hỏng ở đâu?" click. Handlers chain in order; the last `next` shows the callout. */
  onWhy?: (next: () => void) => void;
}

/** What `useLabExtensions()` returns inside LabApp: the contributions sorted by `order`. */
export type LabExtensionList = readonly LabExtensionContribution[];

/** `LabApp`'s additive props. Without them the Lab renders exactly as on release/v1. */
export interface LabAppExtensionProps {
  /** Rendered inside the Lab's store providers; registers contributions through the host. */
  extensions?: ReactNode;
}
