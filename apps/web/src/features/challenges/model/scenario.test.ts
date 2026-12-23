import { describe, expect, it } from "vitest";
import { loadChallenge } from "@/content/load";
import { designFromChallenge } from "@/lab/model/from-challenge";
import { buildSimInput } from "@/lab/model/sim-input";
import { normalizeStart, scenarioFor, type RawStart } from "./scenario";
import type { PublicMode } from "../types";

describe("scenario", () => {
  it("matches the Lab's designFromChallenge for every authored challenge and mode", async () => {
    for (const id of ["c-l0-first-launch", "c-l0-size-from-estimate", "c-l0-exit-coffee-shop"]) {
      const c = (await loadChallenge(id))!;
      const start = normalizeStart(c.start as unknown as RawStart);
      for (const m of c.modes as unknown as PublicMode[]) {
        const lab = buildSimInput(designFromChallenge(c, m.id)!);
        const s = scenarioFor(start, { ...m, faults: m.faults ?? [], workloadOverride: m.workloadOverride ?? {} });
        expect({ workload: s.workload, faults: s.faults, durationMs: s.durationMs, seed: s.seed, calibration: s.calibration }).toEqual({
          workload: lab.workload,
          faults: lab.faults,
          durationMs: lab.durationMs,
          seed: lab.seed,
          calibration: lab.calibration ?? {},
        });
        expect(start.graph.nodes.map((n) => n.id)).toEqual(lab.graph.nodes.map((n) => n.id));
      }
    }
  });

  it("removes a key on null and keeps a null surge", () => {
    const start = normalizeStart({ graph: { nodes: [], edges: [] }, workload: { baseRps: 100, surge: { factor: 2, atMs: 0, durationMs: 1 } } });
    const s = scenarioFor(start, { id: "m", budgetPerMonth: 1, faults: [], workloadOverride: { baseRps: 900, surge: null, __proto__: { x: 1 } } });
    expect(s.workload.baseRps).toBe(900);
    expect(s.workload.surge).toBeNull();
  });
});
