"use client";
import { validateDesign } from "../model/design-file";
import { useEffect } from "react";
import type { Design } from "../model/design";
import type { DesignStore } from "../store/design-store";
import type { DocStore } from "../store/doc-store";
import { useDesignApi, useDocApi } from "../store/LabStores";
import { getKv, setKv } from "./db";

export const AUTOSAVE_MS = 1000;
export interface Draft {
  design: Design;
  savedId: string | null;
  at: number;
}

/** Where a draft written while the page is going away is kept until IndexedDB has it (QA). */
export const PENDING_DRAFT_KEY = "sd-draft-pending";

/**
 * Writes the draft now (after a save, or before the locale changes, R33). Storage errors are ignored.
 * `sync` also keeps it in localStorage at once: IndexedDB work started while the page unloads can be
 * dropped, so a reload right after an edit would lose it (QA).
 */
export function flushDraft(design: DesignStore, doc: DocStore, { sync = false }: { sync?: boolean } = {}): Promise<void> {
  const draft: Draft = { design: design.getState().design, savedId: doc.getState().savedId, at: Date.now() };
  if (sync) {
    try {
      window.localStorage.setItem(PENDING_DRAFT_KEY, JSON.stringify(draft));
    } catch {
      // storage blocked or full: IndexedDB below is the only copy
    }
  }
  return setKv("draft", draft)
    .then(() => {
      try {
        const pending = window.localStorage.getItem(PENDING_DRAFT_KEY);
        if (pending && (JSON.parse(pending) as { at?: number }).at! <= draft.at) window.localStorage.removeItem(PENDING_DRAFT_KEY);
      } catch {
        // nothing to clean up
      }
    })
    .catch(() => {});
}

/** 1 s after the last change, keeps the design as the draft (R22); any change makes the doc dirty. */
export function useAutosave(): void {
  const design = useDesignApi();
  const doc = useDocApi();
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const unsub = design.subscribe((s, prev) => {
      if (s.design === prev.design) return;
      doc.getState().markDirty();
      clearTimeout(timer);
      timer = setTimeout(() => {
        timer = undefined;
        void flushDraft(design, doc);
      }, AUTOSAVE_MS);
    });
    // A language switch (R33) writes a pending draft before the Lab remounts.
    const flushPending = (sync: boolean): void => {
      if (timer === undefined) return;
      clearTimeout(timer);
      timer = undefined;
      void flushDraft(design, doc, { sync });
    };
    const onLocale = () => flushPending(false);
    // Reloading, closing or hiding the tab: written synchronously as well (QA: edits in the last second were lost).
    const onLeave = () => flushPending(true);
    window.addEventListener("sd:before-locale-change", onLocale);
    const onHidden = () => {
      if (document.visibilityState === "hidden") onLeave();
    };
    window.addEventListener("pagehide", onLeave);
    document.addEventListener("visibilitychange", onHidden);
    return () => {
      window.removeEventListener("sd:before-locale-change", onLocale);
      window.removeEventListener("pagehide", onLeave);
      document.removeEventListener("visibilitychange", onHidden);
      // Leaving the Lab writes a pending draft now instead of dropping it.
      if (timer !== undefined) void flushDraft(design, doc);
      clearTimeout(timer);
      unsub();
    };
  }, [design, doc]);
}

/** The draft, if it is a valid design; a damaged one is ignored so the Lab still opens (review). */
export const loadDraft = (): Promise<Draft | undefined> =>
  getKv<Partial<Draft>>("draft")
    .catch(() => undefined)
    .then((stored) => {
      // A draft kept while the page went away wins when it is newer (QA).
      let pending: Partial<Draft> | undefined;
      try {
        const raw = window.localStorage.getItem(PENDING_DRAFT_KEY);
        pending = raw ? (JSON.parse(raw) as Partial<Draft>) : undefined;
      } catch {
        pending = undefined;
      }
      const valid = [toDraft(pending), toDraft(stored)].filter((d): d is Draft => d !== undefined);
      return valid.sort((a, b) => b.at - a.at)[0];
    });

function toDraft(d: Partial<Draft> | undefined): Draft | undefined {
  const design = d && typeof d === "object" ? validateDesign(d.design) : null;
  if (!d || !design) return undefined;
  return { design, savedId: typeof d.savedId === "string" ? d.savedId : null, at: typeof d.at === "number" ? d.at : 0 };
}
