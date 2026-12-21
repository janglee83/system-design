# Sim Engine 1b (Remaining Components, Faults, Dynamics, Behaviors, L0–L1 Gaps) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish the v1 engine of spec §6.2–6.4: the remaining 8 components, the remaining 10 fault kinds, the four dynamic features, the three behaviors, and the 13 engine gaps the L0–L1 curriculum waits for, with the per-component `step()` hook that plan 1a deferred. Every new feature is off or absent by default, so every existing golden, parity and content result stays byte-identical.

**Architecture:** Same fixed-tick fluid model as 1a (`crates/sim-core/src/engine.rs`). 1b adds (a) a third request class (`static`), (b) a per-kind `step()` hook and a staged routing plan per role (cache → db → storage → http → msg), (c) per-node dynamic state (autoscaler, circuit breaker, slow pool, deploy state, zones) and (d) client-side retries. Faults stay in `faults.rs`; which kinds a fault may hit comes from `ComponentMeta.faults`, so the app and the content tooling never hard-code targets.

**Tech Stack:** unchanged from plan 1a (Rust 1.85.1 in the dev container, libm, ts-rs, insta, proptest, wasm-bindgen 0.2.100, Node 24, pnpm 10, vitest, Playwright).

**Spec:** `docs/superpowers/specs/2026-10-18-sim-engine-design.md` (§4.1 faults, §6.2–6.7, §7, §9, §10).

**Inputs:** plan 1a lines 13–19 (what 1b owes), `content/levels.json` (`engine.planned`, `engineGaps`), `docs/feature-parity.md` (rows marked 1b), `docs/perf/lab.md`.

## Global Constraints

Everything in plan 1a's Global Constraints still applies (dev container only, `./dev <cmd>`; `sim-core` pure, `#![forbid(unsafe_code)]`; libm for all transcendental math; no `HashMap`/`HashSet`; one seeded PCG32 per stream; byte-identical native vs wasm; world parameters only from `Calibration` or node config; codes, never prose). In addition:

