# Cross-sub-project contracts — Design

Date: 2026-12-23
Status: Ready. The owner accepted the recommended defaults of every sub-project spec. This spec
reconciles where those specs disagree.
Branch: `feat/contracts` (from `release/v1` = `main` 7e0518e)
Types: `apps/web/src/contracts/**` (types only, with type-level tests)
Integration plan: `docs/superpowers/plans/2026-12-23-integration.md`

## 1. Why this exists

Sub-projects 1b (engine), 4 (lessons), 5 (challenges), 6 (accounts and AI) and 7 (content
workflow) are planned on parallel branches. Each plan declares its own contracts with the
others. Read side by side, those contracts disagree in six places:

| # | Conflict | Where |
|---|---|---|
| C1 | Three progress models: 4 has a snapshot `ProgressStore` with merge laws, 5 has a separate attempt store plus `ChallengeProgressSource`, and 6 has an event log with its own `ProgressStore`, `ProgressSnapshot` and `record()`. Two types share the name `ProgressStore`, and their shapes differ. | 4 §11.1, 5 §11.1–11.3, 6 §13.1 |
| C2 | Who writes challenge results into progress. 4 expects 5 to call `apply`. 5 exposes a read source and never writes. 6 records `challenge.*` events from server-verified results. | 4 §11.2, 5 §11.2, 6 Task 21 |
| C3 | Both 4 and 5 edit `lab/page.tsx` and `LabApp.tsx`. 4 adds `?lesson=`, and 5 adds an `extension` prop and `?attempt=`. 6 later wants a button in the same verdict area. | 4 §6.5, 5 §10, 6 INT-6-5 |
| C4 | Two prose parsers: 4's unified/remark pipeline and 5's line parser. 6 and 7 assume a third reader for tutor context and AI feedback. | 4 §4, 5 §3.2, 6 §7.3, 7 INT-7-10 |
| C5 | Tutor context. 4 builds a client-side string (`lessonContext`), 5 builds an `AttemptContext` object, and 6 says the browser sends ids only and the server builds everything. | 4 §11.4, 5 §11.5, 6 §7.3 |
| C6 | Attempt submission. 5 sends `graph` and `mode`. 6 sends a whole `Design`, `modeId` and a full `Verdict`. The two rule interfaces take different inputs. | 5 §11.4, 6 §13.2 |

