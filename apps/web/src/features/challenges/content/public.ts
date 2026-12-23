// Server-only: reads content/ from disk. Builds what the browser may see from an allow-list
// (plan R16), so the reference and naive designs never leave the server.
import type { Challenge, CurriculumChallenge, CurriculumLevel } from "@sd/content";
import type { Fault, Goal } from "@sd/sim";
import { createHash } from "node:crypto";
import fs from "node:fs/promises";
import path from "node:path";
import { CONTENT_DIR, challengeFolders, loadCurriculum } from "@/content/load";
import type { LevelId } from "@/contracts";
import { normalizeStart, type RawStart } from "../model/scenario";
import type { PublicChallenge, PublicChallengeStub, PublicMode } from "../types";
import { parseChallengeProse } from "./prose";

const CHALLENGE_ID = /^c-[a-z0-9-]+$/;

/** First 12 hex of sha256 over the raw challenge.json bytes (plan R15). */
export function contentHash(bytes: Uint8Array): string {
  return createHash("sha256").update(bytes).digest("hex").slice(0, 12);
}

/** challenge id -> its exit mode, for every level whose exit check names a challenge. */
export function exitModes(levels: readonly CurriculumLevel[]): Map<string, string> {
  const out = new Map<string, string>();
  for (const l of levels) {
    const e = l.exitCheck as { challenge?: string; mode?: string } | null | undefined;
    if (e?.challenge && e.mode) out.set(e.challenge, e.mode);
  }
  return out;
}

const goalsOf = (goals: readonly Goal[]): Goal[] => goals.map((g) => ({ id: g.id, metric: g.metric, op: g.op, value: g.value }));
const faultsOf = (faults: readonly Fault[] | undefined): Fault[] => (faults ?? []).map((f) => ({ kind: f.kind, target: f.target ?? null, atMs: f.atMs }));

function toPublic(c: Challenge, bytes: Uint8Array, md: string, lang: "vi" | "en", exit: string | undefined): PublicChallenge {
  const prose = parseChallengeProse(md, lang);
  const limits = c.limits as unknown as { maxNodes?: number; maxInstances?: number; allowedKinds?: string[] };
  const byId = new Map(prose.hints.map((h) => [h.id, h]));
  const modes: PublicMode[] = (c.modes as unknown as { id: string; budgetPerMonth: number; faults?: Fault[]; workloadOverride?: Record<string, unknown> | null }[]).map((m) => ({
    id: m.id,
    budgetPerMonth: m.budgetPerMonth,
    faults: faultsOf(m.faults),
    workloadOverride: { ...(m.workloadOverride ?? {}) },
  }));
  return {
    kind: "challenge",
    id: c.id,
    level: c.level as LevelId,
    status: c.status,
    title: prose.title || c.id,
    scenario: prose.scenario,
    outcome: prose.outcome,
    // In the order challenge.json lists them; a hint missing from the prose is skipped.
    hints: c.hints.flatMap((id) => (byId.has(id) ? [byId.get(id)!] : [])),
    prerequisites: [...c.prerequisites],
    lockedNodes: [...c.lockedNodes],
    limits: { maxNodes: limits.maxNodes ?? null, maxInstances: limits.maxInstances ?? null, allowedKinds: limits.allowedKinds ? [...limits.allowedKinds] : null },
    goals: goalsOf(c.goals),
    modes,
    start: normalizeStart(c.start as unknown as RawStart),
    contentHash: contentHash(bytes),
    exit: exit ? { mode: exit } : null,
  };
}

function toStub(c: CurriculumChallenge, level: LevelId, lang: "vi" | "en", exit: string | undefined): PublicChallengeStub {
  return {
    kind: "stub",
    id: c.id,
    level,
    status: c.status,
    title: lang === "vi" ? c.titleVi : c.titleEn,
    brief: lang === "vi" ? c.briefVi : c.briefEn,
    prerequisites: [...c.prerequisites],
    allowedKinds: [...c.allowedKinds],
    goals: goalsOf(c.goals),
    modes: c.modes.map((m) => ({ id: m.id, budgetPerMonth: m.budgetPerMonth, faults: faultsOf(m.faults) })),
    exit: exit ? { mode: exit } : null,
  };
}

async function readAuthored(id: string, lang: "vi" | "en", exit: string | undefined): Promise<PublicChallenge | null> {
  const dir = path.join(CONTENT_DIR, "challenges", id);
  try {
    const bytes = await fs.readFile(path.join(dir, "challenge.json"));
    const md = await fs.readFile(path.join(dir, `${lang}.md`), "utf8");
    return toPublic(JSON.parse(bytes.toString("utf8")) as Challenge, bytes, md, lang, exit);
  } catch {
    return null;
  }
}

/** An authored challenge, a roadmap stub, or null (unknown id or a path trick). */
export async function loadPublicChallenge(id: string, locale: string): Promise<PublicChallenge | PublicChallengeStub | null> {
  if (!CHALLENGE_ID.test(id)) return null;
  const lang = locale === "vi" ? "vi" : "en";
  const curriculum = await loadCurriculum();
  const exits = exitModes(curriculum.levels);
  const folders = await challengeFolders();
  if (folders.has(id)) return readAuthored(id, lang, exits.get(id));
  for (const l of curriculum.levels) {
    const c = l.challenges.find((x) => x.id === id);
    if (c) return toStub(c, l.id as LevelId, lang, exits.get(id));
  }
  return null;
}

/** Authored challenges whose kinds the engine has, in curriculum order (plan R22). */
export async function loadPlayableChallenges(locale: string): Promise<PublicChallenge[]> {
  const lang = locale === "vi" ? "vi" : "en";
  const curriculum = await loadCurriculum();
  const exits = exitModes(curriculum.levels);
  const folders = await challengeFolders();
  const engineKinds = new Set(curriculum.engine.available.components as string[]);
  const ids = curriculum.levels.flatMap((l) => l.challenges).filter((c) => folders.has(c.id) && c.allowedKinds.length > 0 && c.allowedKinds.every((k) => engineKinds.has(k)));
  const all = await Promise.all(ids.map((c) => readAuthored(c.id, lang, exits.get(c.id))));
  return all.filter((c): c is PublicChallenge => c !== null);
}
