import type { Fault, Graph, SimInput, Workload } from "@sd/sim";
import { defaultWorkload } from "@/lab/model/design";
import type { PublicMode } from "../types";

type RawNode = { id: string; kind: string; label?: string; replicas?: number; config?: Graph["nodes"][number]["config"] };
type RawEdge = Graph["edges"][number];
export type RawStart = {
  graph: { nodes: RawNode[]; edges: RawEdge[] };
  workload?: Partial<Workload>;
  faults?: Fault[];
  durationMs?: number;
  seed?: number;
  calibration?: SimInput["calibration"];
};

const UNSAFE = new Set(["__proto__", "constructor", "prototype"]);

/** A challenge's start with sim-core's serde defaults (app-lab R24, content ruling R2: seed 1). */
export function normalizeStart(start: RawStart): SimInput {
  const input: SimInput = {
    graph: {
      nodes: start.graph.nodes.map((n) => ({ id: n.id, kind: n.kind, label: n.label ?? "", replicas: n.replicas ?? 1, config: { ...(n.config ?? {}) } })),
      edges: start.graph.edges.map((e) => ({ id: e.id, from: e.from, to: e.to, kind: e.kind })),
    },
    workload: { ...defaultWorkload(), ...start.workload, params: { ...(start.workload?.params ?? {}) } },
    faults: (start.faults ?? []).map((f) => ({ kind: f.kind, target: f.target ?? null, atMs: f.atMs })),
    durationMs: start.durationMs ?? 10_000,
    seed: start.seed ?? 1,
  };
  if (start.calibration && Object.keys(start.calibration).length > 0) input.calibration = { ...start.calibration };
  return input;
}

/** The mode's override over the start workload: shallow merge, `null` removes a key (same rule as designFromChallenge). */
export function applyWorkloadOverride(base: Workload, override: Record<string, unknown>): Workload {
  const w = { ...base, params: { ...base.params } } as unknown as Record<string, unknown>;
  for (const [k, v] of Object.entries(override)) {
    if (UNSAFE.has(k)) continue;
    if (v === null && k !== "surge") delete w[k];
    else w[k] = v;
  }
  return { ...defaultWorkload(), ...(w as unknown as Workload) };
}

/** Everything about a mode's run except the graph: what an official attempt must use. */
export interface Scenario {
  workload: Workload;
  faults: Fault[];
  durationMs: number;
  seed: number;
  calibration: NonNullable<SimInput["calibration"]>;
}

export function scenarioFor(start: SimInput, mode: PublicMode): Scenario {
  return {
    workload: applyWorkloadOverride(start.workload, mode.workloadOverride),
    faults: mode.faults.map((f) => ({ kind: f.kind, target: f.target ?? null, atMs: f.atMs })),
    durationMs: start.durationMs,
    seed: start.seed,
    calibration: { ...(start.calibration ?? {}) },
  };
}
