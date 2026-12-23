// Engine capability contract with sim engine 1b (cross-contracts spec §9). Types only.
// Owner: engine (1b). Consumers read capabilities; none hard-codes kinds, faults or metrics.
import type { Capabilities, FaultKind, Metrics } from "@sd/sim";
import type { EngineNeeds } from "@sd/content";

/** Fault kinds 1b adds beyond engine spec §4.1 (owner decision A11). */
export type FaultKind1b = "zone-down" | "region-down" | "deploy" | "bad-deploy";

/** Every fault kind the v1 engine knows once 1b lands. */
export type AnyFaultKind = FaultKind | FaultKind1b;

/** Metric keys 1b adds; `null` when the design does not use the feature (1b R4). */
export type MetricKey1b = "lostSessions" | "requestsThrottled" | "retriesSent" | "cacheHitRatio" | "cdnHitRatio" | "peakInstances";

/** Every metric key a goal may name. A goal on a `null` metric fails with `measured: null`. */
export type AnyMetricKey = keyof Metrics | MetricKey1b;

/** Component kinds 1b adds (owner decision A10 includes `third-party`). */
export type ComponentKind1b = "api-gateway" | "worker" | "redis" | "memcached" | "kv-store" | "queue" | "cdn" | "object-storage" | "third-party";

/** `capabilities()` before and after 1b: the two new lists are optional until 1b merges. */
export type EngineCapabilities = Capabilities & { dynamic?: string[]; behaviors?: string[] };

/** One unmet engine need, as shown on a blocked lesson or challenge. */
export type MissingNeed =
  | { kind: "component"; name: string }
  | { kind: "fault"; name: AnyFaultKind | string }
  | { kind: "metric"; name: string }
  | { kind: "dynamic"; name: string }
  | { kind: "behavior"; name: string };

/** Runtime readiness: build-time curriculum value, re-checked against the live engine. */
export type LiveReadiness = "planned" | "not-needed" | "ready" | "blocked";

/** Pure check every module uses (implemented once, in `src/learn/readiness.ts`). */
export type ReadinessCheck = (needs: EngineNeeds, caps: EngineCapabilities, componentKinds: readonly string[]) => MissingNeed[];

/**
 * Version rule: any change that alters a `SimResult` for some input bumps `engineVersion()`.
 * Server verification and `leaderboard:reverify` key on it.
 */
export interface EngineVersionRule {
  source: "engineVersion()";
  bumpsOn: "result-change";
}