There are also smaller mismatches: status semantics (7 INT-7-8 proposes hiding drafts, while
owner decision A8 shows them), `Capabilities.dynamic/behaviors` (they exist only on the 1b
branch), and the star scale (5 uses 3 stars, and 6's event union types stars as `number`).

This spec settles each conflict once (§3–§9). It also gives each branch the task-level edits it
must make (§11), and sets the order in which the integration branch wires them together.

## 2. Owner decisions (recorded 2026-12-23)

The owner accepted every recommended default in the 4, 5, 6 and 7 specs (sp4 D1–D11, sp5 R1–R13
owner rows, sp6 R5/R12–R14/R16–R18/R22, sp7 D1–D10). The owner named these explicitly:

| # | Decision | Contract effect |
|---|---|---|
| A1 | Hosting: one Docker image on a small VM or a Fly.io-class host, with managed Postgres 17 | sp6 `web-prod` stage and `docs/deploy.md` target this. Deploying is config only until the owner confirms (§10). |
| A2 | The owner holds the Anthropic key, stored in the host's secret store | Never in the repo, CI or a prompt. The tutor stays `not-configured` until the owner sets it at deploy time. |
| A3 | Tutor: a $50/month global cap; 20 requests/hour and 100/day per user; signed-in users only; `claude-sonnet-5-5` | `TutorLimits` (literal types, `contracts/tutor.ts`) |
| A4 | Sign-in with Google and GitHub; local accounts off | sp6 keeps local accounts behind `SD_LOCAL_ACCOUNTS` (unset, so off). It is not enabled in any deploy config. |
| A5 | Leaderboard: the cheapest verified pass; opt-in, under a pseudonym | `LeaderboardRow.handle` is the generated or edited handle. Opt-in is off by default. |
| A6 | Content cost: about $2.6 per item | sp7 budget line. Batches beyond the pilot need the owner's go-ahead per level (§10). |
| A7 | Stars on a 3-star scale: 1 = goals met but over budget, 2 = passed, 3 = passed at ≤ 80 % of budget | `Stars = 0 \| 1 \| 2 \| 3`, `StarRule.bonusRatio = 0.8`. The engine's 0–5 `verdict.stars` is never stored or shown. |
| A8 | Draft lessons are shown with a "Bản nháp" label | `StatusPolicy`: every status is listed, and the pill appears on `draft` only. sp7 INT-7-8's "hide drafts / preview mode" proposal is withdrawn. |
| A9 | Soft lesson prerequisites, hard level gate | sp4 banner plus sp5's confirm dialog. Level gate = exit challenge's exit mode passed **and** level review ≥ `reviewMinScore`. |
| A10 | A minimal `third-party` component in 1b is accepted | `ComponentKind1b` includes `third-party` |
| A11 | The 4 extra fault kinds in 1b are accepted | `FaultKind1b = zone-down \| region-down \| deploy \| bad-deploy` |

## 3. One progress model (C1, C2)

### 3.1 Shape

There is **one snapshot, one store and one event log per browser**. The snapshot is sp4's
`ProgressSnapshot`, extended for challenges. The store is sp4's `ProgressStore`. The event log is
how sp6 syncs that store. Nothing else keeps learner progress.

```
sp4 lesson UI ─┐                          ┌─ sp4 gating, path, concept map
sp5 recorder  ─┼─ apply(change, cause) ─► LocalProgressStore ─ load/subscribe ─┼─ sp5 list, lock, badges
sp4 review    ─┘   │                      (sd-learn: snapshot + events)        └─ sp6 profile
                   └─ appends ProgressEvent ── ProgressSyncPort ── sp6 sync engine ── /api/sync/progress
```

- **`ProgressChange`** is a state delta (`lesson`, `challenge`, `levelReview`, `lastLesson`).
  Applying a change merges it into the stored record with the laws in §3.4.
- **`ProgressEvent`** = `{ id, v: 1, occurredAt, cause, change }`. The local store creates exactly
  one event per `apply`. `id` is a client UUID, so the server deduplicates by `(user_id, id)`.
- **`reduceProgress(events)`** folds `applyChange` over the events. Every merge is commutative,
  associative and idempotent, so any order and any duplication give the same snapshot. Sync is
  therefore a set union of events, which is exactly sp6's protocol. sp6's own reducer and its
  granular event union are dropped: the reducer is sp4's `merge.ts` (pure and server-safe), and
  the granularity sp6 wanted for the activity feed is carried by `cause`.
- **Attempts are not progress.** sp5's `ChallengeAttemptStore` (full graphs, history, diffs) stays
  sp5's. Accounts carry attempts through `AttemptService` (§5), never through progress events.
  Progress holds only what gating and the profile need: per mode passed, best score, best stars,
  first pass, attempt count, plus the revealed hint ids.

### 3.2 Writers and readers

| Record | Writer (cause) | Readers |
|---|---|---|
| `lessons[id]` | sp4 lesson shell, bench, quiz (`lesson.*`, `experiment.*`, `check.*`) | sp4, sp5 (prerequisite ticks), sp6 profile and tutor learner state |
| `levelReviews[L]` | sp4 review page (`review.submitted`) | sp4 and sp5 gating |
| `challenges[id]` | **sp5 recorder only** (`challenge.attempted`, `challenge.passed`, `hint.revealed`) | sp4 gating, milestones and "proved by"; sp5 list, lock and badges; sp6 profile, plus the tutor's hint level |
| `lastLesson` | sp4 (`lesson.started`, `lesson.step-viewed`) | sp4 "Tiếp tục" |

The server never writes progress. Gating trusts the browser's grade, because progress is personal.
Anything shared between users is verified on the server (§5). This resolves C2: sp4's expectation
holds, sp5 becomes a writer, and sp6 Task 21 stops recording progress events from verified
results.

### 3.3 Types (`contracts/progress.ts`)

These are exactly the sp4 §11.1 types, with these changes:

- `ChallengeRecord` = `{ challengeId, modes: Record<modeId, ModeRecord>, hintsRevealed: string[],
  updatedAt }` and `ModeRecord` = `{ passed, bestScore, bestStars: Stars, firstPassedAt, attempts }`.
  It replaces sp4's `passedModes`/`bestScore` and sp6's `modes`/`hintsRevealed: 0..3`. A
  challenge is passed when its **primary mode** is passed (sp5 R7: the exit mode for an exit
  challenge, else `modes[0]`).
- `lastLessonId: string | null` becomes `lastLesson: { lessonId, at } | null`, so the merge stays
  last-writer-wins with no hidden clock.
- `ProgressStore.backend` is `"local" | "memory"`. There is no `"account"` backend: the UI always
  reads the local store, and an account only syncs it (sp6 local-first §5.1).
- `apply(change, cause)` takes a `ProgressCause`. `CauseChangeMap` fixes which change types each
  cause may carry, and the store and the server reject a mismatch.
- `ProgressSyncPort` (`pending`, `acknowledge`, `ingest`) is implemented by sp4's local store and
  consumed by sp6's sync engine.
- `ProgressReducer` and `ProgressSelectors` name the pure helpers that `learn/progress/merge.ts`
  exports. Other modules use the selectors instead of copying progress logic (sp5's
  `LessonProgressReader`, `ReviewScoreSource` and `ChallengeProgressSource` become selectors).
- `ProgressLimits` pins the caps as literal types (4 KB per event, 500 per sync batch, 64 entries
  per list, 200 chars per string).

### 3.4 Merge laws (amend sp4 R20)

| Field | Law |
|---|---|
| `state` | max of `not-started < in-progress < done` |
| `startedAt` | min |
| `doneAt`, `passedAt`, `observedAt`, `firstPassedAt` | min of the non-null values |
| `prediction`, `predictionCorrect` | the earlier non-null (by `prediction.at`, then `observedAt`) |
| `passingValues` | travels with the earliest `passedAt` (a tie goes to the canonical-JSON-greater value) |
| `stepIndex`, `experiment.values`, `check.lastAnswers`, `lastLesson` | last-writer-wins by `updatedAt` (`at`). **A tie goes to the value whose canonical JSON (sorted keys) is greater.** The old rule, "ties: the right side", is not commutative and is dropped. |
| `stepsSeen`, `misconceptions`, `hintsRevealed` | sorted union |
| `matchedChoices` | union, keeping the first-hit order of the record with the smaller `startedAt` (ties by canonical JSON) |
| counters (`runs`, `attempts`, `check.attempts`, `ModeRecord.attempts`, `LevelReview.attempts`) | max. This is "the most any one device saw", not a sum. |
| `bestCorrect`, `bestScore`, `bestStars` | max |
| `passed`, `completedWithoutLab` | OR |
| `total`, `passMark` | the value from the record with the larger `updatedAt` (content can change) |
| `updatedAt` | max |

Property tests in sp4 Task 4 check commutativity (including equal timestamps), associativity and
idempotence for `mergeSnapshot`. Over `reduceProgress` they check that shuffling and duplicating
events give equal snapshots.

### 3.5 Sync (sp6)

- The local store keeps an `events` object store in `sd-learn` v1, keyed by `id`, with a
  `pending` flag. `apply` writes the record and the event in one transaction.
- The sync engine loops `pending(500)` → `POST /api/sync/progress { since, events }` →
  `acknowledge(ids)` → `ingest(remote)`, while `more`. The cursor and the owning user id live in
  sp6's `sd-account` database. The store does not know about accounts.
- On the first sync after sign-in, every local event is pending, so local progress is uploaded
  without a special merge step (sp6 R12). "Keep separate" (another user's data) calls
  `store.reset()` after moving the `sd-learn` database aside under a namespaced name.
- The server checks every event with `parseEvent` (shape, caps, cause/change pairing). The
  `type` column = `change.type`, `subject_id` = the record id, and `payload` = the event,
  ≤ 4096 bytes.
- Legacy data: `sd-lab` kv `progress` was never written (sp4 §9), so nothing is migrated.
  `sd-challenges` attempts that exist before integration are folded once into `challenge`
  changes (cause `import`) by INT-C-4.

## 4. Content rendering (C4)

- **One parser and renderer:** sp4's `src/learn/content/{prose,markdown}.ts` (server only,
  `rehype-sanitize` allow-list, no `dangerouslySetInnerHTML`). It renders lessons, concept detail
  and, after INT-C-6, challenge prose. `RenderGuarantees` in `contracts/content.ts` records the
  allow-list that the hostile-corpus test asserts.
- **Heading table:** one `HeadingTable` constant with `lesson`, `challenge` (`scenario`,
  `outcome`, `hints`) and `concept` (`how-it-works`, `key-points`, `tradeoffs`) roles in both
  languages. sp7's `lint.rs` mirrors the same strings, and INT-C-6 adds a test that compares
  them.
- **Keyed items:** `KeyedItemKey` (`M1`, `q1`, `q1.b`, `A`–`F`, `h1`). Feedback keys are stored as
  `feedback:<key>`.
- **Plain-text projection:** `ProseText` (`proseText(prose)` in sp4) is the only form other
  modules read: the tutor (sp6), the Learn search index and AI feedback (sp7 INT-7-10). Hints in
  it are cut to what the caller allows.
- **sp5 on its branch** keeps its line parser and `Block/Inline` renderer, so it carries no
  dependency on sp4. Its heading constant is typed `HeadingTable["challenge"]`. INT-C-6 moves the
  brief to sp4's renderer and deletes `ui/Prose.tsx`.
- **sp6's `SafeMarkdown`** stays separate, because it renders streamed model output on the
  client. It allows a subset of `RenderGuarantees` (p, ul, ol, li, strong, code, pre, and links
  to our own routes only).
- **Status (A8):** `StatusPolicy` lists `draft`, `review` and `published` everywhere and puts the
  "Bản nháp" pill on `draft`. sp7 D5 (land as `review`, flip to `published`) stays as the content
  workflow's own state. The app does not hide any status.

## 5. Attempts, leaderboard and server re-verification (C6)

- `AttemptSubmission` = `{ id, challengeId, modeId, graph, contentHash, engineVersion,
  hintsUsed, claimed: { passed, score, stars, costPerMonth }, createdAt }`. It carries the
  **graph**, not a whole `Design`: workload, faults, seed, duration, calibration and goals come
  from the server's own content copy, so a client cannot pick an easier scenario. A type test
  asserts that the submission has no `workload`, `faults`, `seed` or `calibration` field. sp5's
  `submissionFromAttempt` produces it.
- `ChallengeRules` (sp5 implements, pure and server-safe; sp6's verifier consumes):
  `get(id)` → `{ contentHash, modes, lockedNodes }` (never solutions), `buildChallengeInput(id,
  mode, graph)`, `challengeGoals(id, mode)` (including `budget`), and `officialGraph(id, mode,
  graph)`, which returns `attempt.locked`, `attempt.limits` or `attempt.overrides`
  (calibration or per-node overrides). This is sp5's official-run check, restricted to the parts a
  graph can break.
- Verification (sp6 Task 20): stale hash or engine version → `attempt.stale`; `officialGraph`
  code → rejected; otherwise the engine pool runs `buildChallengeInput`, grades it with
  `challengeGoals`, and maps the verdict with sp5's `gradeAttempt` (same `StarRule`). `claimed` is
  compared and the result is stored as `claimMatched`, and only logged.
- `AttemptRecord.verified` holds the server's verdict, grade, cost and p95. The leaderboard ranks
  verified passes only: cheapest `costPerMonth`, then p95, then the earliest (A5). The global board
  sums best stars. Both boards show opted-in handles only.
- `AttemptService` (sp6) queues submissions while signed out or offline. Signed in, sp5's
  recorder submits every official attempt. Leaderboard ranking needs the learner's opt-in.
- Re-verification: a row stores the engine version and content hash it was verified with.
  `leaderboard:reverify` runs at deploy whenever either one changed (§9).

## 6. Lab extension points (C3)

Ownership: **sp5 lands the host** in the shared Lab files on its branch. sp4 and sp6 contribute
only at integration, so no two feature branches edit the same Lab file.

| Piece | Contract (`contracts/lab.ts`) | Owner |
|---|---|---|
| `LabApp` prop | `extensions?: ReactNode` (`LabAppExtensionProps`), rendered inside the store providers. With it absent, the Lab is byte-for-byte as on release/v1. | sp5 Task 13 |
| Contributions | `LabExtensionContribution { id: "challenge" \| "tutor", order, goalsExtra?, verdictScore?, verdictTag?, verdictActions?, onWhy? }`. The host keeps one per id, sorted by `order`. Nodes render in order; `verdictScore` comes from the lowest order that sets it; `onWhy` handlers chain. | sp5 Task 13 (host), 6 (tutor, INT-C-18) |
| Start query | `LabStartQueryKey = template \| challenge \| mode \| attempt \| lesson \| v`. `dropStartQuery` deletes every key in one `as const satisfies readonly LabStartQueryKey[]` list (sp5 Task 13 adds `attempt`, `lesson` and `v` to it at once). | sp5 Task 13 |
| Start resolvers | `LabStartResolver = (query, locale) => Promise<Design \| null>`. `lab/page.tsx` tries `[challengeStart, lessonStart, templateStart]` in order. On its branch sp5 refactors the page into this shape with `challengeStart` and the template path. | sp5 Task 14 |
| Lesson start | sp4 exports `lessonLabStart: LabStartResolver` from `learn/experiment/lab-start.ts` and edits neither `lab/page.tsx` nor `LabApp.tsx`. INT-C-7 adds it to the resolver list (one line). | sp4 Task 14, INT-C-7 |

## 7. Tutor context (C5)

- The browser sends only a `TutorRequest`: `{ mode, locale, subject, includeDesign, graph |
  null, question, history }`. `TutorSubject` is `lesson { lessonId, stepIndex }`, `challenge {
  challengeId, modeId, attemptId }` or `lab`. A type test asserts that the request has no prompt
  or verdict field.
- The server builds everything else. Content comes from `TutorContentSource` (`ProseText` from
  sp4's parser, with hints cut to the revealed ids, never reference or naive designs). Learner
  state comes from `TutorLearnerState`, derived from the user's **synced progress events**:
  revealed hints, lesson step, misconceptions seen, and quiz answers only after submission. For
  `explain` and `chaos`, the server re-runs the graph.
- sp4's client-side `lessonContext()` and sp5's `attemptContext()` are dropped. Their safety
  tests ("no unrevealed hint text", "no answers before submission", "no solutions") move to
  sp6's context builder, against fakes on its branch and against the real source in INT-C-17.
- `TutorButtonProps = { mode, subject, getGraph?, onChaos? }`. Pages place the button: the
  lesson aside slot (`<LessonAsideSlot name="tutor" />`, sp4), the Lab verdict through a
  `tutor` contribution (§6), and the challenge hints sheet and mode picker (sp5). All of these
  placements are integration tasks.
- `TutorLimits` (A3) and `TutorErrorCode` are shared, so the UI translates codes.

## 8. Challenge grading constants

`AttemptGrade` is sp5's: `passed` = `verdict.passed`, `score` = `verdict.score`, and stars per A7
through `StarRule`. sp6 maps the server verdict with the same function. sp4 shows "passed" from
`ModeRecord.passed` of the exit mode. Hints never cost stars, and `hintsUsed` travels with the
attempt.

## 9. Engine capability contract with 1b

- **Generic reading only.** No module hard-codes kinds, faults or metrics. Readiness uses one pure
  `ReadinessCheck(needs, caps, componentKinds) → MissingNeed[]`, implemented once in
  `src/learn/readiness.ts` (sp4). sp5's `readiness` uses it after INT-C-2.
- **`EngineCapabilities`** = `Capabilities & { dynamic?: string[]; behaviors?: string[] }`. Code
  compiles both before and after 1b. When a list is absent, every `dynamic`/`behaviors` need
  counts as missing.
- **New names** (types, collapsed into the generated unions after 1b): `FaultKind1b` (A11),
  `ComponentKind1b` (A10), and `MetricKey1b` (`null` when the design lacks the feature; a goal on
  `null` fails with `measured: null`).
- **Version:** any change that alters a `SimResult` for some input bumps `engineVersion()`
  (`EngineVersionRule`). 1b bumps it once, at its final task. Server verification and
  `leaderboard:reverify` key on it.
- **Content gate:** 1b moves the `engine.planned` entries and the resolved `engineGaps` only in
  INT-C-1, never on its branch (1b R25).
- **Codes:** every new event code, fault kind, trace action and metric has `vi`/`en` catalog keys
  (the 1b web task). The tutor (`explain`) and the diagnosis quiz read the codes, never prose.

## 10. Money-spending actions

These stay **config only** until the owner confirms at the time:

1. Deploying (A1). `docs/deploy.md` and the `web-prod` image are ready; no host is provisioned.
2. Putting in the real Anthropic key (A2). CI and e2e use `SD_TUTOR_PROVIDER=fake` or no key.
3. Running content batches beyond the sp7 pilot (A6). The pilot (2 items) runs. Each level batch
   after it waits for the owner's go-ahead.

## 11. Plan amendments per branch

Each branch makes these edits to its own plan (and spec, where named) **before Task 1**, in one
docs commit: `docs: adopt the cross-sub-project contracts (2026-12-23)`. It then rebases onto
`release/v1` once `feat/contracts` is merged, so `@/contracts` exists.

### 11.1 sp4 (`feat/sp4-lessons`)

| Task | Edit |
|---|---|
| Global | Import every shared type from `@/contracts`. Replace spec §11 with a pointer to this spec. Replace the INT-4-* table with "see the integration plan, INT-C-*". |
| 2 | `HEADINGS` becomes a `HeadingTable` constant with lesson, challenge and concept roles. Add `proseText(prose, meta): ProseText` (plain text, hints limited by an `allowHints` argument) with tests on every written lesson. |
| 4 | `contract.ts` re-exports `@/contracts` progress types (no local copy). Implement the `ChallengeRecord`/`ModeRecord` shape, `lastLesson`, `apply(change, cause)` and the `CauseChangeMap` check. `merge.ts` (server-safe, no DOM import) also exports `applyChange`, `reduceProgress`, `parseEvent` and `ProgressSelectors`. Replace the R20 tie rule with §3.4 (canonical-JSON tie-break) and generate equal timestamps in the property tests. Add `reduceProgress` order and duplicate property tests. `test-gen.ts` emits events too. |
| 4 | The contract suite gains the event cases: `apply` appends exactly one event carrying its cause; `ingest` of the same events twice equals once; `pending`/`acknowledge` round trip; a change over 4096 bytes is rejected without writing. |
| 5 | `sd-learn` v1 adds the store `events` (keyPath `id`, index `pending`). The record and the event are written in one transaction. `LocalProgressStore` implements `ProgressSyncPort`. `MemoryProgressStore` implements it too. `backend` has no `"account"`. |
| 6 | `exitPassed` reads `snap.challenges[c]?.modes[mode]?.passed`. `liveReadiness` takes `EngineCapabilities` and exports the `ReadinessCheck`. With the lists absent, dynamic and behavior needs are missing. A level with no written reading lesson has review met (0 questions = 1.0). |
| 7, 8, 12, 13, 15, 16 | Every `apply` names its cause: step view `lesson.step-viewed` (+ `lastLesson`), first view `lesson.started`, Finish `lesson.done`, prediction `experiment.predicted`, a bench run `experiment.ran` / `experiment.passed`, quiz submit `check.submitted` / `check.passed`, review `review.submitted`. |
| 12 | Delete `tutor-context.ts` (`lessonContext`). The tutor reads `ProseText` on the server (INT-C-17). Keep `LessonAsideSlot` with its name → component registry. |
| 14 | Do **not** edit `lab/page.tsx` or `LabApp.tsx`. Create `learn/experiment/lab-start.ts` exporting `lessonLabStart: LabStartResolver` (parses `lesson` and `v`, `designFromLesson`), with unit tests: a round trip, rejected values, and `buildSimInput(design)` deep-equal to `experimentInput`. The "Open in Lab runs it" e2e moves to INT-C-7. Remove both files from the shared-files table. |
| 16 | The review's challenge row reads `ModeRecord.passed` of the exit mode. The e2e fake writes a `ChallengeRecord` in the new shape through `__sdProgress.apply(change, "import")`. |
| 17 | `continueTarget` uses `lastLesson.lessonId`. |

### 11.2 sp5 (`feat/sp5-challenges`)

| Task | Edit |
|---|---|
| Global | Import shared types from `@/contracts`. Spec §11.2–11.5 point to this spec. Replace the INT-5-* table with "see the integration plan". |
| 1 | `contracts.ts` re-exports `AttemptGrade`, `Stars`, `AttemptSubmission`, `LeaderboardClient` and `ChallengeRules` from `@/contracts`. Delete `ChallengeProgressSource`, `LessonProgressReader`, `ReviewScoreSource`, `LeaderboardSubmission` and `AttemptContext`. `ChallengesProvider({ store?, progress?, attempts?, leaderboard? })`: `progress: ProgressStore` (default `attemptDerivedProgress(store)`), `attempts: AttemptService \| null` (default null), `leaderboard: LeaderboardClient \| null` (default null), and a branch-only `reviewPolicy: "assume-met" \| "snapshot"` (default `"assume-met"`; INT-C-4 flips it). |
| 3 | The heading constant is typed `HeadingTable["challenge"]` (roles `scenario`, `outcome`, `hints`). |
| 4 | `BONUS_RATIO` comes from `{ bonusRatio: 0.8 } satisfies StarRule`. |
| 6 | Add `challengeRecordFromAttempts(challengeId, attempts, hintIds): ChallengeRecord` (pure; one `ModeRecord` per mode from `betterAttempt`). Test: folding it into an empty snapshot gives `challengePassed` equal to `summarize().passed`. |
| 7 | `challengeLock` takes a `ProgressSnapshot` and the `ProgressSelectors` (`challengePassed` with the exit mode, and `reviewMet` under `reviewPolicy`). The tests build snapshots, not `passedModes` callbacks. |
| 8, 9 | The hint log keeps `runsSinceLast`/`runsBefore` locally (pacing). A reveal also calls `progress.apply({ type: "challenge", record }, "hint.revealed")` with `hintsRevealed` updated. Add `attemptDerivedProgress(store)`: a `ProgressStore` whose `load` folds `summaries()` and hints through `challengeRecordFromAttempts`, and whose `apply` only notifies. It must pass the read half of sp4's contract suite, re-implemented locally as `progress-port.contract.ts` against the `@/contracts` types. |
| 10 | The list's passed state and stars come from `useProgressSnapshot()` (through the provider's `progress`). History stays on the attempt store. |
| 13 | Host shape per §6: the prop is `extensions`. `lab-extension.ts` exposes `useLabExtension(contribution)` (registers by `id`) and `useLabExtensions()` (sorted list). `GoalsStrip`/`Verdict` render every contribution in order, the lowest-order `verdictScore` only, and chain `onWhy`. `dropStartQuery` deletes the full `LabStartQueryKey` list. The regression snapshot is unchanged. |
| 14 | Refactor `lab/page.tsx` into `resolvers = [challengeStart, templateStart]` (`LabStartResolver`). This is behaviour-preserving, and the existing e2e passes unchanged. `attempt` is read through `LabStartQuery`. |
| 15 | After each official attempt: `progress.apply({ type: "challenge", record }, passed ? "challenge.passed" : "challenge.attempted")`. When `attempts` is set, also `attempts.submit(submissionFromAttempt(a))` (fire and forget; a failure toasts). |
| 19 | `submissionFromAttempt(a): AttemptSubmission` (fields per §5). Delete `attemptContext`. Add `challengeRules: ChallengeRules` (server-safe, no `"use client"`, in `model/rules.ts`), built on `officialCheck`'s graph parts and `designFromChallenge`'s scenario merge, with tests: the reference passes, the naive fails, and an override → `attempt.overrides`. |

### 11.3 sp6 (`feat/sp6-accounts-ai`)

| Task | Edit |
|---|---|
| Global | Spec §13 points to this spec. `features/account/contracts.ts` only re-exports `@/contracts`. Replace the INT-6-* table with "see the integration plan". |
| 1 | Drop the own `ProgressEvent` union, `ProgressSnapshot`, `ProgressStore`, `reduceProgress` and the legacy round trip. Instead, add `learnerState(events: ProgressEvent[]): TutorLearnerState` and `revealedHints(events, challengeId)` (pure, with tests). Keep `fast-check` for the sync and budget property tests. |
| 3 | `progress_events` gains a `cause` column. `type` = `change.type`, `subject_id` = the record id, `payload` = the whole event (≤ 4096 bytes). |
| 9 | Local accounts stay behind `SD_LOCAL_ACCOUNTS` (A4: off). `.env.example` leaves it unset, and `docs/deploy.md` says not to enable it. |
| 13 | Validate the events with an envelope schema (`id` uuid, `v: 1`, `occurredAt`, `cause` ∈ `ProgressCause`, `change.type` ∈ `CauseChangeMap[cause]`, ≤ 4096 bytes). INT-C-11 swaps it for sp4's `parseEvent`. |
| 15–17 | Delete Task 17's `createLocalProgressStore`/`createAccountProgressStore`/`ProgressStoreProvider`. The progress sync is `syncProgress(port: ProgressSyncPort, api)`, tested with an in-memory fake port. The design sync is unchanged. "Keep separate" goes through an injected `moveLocalProgressAside()` (renames the `sd-learn` database, then `reset()`), faked on this branch and wired in INT-C-11. |
| 20 | `verifyAttempt(rules: ChallengeRules, pool, submission: AttemptSubmission)`. The submission carries `graph`, and the overrides check is `rules.officialGraph` plus the server's own scan of `graph` for per-node overrides (defence in depth). Store `claimMatched`. |
| 21 | Do not record progress events from verified results (§3.2). `GET /api/attempts` returns `AttemptRecord[]`. |
| 22, 24 | `LeaderboardClient`/`LeaderboardRow` from the contract. The board shows the handle only (A5). |
| 25, 26 | Profile pages take a `ProgressSnapshot` prop (from a provider port faked here). The skills map takes topics as input (INT-C-15 passes sp4's `conceptGraph`). |
| 27–31 | The request body is `TutorRequest`. Content comes from `TutorContentSource` returning `ProseText` (fake on this branch). Learner state comes from `learnerState(events)`. Limits are `{…} satisfies TutorLimits`. Error codes are `TutorErrorCode`. Context-builder tests absorb sp4's "no answers before submission" and sp5's "no unrevealed hints, no solutions" cases. |
| 32 | `TutorButton(props: TutorButtonProps)`. It also exports `tutorLabContribution(props): LabExtensionContribution` (id `tutor`, order 10) for INT-C-18. |
| 34 | Deploy guide targets A1. `ANTHROPIC_API_KEY` is set only in the host secret store by the owner (A2). The guide states that deploying and setting the key need the owner's confirmation. |

### 11.4 sp7 (`feat/sp7-content-workflow`)

| Task | Edit |
|---|---|
| 10 | `lint.rs` heading strings carry a comment naming `HeadingTable` (`apps/web/src/contracts/content.ts`) as the twin. INT-C-6 adds the cross-check test. |
| 14 | The `content-researcher` update says that an experiment item's keyed misconceptions and feedback feed the tutor and the bench through `ProseText`, so keys stay exactly `M*`, `A`–`F`, `q*`, `h*`. |
| 17 | The pilot (2 items) runs. Afterwards, stop and record the measured cost against A6 (~$2.6 per item). |
| 18–24 | Add step 0: "**owner go-ahead for this level's batch** (money-spending, A6); without it, stop". |
| INT-7-8 | Replace with: "No app change. Every status is listed and `draft` carries the 'Bản nháp' pill (A8, `StatusPolicy`). D5's flip to `published` stays the workflow's release record." |
| INT table | Point to the integration plan for the app-facing tasks (INT-7-6, -7, -8, -10). The content-only tasks (INT-7-2/-3/-4/-11) keep their detail there too. |

### 11.5 Engine 1b (`feat/sim-engine-1b`)

| Task | Edit |
|---|---|
| 4, 26 | Keep `Capabilities.dynamic`/`.behaviors` as `string[]` (as built). They must match `EngineCapabilities`. |
| 5–25 | New metric keys are `number \| null` in the generated `Metrics` (R4), with names exactly `MetricKey1b`. New fault kinds are exactly `FaultKind1b`, and new kinds exactly `ComponentKind1b`. A rename needs a note in this spec. |
| 26 | Bump `engineVersion()` once (`EngineVersionRule`). The legacy guard still holds, because the version string is not part of `SimResult`. |
| 27 | Unchanged. Do not touch `apps/web/src/contracts/**`. INT-C-2 collapses `AnyFaultKind`/`AnyMetricKey` into the generated unions. |
| INT table | Point to the integration plan (INT-1b-1 … 6 are mapped there). |

## 12. Not decided here (owner input wanted)

See the "Open questions" section of the integration plan. None of them blocks the feature
branches.