- **Default-off.** A graph that uses only 1a kinds and 1a config produces the same `SimResult` bytes as on `main` (`7e0518e`). The only allowed difference is new `null` keys in `Metrics` (ruling R4). Every task runs the guard in Task 1 (`scripts/check-legacy-results.sh`).
- **Parity** (`fixtures/parity`) passes with default calibration after every task; no tolerance is changed.
- **No goldens or snapshots are loosened.** Existing insta snapshots may only gain `null` keys (R4); a value change is a bug.
- **Every new calibration field** is in `Calibration`, `CalibrationOverrides`, `resolve`, `invalid_overrides` (positive / non-negative / open-unit class), `capabilities::CALIBRATION_FIELDS`, the web catalogs (`calibration.<key>`), `apps/web/src/lab/model/calibration-meta.ts` and the design-file schema key list; `calibration_fields_are_every_override_key` and the TS capabilities test enforce it.
- **Every new config field** is a `ConfigField` with range/options/integer, so validation (`config.invalid`) and the inspector pick it up with no UI code.
- **Every new event code, metric, fault kind, trace action and role** gets `vi` and `en` catalog keys (the web completeness test forces it) and is listed in `apps/web/src/i18n/engine-codes.ts`.
- **Performance:** criterion 10-node run and `packages/sim/test/budget.test.ts` (< 50 ms per 10-node, 10 s run through wasm incl. boundary) keep passing; the 30-node Lab run budget in `docs/perf/lab.md` (< 50 ms median) is re-measured in Task 30.
- **Commits:** one per task, message given in the task; no attribution trailers (owner instruction for this branch, overrides plan 1a's trailer rule). Push after each task, after a secret scan (`git diff origin/feat/sim-engine-1b..HEAD | grep -nEi '(api[_-]?key|secret|token|password|BEGIN [A-Z ]*PRIVATE)'` must be empty, `fixtures/parity/raw/` must stay untracked).
- **Branch scope (owner rule, 2026-12-21):** this branch is engine-focused. It changes `crates/sim-core`, `crates/sim-wasm`, `crates/sim-cli`, `packages/sim`, `fixtures/golden`, and only the minimal additive web pieces the engine contract forces (catalog keys, the `engine-codes.ts` lists, calibration key lists, node-art manifest statuses, deriving fault targets and default edge kinds from metadata). It does not edit lessons, challenges, accounts or content-workflow code; what those modules need from 1b is listed in "Integration tasks".

## Review Focus

1. Legacy byte-identity: any arithmetic reordering in the refactor (Task 2–3) changes bits. The guard in Task 1 diffs full `SimResult` JSON for every golden and parity input against `main`.
2. Flow conservation with retries, queues and circuit breakers: `requestsOk + rejected + timedOut + unreachable == requestsTotal` (original requests, retries excluded) for every golden and in proptest.
3. Async decoupling: a queue answers its publisher when the message is accepted; worker or downstream failures never lower the publisher's availability, only `lostMessages`/`peakQueueDepth`.
4. Autoscaling never exceeds `maxReplicas`, never goes below `replicas`, never launches during cooldown, and charges cost for the time-averaged instance count only on autoscaled nodes.
5. A fault whose kind cannot hit the target's kind (per `ComponentMeta.faults`) is ignored with `fault.no-target`; no new code path panics on `0` instances, `0` capacity or an empty stage.

## Rulings

| # | Ruling | Changes behaviour? |
|---|---|---|
| R1 | **Step hook (1a deviation 2).** `ComponentModel` gains `fn step(&self, st: &mut NodeState, ctx: &StepCtx)` with a default `serve_queue` (the 1a queue logic, moved verbatim) and `fn routing(&self) -> Routing` (`Split`, `Stages`, `Terminal`, `Cache`, `Queue`, `Edge`). Kinds with special serving (cache, queue, cdn, third-party) override `step`. Fault application stays a table in `faults.rs` (not `on_fault`): a fault needs engine-wide state (rng, events, failover clock) that a per-component hook would have to borrow anyway. | No |
| R2 | **Web Worker smoke test (1a deviation 3) is already done** by sub-project 3: `apps/web/src/engine/sim.worker.ts` + `client.ts` run `@sd/sim` in a module Web Worker in the Next.js app, and `apps/web/e2e/engine.spec.ts` ("the engine loads in a worker from a hashed wasm asset") plus `e2e/perf.spec.ts` (30-node run in the worker) exercise it in CI. 1b adds no new smoke test; Task 30 re-runs both. | No |
| R3 | **Roles.** `Role` gains `cache`, `queue`, `edge` (cdn), `storage` (object storage), `external` (third party). `api-gateway` is a `balancer`; `worker` is a `service`; `kv-store` is a `database`. The app derives fault targets from `ComponentMeta.faults` and default edge kinds from `ComponentMeta.accepts[0]`, so no role list is hard-coded in the UI. | No |
| R4 | **New metrics are `Option` and `null` when the design does not use the feature.** New keys: `lostSessions`, `requestsThrottled`, `retriesSent`, `cacheHitRatio`, `cdnHitRatio`, `peakInstances`. Existing insta snapshots gain these keys as `null`; Task 1's guard checks that nothing else changed. `capabilities().metrics` lists always-measured and conditionally-measured keys; a conditional key is `null` on a design that does not use it. | Snapshot keys only |
| R5 | **Staged routing for services.** A service's children are grouped by stage, visited in order: `cache` (reads look up; hits stop there), `db` (cache misses and all writes), `storage` (static requests), `http` (every request), `msg` (writes are published). Within a stage, traffic splits evenly as in 1a. A service with children of a single stage behaves exactly as in 1a. Nothing in `fixtures/` or `content/` has a service with children of two edge kinds (checked 2026-12-21), so no existing result changes. | Only for multi-kind children |
| R6 | **Latency stays one mean per class per path per tick** (1a model). A hit/miss or slow/fast mixture shows in the mean, not as a separate tail. When the three class latencies are equal (all 1a graphs) the client books exactly as 1a; otherwise each class is booked separately. A mixture-tail model is a later engine gap (`latency-mixture-tails`, added to "not in this plan"). | No (1a graphs) |
| R7 | **Cache hit ratio** = `(cachedItems / keySpace)^(1 − keySkew)` capped at 1, with `cachedItems = memoryGb × cacheItemsPerGb × (shards up / shards)` for memcached and `memoryGb × cacheItemsPerGb` for redis while any instance is up (redis replicates, memcached shards). `cacheKeySpace` and `cacheKeySkew` are calibration fields (teaching estimates: 10 M keys, 0.8). A down or rejecting cache makes lookups miss and fall through (previous-tick state, one tick lag). | No |
| R8 | **Queue decoupling.** A queue accepts writes (`msg` edges) into a backlog (`maxDepth × instances`, overflow → rejected and `lostMessages`), answers the publisher at enqueue latency, and drains to its consumers at most their total per-tick capacity. Losing the last broker instance loses its backlog (`lostMessages`). | No |
| R9 | **Static requests.** `workload.params.staticShare` (0–1, default absent = 0) makes a share of reads a third class `static`. A CDN serves static hits at the edge with a TTL hit model over a Zipf object population (`staticObjects`, `cdnTtlS`), computed once per run from `baseRps`; misses and dynamic requests go to its origin children. Services send static requests to `object-storage` children when present, else serve them themselves. | No |
| R10 | **Faults without duration stay permanent** (1a). `db-stalled` lasts `dbStallMs` (calibration) and then resumes; `instance-slow` multiplies one instance's service time by `slowInstanceFactor`; `db-overloaded` takes `dbOverloadShare` of the database's capacity for the rest of the run; `third-party-slow` multiplies its latency by `thirdPartySlowFactor`. | No |
| R11 | **`third-party` component (owner input).** `third-party-down`/`-slow` need a target, so 1b adds a minimal `third-party` kind (role `external`, fixed latency, rate limit, price per million calls). This also resolves the L3 gap `third-party-node` earlier than the L2–L6 cut. | New kind |
| R12 | **LB algorithm effect (gap `lb-algorithm-effect`).** `algorithm` options: `round-robin` (1a: equal per child node; inside a node, by instance count), `least-conn` (by up capacity, the fluid limit of joining the shortest queue), `two-choices` (new; half like round robin, half like least-conn). The split only differs when children or instances differ (one slow instance, different sizes). No fixture or lesson sets `least-conn` today. | Only `least-conn` with unequal children |
| R13 | **Retries** live on the client (`retries` 0–5, `retryBackoff` fixed/exponential, `retryBaseMs`). Failed and timed-out attempts are re-sent after the backoff and add load; `requestsTotal` counts original requests; a request is booked once, at its last attempt; attempts still pending when the run ends are booked by their last failure. `retriesSent` counts extra attempts. Jitter stays the L3 gap `retry-jitter`. | No |
| R14 | **Circuit breaker** on services and gateways (`circuitBreaker` toggle). Opens when the downstream failure rate over `cbWindowMs` reaches `cbFailureRate`, fails fast (rejected, no downstream load) for `cbOpenMs`, then half-opens with `cbProbeShare` of traffic. | No |
| R15 | **Rate limiting** on `lb` and `api-gateway` (`rateLimitRpm` per client, 0 = off). Clients are uniform (1b): the throttled share is `max(0, 1 − (rpm/60) / (generatedRps / clients))`; throttled requests are rejected and counted in `requestsThrottled`. Algorithm choice stays the L3 gap `rate-limit-algorithms`. | No |
| R16 | **Autoscaling** on `web-server` and `worker` (`autoscale` toggle, `maxReplicas`, `targetBusy`). Every `autoscaleIntervalMs` the average busy decides; new instances take traffic after `autoscaleWarmupMs` (gap `autoscaling-warmup-delay`); scale-in after `autoscaleCooldownMs` below half the target, never under `replicas`. Autoscaled nodes cost the time-averaged instance count. | No |
| R17 | **Behaviors** attach through node config on `web-server`/`worker`: `idGenerator` (`none`, `uuid`, `snowflake`, `db-sequence`, `timestamp`), `presence` (toggle, `heartbeatMs`, `offlineAfterMs`), `fanout` (`none`, `on-write`, `on-read`). User behavior comes from `workload.params` (`friendsPerUser`, `dropsPerUserPerMin`, `dropMs`, `leavesPerSec`). `timestamp` is an extra option (duplicates when writes share a millisecond) because the spec's three generators never produce duplicates. | No |
| R18 | **New fault kinds** beyond spec §4.1's 14: `zone-down`, `region-down`, `deploy`, `bad-deploy`. `target` of `zone-down`/`region-down` names a zone/region (`a`–`c`, `r1`–`r3`) or is omitted (seeded pick); `deploy`/`bad-deploy` target a service node. The TS `FaultKind` union grows; the app's exhaustive list forces catalog keys. | New kinds |
| R19 | **Session state (gap `session-state-model`).** `web-server.sessionState` `none` (default, 1a) / `local` / `shared`; `lb.sticky` toggle. `lostSessions` counts users whose session was destroyed: local state on a lost instance, local state behind a non-sticky balancer over more than one instance (counted once), or a shared store (redis/kv child) that loses its last instance. `shared` with no store child is the warning `session.no-store`. | No |
| R20 | **Health checks (gaps `health-check-detection-delay`, `fail-open`).** `lb.healthCheckIntervalMs` (0 = instant, the 1a behaviour), `lb.unhealthyThreshold`, `lb.healthCheck` `shallow`/`deep`, `lb.failOpen`. Until detection, the dead instance's share fails as unreachable. Deep checks mark a target unhealthy when its downstream fails; with every target unhealthy, fail-closed is unreachable and fail-open sends anyway. | No |
| R21 | **Zones (gap `zones-and-zone-down-fault`).** Node config `zones` (1–3, default 1; instance i lives in zone i mod zones; one-zone nodes live in `a`), `lb.crossZone` (default on). Cross-zone off scales a target's usable capacity by its worst zone imbalance. | No |
| R22 | **Deployments (gaps `deployment-model`, `connection-draining`).** `web-server.deployStrategy` `rolling` / `canary` / `all-at-once`, `deployBatch`, `autoRollback`; `lb.drainMs` (0 = abrupt). A `deploy`/`bad-deploy` fault starts a deploy; each batch is out for `deployStepMs`; a bad version fails `badDeployErrorRate` of its requests; abrupt removal drops the instance's share of queued and in-flight work (rejected, `instance.dropped-requests`). | No |
| R23 | **Regions (gap `regions-and-geo-routing`, own late phase).** Node config `region` (`r1`–`r3`, default `r1`), calibration `crossRegionMs` added to every edge between regions, client `geoRouting` `none` / `nearest`, fault `region-down`. | No |
| R24 | **Small gaps.** `connection-setup-cost`: client `keepAlive` (default on); off adds `connSetupMs` per request. `postgres-instance-size`: `size` `small`/`medium`/`large`/`xlarge` (default `medium` = 1a numbers) scales qps and price ×0.5/1/2/4. `gateway-path-routing`: a gateway splits across its http children by their `routeShare` (0 = equal). | No |
| R25 | **Content gate in this branch.** `content/curriculum.json` is a generated file that embeds `engine.available`, so it is regenerated (no hand edit) to keep `content curriculum --check` green. Moving `engine.planned` entries and resolved `engineGaps` in `content/levels.json`, and readiness flips, are integration task INT-1b-1 (owner rule: no content edits here). The one content-crate test that pins `config_keys("redis").is_none()` is updated, because the engine now has `redis`. | No |

## File Map

| Path | Change |
|---|---|
| `crates/sim-core/src/types.rs` | `FaultKind` (+4), `RequestClass::Static`, `TraceAction` (+4), `Metrics` (+6 `Option`), `CalibrationOverrides` (+fields) |
| `crates/sim-core/src/calibration.rs` | new fields with rationale; validation classes |
| `crates/sim-core/src/components/mod.rs` | `Role` (+5), `FieldKind::Toggle`, `ComponentMeta.faults`, `Routing`, `step()` hook, registry of 13 kinds |
| `crates/sim-core/src/components/{api_gateway,worker,redis,memcached,kv_store,queue,cdn,object_storage,third_party}.rs` | one file per kind |
| `crates/sim-core/src/engine.rs` | class arrays, staged routing, pools, dynamic state |
| `crates/sim-core/src/dynamics/{autoscale,retries,breaker,ratelimit}.rs` | dynamic features |
| `crates/sim-core/src/behaviors/{id_generator,presence,fanout,sessions}.rs` | behaviors |
| `crates/sim-core/src/topology/{health,zones,deploy,regions}.rs` | L1 gap mechanics |
| `crates/sim-core/src/faults.rs` | all 18 kinds |
| `crates/sim-core/src/capabilities.rs` | `dynamic`, `behaviors` lists; all faults supported |
| `crates/sim-core/src/traces.rs` | staged walk |
| `crates/sim-wasm/src/lib.rs`, `packages/sim/src/types.ts` | `CapabilitiesJs`/`Capabilities` gain `dynamic`, `behaviors` |
| `packages/sim/src/generated/*` | regenerated |
| `fixtures/golden/*.json` | one directional pair or more per feature |
| `scripts/check-legacy-results.sh`, `tools/legacy-results/` | Task 1 guard |
| `apps/web/messages/{vi,en}.json`, `apps/web/src/i18n/engine-codes.ts`, `apps/web/src/lab/model/{calibration-meta,design-file,faults,edge-kind}.ts`, `docs/design/assets/nodes/manifest.json` (+ its app copy) | minimal additive web changes |
| `content/curriculum.json` | regenerated only (R25) |

---

## Phase A — Plan

### Task 0: This plan

- [ ] Write this file, commit `docs: sim engine plan 1b`, push.

## Phase 1 — Core refactor (no behaviour change)

### Task 1: Legacy byte-identity guard

**Files:** Create `tools/legacy-results/inputs/` (every golden and parity input, plus the 5-node and 30-node e2e designs converted to `SimInput`), `tools/legacy-results/expected/*.json` (full `SimResult` from `main`), `scripts/check-legacy-results.sh`.

- [ ] Step 1: Generate expected results on `main`'s engine: `./dev cargo run -q -p sim-cli -- run <input>` for each input → `expected/<id>.json`.
- [ ] Step 2: Script re-runs every input and diffs with `jq -S`, ignoring only `metrics` keys that are `null` in the new output and absent in the old (R4).
- [ ] Step 3: `./dev sh scripts/check-legacy-results.sh` passes; add it to `test:rust` in `package.json`.
- Done when: the script passes on the unchanged engine and fails when one constant is changed (tried, then reverted).
- Commit: `test(engine): legacy byte-identity guard for 1a designs`

### Task 2: Three request classes

**Files:** `types.rs` (`RequestClass::Static`), `engine.rs` (per-class arrays `[f64; 3]` for `in`, `served`, `fail_down`, `fail_reject`, `ok`, `okd`, `path_lat`), `traces.rs`.

- [ ] Test: `static_share_zero_is_the_1a_model` (property: random 1a web tiers, `staticShare` absent, same result as before the change, via the Task 1 guard); unit test that `served_write` is still the remainder.
- [ ] Implement with the same operation order per class; booking takes the single 1a path when the three class latencies are bitwise equal (R6).
- Done when: `cargo test -p sim-core`, parity and the guard pass.
- Commit: `refactor(engine): per-class flows with a static class (no behaviour change)`

### Task 3: Step hook, routing plan, roles, metadata

**Files:** `components/mod.rs`, `engine.rs`, `types.rs`, `validate.rs`.

- [ ] Tests: registry kinds unchanged; `serve_queue` default reproduces 1a; a service with one stage equals 1a; `ComponentMeta.faults` lists `instance-down` for `web-server`, `db-primary-down` for `postgres`, `lb-node-down` for `lb`; `FieldKind::Toggle` accepts bools only.
- [ ] Implement `step()`, `routing()`, `Role` (+5), `FieldKind::Toggle`, `ComponentMeta.faults`; fault target selection uses `meta.faults` (R1, R3).
- Done when: all tests, parity, guard pass; generated TS types regenerated.
- Commit: `refactor(engine): per-component step hook and staged routing (spec 6.2)`

### Task 4: Capabilities and metrics plumbing

**Files:** `capabilities.rs`, `types.rs`, `grade.rs`, `sim-wasm`, `packages/sim/src/types.ts`, `packages/sim/test/capabilities.test.ts`.

- [ ] Tests: `capabilities().dynamic`/`.behaviors` exist (empty until their tasks); the six new metric keys are `null` on a 1a design; snapshots gain only null keys.
- Commit: `feat(engine): capabilities list dynamic features and behaviors; optional metrics`

## Phase 2 — Components

Each component task: one file in `components/`, a registry line, calibration fields, faults it can take, unit tests in the file, golden fixtures, regenerated TS types, catalog keys (`component.*`, `componentDescription.*` already exist for all 9 kinds; new `configField.*`, `configOption.*`, `calibration.*`, event codes).

### Task 5: `redis` and `memcached` + `cache-down`
- Config: `memoryGb` (1–256, default 4). Calibration: `cacheOpsPerInstance` 100 000, `cacheServiceMs` 0.5, `cacheItemsPerGb` 1 000 000, `cacheKeySpace` 10 000 000, `cacheKeySkew` 0.8 (open unit), `cacheCostPerGb` 6.
- Hit model R7; `cacheOps`, `cacheHitRatio`.
- Goldens: `cache-cuts-db-load-{without,with}` (read-heavy; with redis `peakDbConnections` and p50 lower), `cache-down-{redis-single,redis-replica,memcached-shards}` (single redis: db load jumps; redis replica: hit ratio kept; memcached 4 shards: hit ratio drops by about a quarter).
- Commit: `feat(engine): redis and memcached caches with a hit-ratio model and cache-down`

### Task 6: `kv-store` + `kv-node-down`
- Config: replicas = nodes. Calibration `kvOpsPerNode` 20 000, `kvServiceMs` 1, `kvQueueSeconds` 0.2, `kvCostPerNode` 60. Data stays available while one node is up; capacity scales with nodes up.
- Goldens: `kv-node-down-{single,three}`.
- Commit: `feat(engine): kv-store and kv-node-down`

### Task 7: `queue`, `worker`, `broker-down`
- Queue config `maxDepth` (1–10 000 000, default 100 000); worker config `cpu` (like web). Calibration `queueRpsPerInstance` 50 000, `queueServiceMs` 2, `queueCostPerInstance` 15, `workerJobsPerVcpu` 200, `workerServiceMs` 50. Metrics `peakQueueDepth`, `lostMessages` (R8).
- Goldens: `queue-absorbs-burst-{sync,async}` (writes behind a slow worker tier: sync rejects, async keeps availability and builds `peakQueueDepth`), `broker-down-loses-backlog`.
- Commit: `feat(engine): queue and worker with async decoupling and broker-down`

### Task 8: `cdn`, `object-storage`, static requests + `object-storage-down`
- Workload params `staticShare`, `staticObjects` (default 10 000). CDN config `ttlS` (1–86 400, default 3 600). Calibration `cdnServiceMs` 5, `cdnRpsPerNode` 1 000 000, `cdnCostPerMillion` 1, `objServiceMs` 20, `objRpsPerNode` 5 500, `objCostPerMillion` 0.4. Metric `cdnHitRatio` (R9). Resolves gap `static-request-share-and-cdn-hit-model`.
- Goldens: `cdn-offloads-static-{without,with}`, `object-storage-down`.
- Commit: `feat(engine): cdn and object storage with static requests`

### Task 9: `api-gateway` + path routing
- Config `routeShare` on `web-server`/`worker` (0–1), gateway capacity/cost calibration `gwRpsPerReplica` 30 000, `gwServiceMs` 3, `gwCostPerReplica` 35. Resolves gap `gateway-path-routing` (R24).
- Goldens: `gateway-routes-by-share` (the 80% route saturates first).
- Commit: `feat(engine): api-gateway with path routing by route share`

### Task 10: `third-party` + `third-party-down` / `third-party-slow` (R11)
- Calibration `tpServiceMs` 120, `tpRpsLimit` 2 000, `tpCostPerMillion` 10, `thirdPartySlowFactor` 10.
- Goldens: `third-party-slow-raises-p95`, `third-party-down`.
- Commit: `feat(engine): third-party dependency node and its faults`

## Phase 3 — Remaining faults

### Task 11: `instance-slow` + LB algorithm effect (R10, R12)
- Slow pool inside a node; `algorithm` gains `two-choices`. Calibration `slowInstanceFactor` 5.
- Goldens: `instance-slow-round-robin` vs `instance-slow-least-conn` (round robin overloads the slow instance; least-conn shifts load and keeps availability).
- Commit: `feat(engine): instance-slow and load-balancing algorithms that react to it`

### Task 12: `db-overloaded`, `db-stalled`, `db-replica-down` (R10)
- Calibration `dbOverloadShare` 0.8 (open unit), `dbStallMs` 3 000.
- Goldens: one per fault plus `db-replica-down-reads-shift`.
- Commit: `feat(engine): database overload, stall and replica-down faults`

## Phase 4 — Dynamic features

### Task 13: Autoscaling with warm-up (R16)
- Config `autoscale`, `maxReplicas` (1–1000, default 10), `targetBusy` (0.1–0.95, default 0.6). Calibration `autoscaleIntervalMs` 1 000, `autoscaleWarmupMs` 20 000, `autoscaleCooldownMs` 10 000. Metric `peakInstances`. Events `autoscale.launch`, `autoscale.ready`, `autoscale.scale-in`.
- Goldens: `autoscale-recovers-after-warmup` (60 s run, surge at 10 s: rejections during warm-up, recovery after), `autoscale-off-stays-overloaded`.
- Commit: `feat(engine): autoscaling with warm-up and cooldown`

### Task 14: Retries (R13)
- Client config `retries`, `retryBackoff`; calibration `retryBaseMs` 100. Metric `retriesSent`.
- Goldens: `retries-amplify-overload` (overloaded tier: more load and lower availability with retries than without).
- Commit: `feat(engine): client retries with backoff`

### Task 15: Circuit breaker (R14)
- Config `circuitBreaker` on web-server/worker/api-gateway; calibration `cbFailureRate` 0.5, `cbWindowMs` 1 000, `cbOpenMs` 2 000, `cbProbeShare` 0.1. Events `cb.open`, `cb.half-open`, `cb.closed`.
- Goldens: `breaker-sheds-stalled-db` (db load and p95 lower with the breaker).
- Commit: `feat(engine): circuit breaker`

### Task 16: Rate limiting (R15)
- `rateLimitRpm` on lb and api-gateway; metric `requestsThrottled`.
- Goldens: `rate-limit-protects-backend`.
- Commit: `feat(engine): per-client rate limiting at the entry`

## Phase 5 — Behaviors (R17)

### Task 17: `id_generator` — goldens `ids-uuid-out-of-order`, `ids-snowflake-ordered`, `ids-db-sequence-on-kv-fails`, `ids-timestamp-duplicates`. Commit `feat(engine): id generator behavior`.
### Task 18: `presence` — goldens `presence-short-timeout-flaps`, `presence-long-timeout-stale`. Commit `feat(engine): presence behavior`.
### Task 19: `fanout` — goldens `fanout-on-write-inbox-load`, `fanout-on-write-through-queue`. Commit `feat(engine): fan-out behavior`.

## Phase 6 — L0–L1 gaps

### Task 20: `connection-setup-cost` and `postgres-instance-size` (R24). Calibration `connSetupMs` 60. Goldens `no-keepalive-slower`, `pg-size-large-absorbs`. Commit `feat(engine): connection setup cost and postgres sizes`.
### Task 21: Health checks, detection delay, fail-open (R20). Goldens `health-check-delay-fails-requests`, `deep-check-fail-open`. Commit `feat(engine): health-check detection delay and fail-open`.
### Task 22: Session state (R19). Goldens `sessions-local-lost-on-instance-down`, `sessions-shared-survive`, `sessions-local-not-sticky`. Commit `feat(engine): session state model`.
### Task 23: Zones and `zone-down` (R21). Goldens `zone-down-single-zone`, `zone-down-multi-zone`. Commit `feat(engine): availability zones and zone-down`.
### Task 24: Deployments and connection draining (R22). Calibration `deployStepMs` 2 000, `canaryMs` 3 000, `badDeployErrorRate` 0.5, `rollbackAfterMs` 2 000. Goldens `deploy-rolling-keeps-serving`, `deploy-all-at-once-outage`, `bad-deploy-canary-limits-blast`, `drain-vs-abrupt`. Commit `feat(engine): rolling and canary deploys, bad deploys, connection draining`.

## Phase 7 — Regions (late, largest gap)

### Task 25: Regions, geo routing, `region-down` (R23). Calibration `crossRegionMs` 70. Goldens `cross-region-db-adds-latency`, `geo-nearest-fails-over-on-region-down`. Commit `feat(engine): regions, geo routing and region-down`.

## Phase 8 — Surfaces and gates

### Task 26: `@sd/sim` and wasm — capabilities fields, regenerated types, golden-through-wasm, cross-target byte identity, budget. Commit `feat(sim): expose 1b capabilities`.
### Task 27: Minimal web changes — catalog keys (vi/en) for every new field, option, calibration key, event, metric, fault, trace action, role; `engine-codes.ts` lists; `calibration-meta.ts` groups + design-file keys; fault targets from `meta.faults`; default edge kind from `meta.accepts[0]`; node-art manifest statuses `planned → ready` for the 9 kinds (copy via `pnpm art:import`). Web lint/typecheck/unit/build/e2e; regenerate visual baselines only where the palette status legitimately changed. Commit `feat(web): pick up the 1b engine kinds, faults and settings`.
### Task 28: Content gate (R25) — regenerate `content/curriculum.json`; `content validate` and `curriculum --check` pass. Commit `chore(content): regenerate curriculum for the 1b engine`.
### Task 29: Docs — `docs/feature-parity.md` (1b rows done), README commands, spec status, plan checkboxes. Commit `docs: plan 1b delivered`.
### Task 30: Final gates — `./dev pnpm test`, wasm build, golden native vs wasm byte-identical, parity, content validate + curriculum check, `./dev pnpm test:web`, perf re-measure in `docs/perf/lab.md`.

## Integration tasks (not executed in this branch)

What other modules need from 1b. Each runs in its own branch after 1b merges.

| Id | Module | Contract from 1b | Acceptance test |
|---|---|---|---|
| INT-1b-1 | Content (`content/levels.json`) | `capabilities()` lists the 9 new kinds, all 18 faults, `dynamic` = autoscaling, retries, circuit-breaker, rate-limiting; `behaviors` = id_generator, presence, fanout. Move these out of `engine.planned`; delete the resolved `engineGaps` (the 13 L0–L1 gaps + `third-party-node`); regenerate `curriculum.json`. | `pnpm content:validate` has no `content.blocked` for the moved names; `curriculum.json` `engine.planned` is empty except `fields`; `counts.engineGaps` drops by 14 |
| INT-1b-2 | Content: L1 readiness flips | Roadmap stubs `l1-lb-algorithms`, `l1-health-checks`, `l1-stateless-servers`, `l1-session-store`, `l1-autoscaling`, `l1-cdn-static-content`, `l1-object-storage-for-assets`, `l1-reverse-proxy-and-gateway`, `l1-availability-zones`, `l1-dns-and-global-entry`, `l1-rolling-deploys`, and challenges `c-l0-far-and-busy`, `c-l1-launch-day`, `c-l1-photo-news`, `c-l1-day-and-night`, `c-l1-exit-regional-store` have no `missing` entries. | `curriculum.json` shows `missing: []` for each; authored versions pass `content validate` |
| INT-1b-3 | Challenges (sub-project 5) | New metric keys usable in goals: `lostSessions`, `requestsThrottled`, `retriesSent`, `cacheHitRatio`, `cdnHitRatio`, `peakInstances`, and now-measured `peakQueueDepth`, `lostMessages`, `duplicateIds`, `outOfOrderIds`, `statusFlaps`, `staleOnline`, `inboxWritesPerSec`. A metric is `null` when the design lacks the feature; a goal on `null` fails. | A challenge goal on each key grades with `grade()`; a design without the feature fails that goal with `measured: null` |
| INT-1b-4 | AI tutor (sub-project 6) | Event codes (`cache.*`, `queue.*`, `autoscale.*`, `cb.*`, `session.*`, `deploy.*`, `zone.down`, `region.down`, `health.*`, `db.stalled`, `db.resumed`, …) and fault kinds with params; the explanation layer maps codes to causes. | Tutor prompt fixtures include one run per new fault kind and the explanation names the fault and the affected node |
| INT-1b-5 | Lab UX (sub-project 3 follow-up) | `ComponentMeta.faults` and `FieldKind::Toggle` are generic; zone/region fault targets are zone/region ids, not node ids. | Fault list offers zones `a`–`c` / regions `r1`–`r3` as targets for `zone-down`/`region-down`; inspector groups the new fields (scaling, breaker, sessions, deploy) |
| INT-1b-6 | Diagnosis quiz (sub-project 5) | New trace actions `hit`, `enqueue`, `throttle`, `open`. | "Where did it break?" picks the node of a `throttle`/`open` step as the cause |

## Not in this plan (later engine plans)

L2–L6 gaps stay in `content/levels.json` `engineGaps`: `postgres-max-connections`, `replication-lag-model`, `cache-ttl-staleness-model`, `cache-stampede-and-hot-keys`, `write-policy`, `sql-sharding`, `transaction-isolation-model`, `search-index-component`, `delivery-semantics`, `idempotency-keys`, `per-hop-timeouts`, `retry-jitter`, `load-shedding`, `bulkheads`, `fallbacks`, `dead-letter-queue`, `rate-limit-algorithms`, `network-partition-fault`, `kv-quorum-config`, `partitioning-scheme`, `clock-skew`, `gossip-membership`, `leader-election-leases`, `conflict-resolution`, `long-lived-connections`, `crawler-behaviors`, `autocomplete-topk`, `inventory-concurrency-control`, `chunked-upload-dedupe`, `sorted-set-ops`, `geo-index`, `event-log-stream`, `consensus-replication`, `distributed-transactions`, `outbox-cdc`, `multi-region-writes`, `backpressure-producer-feedback`, `hedged-requests`, `consumer-prefetch-partitions`, `erasure-coding-and-durability`, `bandwidth-egress-model`, `cells-and-shuffle-sharding`, `per-node-timeseries-and-traces`, `cardinality-cost`, `alert-evaluation`, `background-batch-load`. New from this plan: `latency-mixture-tails` (R6).

## Done when

- Every task's tests pass; `./dev pnpm test` and `./dev pnpm test:web` pass.
- Legacy guard passes: every 1a golden, parity and e2e design gives the same bytes as `main` except new `null` metric keys.
- Each new component, fault, dynamic feature, behavior and gap has at least one golden showing its directional effect, byte-identical natively and through wasm.
- Budgets: wasm 10-node run < 50 ms incl. boundary; 30-node Lab run < 50 ms median.
