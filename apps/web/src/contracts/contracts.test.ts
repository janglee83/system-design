import fs from "node:fs";
import path from "node:path";
import type { Design } from "@/lab/model/design";
import type { Capabilities, Verdict } from "@sd/sim";
import type { LevelId as ContentLevelId, Status } from "@sd/content";
import { describe, expect, expectTypeOf, it } from "vitest";
import type {
  AnyFaultKind,
  AttemptGrade,
  AttemptSubmission,
  CauseChangeMap,
  ChallengeRecord,
  EngineCapabilities,
  KeyedItemKey,
  LabExtensionContribution,
  LabStartQueryKey,
  LabStartResolver,
  LevelId,
  ProgressCause,
  ProgressChange,
  ProgressChangeType,
  ProgressEvent,
  ProgressLimits,
  ProgressSnapshot,
  ProgressStore,
  ProgressSyncPort,
  StarRule,
  Stars,
  TutorLimits,
  TutorRequest,
} from "./index";

// Type-level checks fail `pnpm typecheck`; the runtime tests guard the "types only" rule.

describe("progress contract", () => {
  it("keeps level ids in step with the content format", () => {
    expectTypeOf<LevelId>().toEqualTypeOf<ContentLevelId>();
  });

  it("maps every cause to change types that exist", () => {
    expectTypeOf<keyof CauseChangeMap>().toEqualTypeOf<ProgressCause>();
    expectTypeOf<CauseChangeMap[ProgressCause]>().toExtend<ProgressChangeType>();
  });

  it("wraps exactly one change per event", () => {
    expectTypeOf<ProgressEvent["change"]>().toEqualTypeOf<ProgressChange>();
    expectTypeOf<ProgressEvent["v"]>().toEqualTypeOf<1>();
    const e: ProgressEvent = {
      id: "0190f0c2-0000-7000-8000-000000000000",
      v: 1,
      occurredAt: 1,
      cause: "hint.revealed",
      change: { type: "challenge", record: { challengeId: "c-l0-first-launch", modes: {}, hintsRevealed: ["h1"], updatedAt: 1 } },
    };
    expect(e.change.type).toBe("challenge");
  });

  it("uses the 3-star scale for challenge modes", () => {
    expectTypeOf<ChallengeRecord["modes"][string]["bestStars"]>().toEqualTypeOf<Stars>();
    expectTypeOf<Stars>().toEqualTypeOf<0 | 1 | 2 | 3>();
    // @ts-expect-error the engine's 0-5 stars are never stored
    const bad: Stars = 5;
    void bad;
  });

  it("pins the limits as literal values", () => {
    const limits = { eventMaxBytes: 4096, syncBatchMax: 500, lessonsMax: 2000, challengesMax: 500, listMax: 64, stringMax: 200 } satisfies ProgressLimits;
    expect(limits.eventMaxBytes).toBe(4096);
    // @ts-expect-error a different cap is a contract change
    const other: ProgressLimits["eventMaxBytes"] = 8192;
    void other;
  });

  it("lets one local store serve the UI and the sync engine", () => {
    type LocalStore = ProgressStore & ProgressSyncPort;
    expectTypeOf<LocalStore["apply"]>().parameters.toEqualTypeOf<[ProgressChange, ProgressCause]>();
    expectTypeOf<LocalStore["ingest"]>().returns.toEqualTypeOf<Promise<ProgressSnapshot>>();
    expectTypeOf<ProgressStore["backend"]>().toEqualTypeOf<"local" | "memory">();
  });
});

describe("challenge contract", () => {
  it("derives the grade from the engine verdict fields", () => {
    expectTypeOf<AttemptGrade["passed"]>().toEqualTypeOf<Verdict["passed"]>();
    expectTypeOf<AttemptGrade["score"]>().toEqualTypeOf<Verdict["score"]>();
    expectTypeOf<StarRule["bonusRatio"]>().toEqualTypeOf<0.8>();
  });

  it("never lets a submission choose its scenario", () => {
    expectTypeOf<AttemptSubmission>().not.toHaveProperty("workload");
    expectTypeOf<AttemptSubmission>().not.toHaveProperty("faults");
    expectTypeOf<AttemptSubmission>().not.toHaveProperty("seed");
    expectTypeOf<AttemptSubmission>().not.toHaveProperty("calibration");
  });
});

describe("lab, tutor and engine contracts", () => {
  it("lists every start key once", () => {
    expectTypeOf<LabStartQueryKey>().toEqualTypeOf<"template" | "challenge" | "mode" | "attempt" | "lesson" | "v">();
    expectTypeOf<LabStartResolver>().returns.toEqualTypeOf<Promise<Design | null>>();
    expectTypeOf<LabExtensionContribution["id"]>().toEqualTypeOf<"challenge" | "tutor">();
  });

  it("keeps the tutor request free of prompt text and client results", () => {
    expectTypeOf<TutorRequest>().not.toHaveProperty("system");
    expectTypeOf<TutorRequest>().not.toHaveProperty("verdict");
    expectTypeOf<TutorLimits["model"]>().toEqualTypeOf<"claude-sonnet-5-5">();
    expectTypeOf<TutorLimits["monthlyCapUsd"]>().toEqualTypeOf<50>();
  });

  it("accepts capabilities from before and after 1b", () => {
    expectTypeOf<Capabilities>().toExtend<EngineCapabilities>();
    expectTypeOf<"zone-down">().toExtend<AnyFaultKind>();
    expectTypeOf<"bad-deploy">().toExtend<AnyFaultKind>();
  });

  it("types keyed prose items and statuses", () => {
    expectTypeOf<"M1">().toExtend<KeyedItemKey>();
    expectTypeOf<"q2.b">().toExtend<KeyedItemKey>();
    expectTypeOf<"h3">().toExtend<KeyedItemKey>();
    expectTypeOf<Status>().toEqualTypeOf<"draft" | "review" | "published">();
  });
});

describe("src/contracts holds types only", () => {
  const dir = __dirname;
  const files = fs.readdirSync(dir).filter((f) => f.endsWith(".ts") && !f.endsWith(".test.ts"));

  it("has the expected modules", () => {
    expect(files.sort()).toEqual(["challenges.ts", "content.ts", "engine.ts", "index.ts", "lab.ts", "progress.ts", "tutor.ts"]);
  });

  it.each(files)("%s declares no runtime value and imports only types", (f) => {
    const src = fs.readFileSync(path.join(dir, f), "utf8");
    for (const line of src.split("\n")) {
      if (/^\s*export\s+(const|let|var|function|class|enum|default|async)\b/.test(line)) throw new Error(`${f}: runtime export: ${line}`);
      if (/^\s*import\s+(?!type\b)/.test(line)) throw new Error(`${f}: value import: ${line}`);
      if (/^\s*export\s+\*\s+from/.test(line) || /^\s*export\s+\{/.test(line)) throw new Error(`${f}: value re-export: ${line}`);
    }
  });
});
