"use client";
import { useReactFlow } from "@xyflow/react";
import { Target } from "lucide-react";
import { useLocale, useTranslations } from "next-intl";
import { useEffect, useRef } from "react";
import { formatMetric } from "../format";
import { useDesign, usePlayback, useRuns, useTrace, useUi } from "../store/LabStores";
import { goalLabel } from "./Verdict";

const OPS = { "<=": "≤", ">=": "≥", "=": "=" } as const;
const KNOWN_MODES = new Set(["standard", "tight-budget", "chaos", "peak"]);

/**
 * A challenge's goals and mode, pinned where the verdict strip goes, before a run and whenever the
 * verdict is closed (QA: the goals were invisible until a run). Presentation only.
 */
export function GoalsStrip() {
  const t = useTranslations();
  const locale = useLocale();
  const challenge = useDesign((s) => s.design.challenge);
  const verdictOpen = useUi((s) => s.verdictOpen);
  const running = useRuns((s) => s.status === "running");
  const playing = usePlayback((x) => x.playing);
  const following = useTrace((x) => x.trace !== null);
  const flow = useReactFlow();
  const goals = challenge?.goals ?? [];
  const show = goals.length > 0 && !verdictOpen && !running && !playing && !following;

  // The first time a challenge mode shows its goals, fit the design below the strip.
  const fitted = useRef<string | null>(null);
  const key = challenge ? `${challenge.id}/${challenge.mode}` : null;
  useEffect(() => {
    if (!show || !key || fitted.current === key) return;
    fitted.current = key;
    const id = requestAnimationFrame(() => void flow.fitView({ duration: 200, maxZoom: 1, padding: { top: "80px", left: "48px", right: "48px", bottom: "48px" } }));
    return () => cancelAnimationFrame(id);
  }, [show, key, flow]);

  if (!show || !challenge) return null;
  const mode = KNOWN_MODES.has(challenge.mode) ? t(`challengeMode.${challenge.mode}`) : challenge.mode;
  return (
    <section
      aria-label={t("goals.label")}
      data-testid="goals-strip"
      className="pointer-events-auto absolute inset-x-4 top-4 z-10 flex items-center gap-3 rounded-lg border border-border bg-surface px-3 py-2 shadow-1"
    >
      <span className="flex shrink-0 items-center gap-1.5 text-body font-semibold">
        <Target size={14} aria-hidden className="text-accent-text" />
        {t("goals.label")}
      </span>
      <span className="shrink-0 text-caption text-text-3">{t("goals.mode", { mode })}</span>
      <ul className="flex min-w-0 flex-wrap gap-1.5">
        {goals.map((g) => (
          <li key={g.id} className="rounded-full bg-surface-2 px-2 py-0.5 text-[12.5px] leading-[18px]">
            {goalLabel(g.metric, t)} {OPS[g.op as keyof typeof OPS] ?? g.op} <span className="num font-semibold">{formatMetric(g.metric, g.value, locale)}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}
