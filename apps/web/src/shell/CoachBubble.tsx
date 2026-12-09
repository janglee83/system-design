"use client";
import { useTranslations } from "next-intl";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Category } from "@/lab/canvas/kinds";
import { PALETTE_SHOW } from "@/lab/palette/Palette";
import { Button } from "@/ui/Button";
import { cn } from "@/ui/cn";
import { placeCoach } from "./coach-place";
import type { OnboardingTask } from "./onboarding-model";

/** "Chỉ cho tôi" steps: which `[data-tour]` target each task spotlights (design-system §10). */
export const COACH_STEPS: Partial<Record<OnboardingTask, { n: number; target: string; open?: Category }>> = {
  addClient: { n: 1, target: "palette" },
  connectWeb: { n: 2, target: "canvas" },
  // The text says "drag PostgreSQL from Dữ liệu": open that group and point at that row (QA).
  addDatabase: { n: 3, target: "palette-kind-postgres", open: "data" },
  firstRun: { n: 4, target: "run" },
};
const ORDER = Object.keys(COACH_STEPS) as OnboardingTask[];

/**
 * One coach step: a spotlight on the target (box-shadow ring plus scrim) and a 320 px card beside it.
 * Esc or Bỏ qua closes it; the caller returns focus.
 */
export function CoachBubble({ task, onClose, onNext }: { task: OnboardingTask; onClose: () => void; onNext: (next: OnboardingTask) => void }) {
  const t = useTranslations("onboarding.coach");
  const step = COACH_STEPS[task]!;
  const [rect, setRect] = useState<DOMRect | null>(null);
  const card = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);

  useLayoutEffect(() => {
    if (step.open) window.dispatchEvent(new CustomEvent(PALETTE_SHOW, { detail: { category: step.open } }));
    // The palette re-renders after the event: look for the target over the next few frames.
    let frame = 0;
    let id = 0;
    const find = () => {
      const el = document.querySelector<HTMLElement>(`[data-tour="${step.target}"]`);
      if (el || frame++ > 10) setRect(el ? el.getBoundingClientRect() : null);
      else id = requestAnimationFrame(find);
    };
    find();
    return () => cancelAnimationFrame(id);
  }, [step.target, step.open]);
  // Placed once the card has its size, so it always fits inside the window (QA: step 4 was clipped).
  useLayoutEffect(() => {
    const c = card.current;
    if (!c) return;
    setPos(placeCoach(rect, { width: c.offsetWidth, height: c.offsetHeight }, { width: window.innerWidth, height: window.innerHeight }));
  }, [rect, task]);
  useEffect(() => {
    card.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose, task]);

  const next = ORDER[ORDER.indexOf(task) + 1];
  return (
    <>
      {rect ? (
        <div
          aria-hidden
          data-testid="coach-spotlight"
          className="pointer-events-none fixed z-40 rounded-lg"
          style={{ left: rect.left, top: rect.top, width: rect.width, height: rect.height, boxShadow: "0 0 0 4px var(--sd-accent-text), 0 0 0 9999px var(--sd-scrim)" }}
        />
      ) : null}
      <div
        ref={card}
        role="dialog"
        aria-label={t("step", { n: step.n })}
        tabIndex={-1}
        className="fixed z-50 w-[320px] rounded-lg border border-border bg-surface p-4 shadow-3 outline-none"
        style={pos ?? { left: 16, top: 80, visibility: "hidden" }}
      >
        <p className="num text-caption text-accent-text">{t("step", { n: step.n })}</p>
        <p className="mt-1 text-heading">{t(`${task}.title`)}</p>
        <p className="mt-1 text-body text-text-2">{t(`${task}.text`)}</p>
        <div className="mt-3 flex items-center gap-2">
          <span aria-hidden className="flex gap-1">
            {ORDER.map((x) => (
              <span key={x} className={cn("size-1.5 rounded-full", x === task ? "bg-accent-text" : "bg-surface-3")} />
            ))}
          </span>
          <Button size="sm" variant="ghost" className="ml-auto" onClick={onClose}>
            {t("skip")}
          </Button>
          <Button size="sm" variant="primary" onClick={() => (next ? onNext(next) : onClose())}>
            {next ? t("next") : t("done")}
          </Button>
        </div>
      </div>
    </>
  );
}
