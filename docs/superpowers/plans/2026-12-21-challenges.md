# Challenges Implementation Plan (sub-project 5)

> **For agentic workers:** REQUIRED SUB-SKILL: use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task by task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Real challenge play on top of the sub-project 3 Lab. It adds:

- a challenge list with filters;
- a brief with modes;
- an attempt workspace in the Lab;
- engine-graded runs mapped to stars and score;
- progressive hints;
- attempt history with best results and diffs;
- level unlocking through exit challenges;
- the "Where did it break?" diagnosis quiz;
- the contracts sub-projects 4 and 6 connect to later.

**Architecture:** everything new lives in `apps/web/src/features/challenges/`. The parts are:

- `model/`: pure TypeScript.
- `content/`: server-only readers.
- `store/`: a `ChallengeAttemptStore` interface with an IndexedDB adapter (`sd-challenges`) and a
  memory fake.
- `list/`, `brief/`, `lab/`: React.
- `contracts.ts`: what other sub-projects import.

The Lab gets one optional `extension` prop and one optional context (`LabExtensionContext`), which
`GoalsStrip` and `Verdict` read. With no extension, the Lab behaves byte for byte as on
`release/v1`. Grading stays the engine's: the run already returns a `Verdict` for the challenge's
goals plus the budget goal (sub-project 3, `run-design.ts`). This plan maps that verdict to stars
and score.

**Tech stack:** unchanged from `docs/superpowers/plans/2026-10-20-app-lab.md` ("Pinned dependency
versions"). **This plan adds no dependency.** `package.json` and `pnpm-lock.yaml` are not touched,
which keeps the parallel branches free of lockfile conflicts.

**Spec:** `docs/superpowers/specs/2026-12-21-challenges-design.md`

**Contracts:** `docs/superpowers/specs/2026-12-23-cross-contracts.md` (§11.2 amends this plan; see "Contracts amendments" below), `apps/web/src/contracts/**`

**Previous plans (style, APIs):** `docs/superpowers/plans/2026-10-20-app-lab.md`,
`docs/superpowers/plans/2026-10-20-content-format.md`

**Feature checklist:** `docs/feature-parity.md`, rows marked 5. The mapping is at the end of this
plan.

**Branch:** `feat/sp5-challenges`, from `release/v1` (7e0518e). The PR targets `release/v1`.

## Contracts amendments (2026-12-23)

This plan adopts `docs/superpowers/specs/2026-12-23-cross-contracts.md` (§11.2) and the shared
types in `apps/web/src/contracts/**`. **Where this section and a task below disagree, this section
wins.** `src/contracts/**` is never edited from this branch. If a contract must change, stop and
report.

**Owner answers to the open contract questions:**

- Counters (`ModeRecord.attempts`) merge by the maximum across devices.
- Unlocking trusts the browser's grade.
- Only `draft` carries a status label ("Bản nháp"). Every status is listed. All authored challenges
  are `draft` today, so their rows and briefs show the pill.

| Task | Amendment |
|---|---|
| Global | Shared types come from `@/contracts`. Spec §11 now points to the contracts spec. The INT-5-* table at the end is replaced by pointers to the integration plan (`docs/superpowers/plans/2026-12-23-integration.md`, INT-C-*). |
| 1 | `contracts.ts` re-exports `AttemptGrade`, `Stars`, `AttemptSubmission`, `LeaderboardClient`, `ChallengeRules`, `AttemptService` and `ChallengeRecord`/`ModeRecord` from `@/contracts`, and exports the module's own helpers (`challengeHref`, `ChallengeBadge`, `submissionFromAttempt`, `createChallengeRules`). **Deleted:** `ChallengeProgressSource`, `LessonProgressReader`, `ReviewScoreSource`, `LeaderboardSubmission`, `AttemptContext`. The provider is `ChallengesProvider({ store?, progress?, attempts?, leaderboard?, reviewPolicy? })`: `progress: ProgressStore` (default `attemptDerivedProgress(store)`), `attempts: AttemptService \| null` (default `null`), `leaderboard: LeaderboardClient \| null` (default `null`), and the branch-only `reviewPolicy: "assume-met" \| "snapshot"` (default `"assume-met"`; INT-C-4 flips it). `useProgressSnapshot()` reads `progress` (load plus subscribe). |
| 3 | The heading constant is `CHALLENGE_HEADINGS` typed `HeadingTable["challenge"]` (roles `scenario`, `outcome`, `hints`). |
| 4 | `STAR_RULE = { bonusRatio: 0.8 } satisfies StarRule`, and `BONUS_RATIO = STAR_RULE.bonusRatio`. `AttemptGrade` is the contract type. |
| 6 | Add `challengeRecordFromAttempts(challengeId, attempts, hintIds, updatedAt): ChallengeRecord` (pure; one `ModeRecord` per mode from `betterAttempt`; `attempts` = count per mode; `firstPassedAt` = the earliest passed `createdAt`). Test: folding it into an empty snapshot gives `challengePassed` equal to `summarize().passed`. |
| 7 | `challengeLock(levelId, levels, snapshot, selectors, reviewPolicy)`. `selectors` = `Pick<ProgressSelectors, "challengePassed" \| "reviewMet" \| "doneLessonIds" \| "bestStars">`. The branch implements them locally in `model/progress-selectors.ts` against the contract types (INT-C-4 swaps in sp4's `ProgressSelectors`). The tests build `ProgressSnapshot`s, not callbacks. `prereqState` reads `selectors.doneLessonIds(snapshot)`. |
| 8, 9 | The hint log keeps `runsSinceLast`/`runsBefore` locally for pacing (`sd-challenges` `hints` store). A reveal also calls `progress.apply({ type: "challenge", record }, "hint.revealed")` with `hintsRevealed` updated. Add `store/attempt-derived-progress.ts`: `attemptDerivedProgress(store): ProgressStore` (`backend: "memory"`, `persistent` = the attempt store's). Its `load` folds `summaries()` and hint logs through `challengeRecordFromAttempts`. Its `apply`/`merge` write nothing (the attempt store already holds the data) and notify subscribers with a fresh `load()`. `reset` resets attempts and hints. It passes the read half of sp4's progress contract, re-implemented locally as `store/progress-port.contract.ts` against `@/contracts` types: `load` never rejects, subscribe and unsubscribe, idempotent `apply`, and the snapshot has `formatVersion: 1` with empty `lessons`/`levelReviews`. |
| 10 | The list's passed state and stars come from `useProgressSnapshot()` through the local selectors. History stays on the attempt store. Rows and briefs show the "Bản nháp" pill on `draft` only (`StatusPolicy`). |
| 13 | Host shape per contracts §6. The prop is `extensions?: ReactNode` (`LabAppExtensionProps`). `lab-extension.ts` exposes `LabExtensionHost`, `useLabExtension(contribution)` (registers by `id`, replaces on re-register, removes on unmount) and `useLabExtensions(): LabExtensionList` (sorted by `order`). `GoalsStrip` renders every `goalsExtra` in order. `Verdict` renders every `verdictTag` and `verdictActions` in order and only the lowest-order `verdictScore`, and chains `onWhy` (each handler's `next` calls the following one, the last `next` is `showWhy`). `dropStartQuery` in `LabApp.tsx` deletes every key of `const START_KEYS = ["template","challenge","mode","attempt","lesson","v"] as const satisfies readonly LabStartQueryKey[]`. The regression snapshot is unchanged. |
| 14 | Refactor `lab/page.tsx` to `const resolvers: LabStartResolver[] = [challengeStart, templateStart]` (`challengeStart` wraps `loadChallenge` + `designFromChallenge` + the localized name; `templateStart` returns null, because templates are built on the client once the component list is known, so `template` stays a prop). This is behaviour-preserving: the existing e2e passes unchanged. `attempt` is read through `LabStartQuery`. The resolvers live in `src/features/challenges/lab/start.ts` (`challengeStart`) and next to the page (the list). `extensions` (not `extension`) receives the challenge extension. |
| 15 | After each official attempt: `progress.apply({ type: "challenge", record: challengeRecordFromAttempts(...) }, passed ? "challenge.passed" : "challenge.attempted")`. When `attempts` is set, also `attempts.submit(submissionFromAttempt(a))` (fire and forget; a failure toasts). It is `null` on this branch, so a unit test with a fake service covers it. |
| 19 | `submissionFromAttempt(a): AttemptSubmission` with exactly the contract's fields (graph only, `modeId`, `hintsUsed`, `claimed`). A type test asserts that it has no `workload`, `faults`, `seed` or `calibration`. **Delete** `attemptContext` (the tutor builds context on the server, contracts §7). Add `model/rules.ts`: `createChallengeRules(entries: { challenge: Challenge; contentHash: string }[]): ChallengeRules`. It is pure and server-safe (no `"use client"`, no DOM, no `node:` import), built on `officialCheck`'s graph parts (locked, limits, overrides) and `designFromChallenge`'s scenario merge. Tests: every mode's reference passes and every naive fails through `@sd/sim/node` with `buildChallengeInput` + `challengeGoals`; a calibration or per-node override gives `attempt.overrides`; a changed locked node gives `attempt.locked`; too many nodes gives `attempt.limits`; `get` never returns `reference`/`naive`. A server-only `loadChallengeRules()` in `content/rules-server.ts` builds it from `content/` for later use (INT-C-13). |

## Rulings on spec ambiguities

Each ruling is what this plan implements. Rulings marked **(owner)** are owner decisions, and the
reply that delivered this plan lists them with their recommended default. The owner can overturn
any ruling before Task 1.

| # | Topic | Ruling |
|---|---|---|
| R1 | Star scale **(owner)** | 3 stars. ★ = every challenge goal met but over budget. ★★ = passed (goals and budget). ★★★ = passed and `costPerMonth <= 0.8 × budgetPerMonth`. The engine's `verdict.stars` (0–5) is not shown anywhere. `BONUS_RATIO = 0.8` is one constant in `model/grade.ts` |
| R2 | Score **(owner)** | `score` = the engine's `verdict.score`, the share of goals met including budget (0–100, rounded). It is not cost-weighted |
| R3 | Hints **(owner)** | Revealed in order. `h1` is available any time. `h(n+1)` needs `h(n)` revealed plus ≥ 1 graded run of the challenge since then. Hints never cost stars. The count is stored on each attempt and shown |
| R4 | What is recorded **(owner)** | Every **official** graded run is recorded automatically as an attempt. There is no "save attempt" button. Retention per challenge and mode is the best attempt plus the latest 50 |
| R5 | Changed scenario **(owner)** | Not locked. The run is graded and tagged "Practice run (not counted)" with the first reason, and is not recorded. A "Restore challenge conditions" button puts the scenario back in one undoable step |
| R6 | Lesson prerequisites **(owner)** | Soft: shown with ticks, and a confirm dialog on Start when any is not done. `PREREQ_POLICY = "soft"` in `model/unlock.ts`. The level gate (exit challenge) is hard |
| R7 | "Passed" for progress **(owner)** | The primary mode passed: the exit mode for a level's exit challenge, otherwise `modes[0]` |
| R8 | Result display **(owner)** | The verdict strip (design 7A), extended through the score slot (design-system §7.3). No modal |
| R9 | Diagnosis quiz **(owner)** | Shown on failed official runs only. Skippable. Recorded on the attempt. It never changes stars or score |
| R10 | Difficulty filter **(owner)** | Derived from the level (L0–L1 easy, L2–L4 medium, L5–L6 hard) until content has `difficulty` (INT-5-8) |
| R11 | Storage **(owner)** | Its own IndexedDB database `sd-challenges` v1 (`attempts`, `hints`, `meta`). `sd-lab` keeps version 1 |
| R12 | Markdown **(owner)** | Its own small parser (paragraphs, lists, bold, code) rendered as React elements. No dependency, no `dangerouslySetInnerHTML` |
| R13 | Workspace coach **(owner)** | 4 steps on the first attempt, replayable from the attempt panel. The Help menu entry is INT-5-10 |
| R14 | Stale content | An attempt whose `contentHash` differs from the current one still counts and is labelled "graded on an earlier version". `STALE_COUNTS = true` |
| R15 | Content hash | The first 12 hex characters of `sha256` over the raw bytes of `challenge.json` (`node:crypto`, server only) |
| R16 | Solutions | `reference` and `naive` are removed on the server by building `PublicChallenge` from an allow-list of fields, never by deleting keys |
| R17 | Official check fields | `workload` (deep equal after the mode override, using the same merge as `designFromChallenge`), faults (multiset of `kind\|target\|atMs`), `durationMs`, `seed`, `calibration` (deep equal to `start.calibration ?? {}`), locked nodes (kind, config, replicas equal to start), limits (`maxNodes`, `maxInstances`, `allowedKinds`). The reasons are codes `challenges.official.<field>` |
| R18 | Mode switch | One `design.apply` step. It replaces `workload`, `faults` and `challenge` (mode, goals with the new budget) and keeps the nodes, edges, groups, calibration, duration and seed. The step is undoable |
| R19 | Attempt ids | `${createdAt.toString(36)}-${crypto.randomUUID().slice(0, 8)}`. Sorting them as strings sorts by time |
| R20 | Best attempt | `betterAttempt(a, b)`: passed, then stars, then score, then lower cost, then earlier `createdAt` |
| R21 | Cross-tab | The IndexedDB adapter posts `{ type: "changed" }` on `BroadcastChannel("sd-challenges")` after each write. `subscribe` listens to both local writes and the channel |
| R22 | Lab data | The Lab page passes `PublicChallenge` for the challenge in the query or the draft, and for every playable challenge (folder plus ready kinds), so a draft or saved design with `design.challenge` gets its extension. It is the locale's prose only. The budget is under 50 KB |
| R23 | Opening an attempt | `?attempt=<id>`. The extension reads the attempt from the store after mount, checks that its `challengeId` and `mode` match, and `replace`s the graph (nodes with positions from `designFromChallenge`'s column layout, then the existing auto-layout command if available). It drops the query like `dropStartQuery` |
| R24 | Evidence shuffle | `mulberry32(input.seed * 2654435761 >>> 0)`. It is the same PRNG as the Lab's random fault (app-lab R20), copied into the module rather than imported, so neither module depends on the other's internals |
| R25 | i18n | Every new key sits under `challenges.*`. Sub-namespaces are `list`, `brief`, `modeCard`, `rules`, `attempt`, `official`, `result`, `hints`, `history`, `diff`, `quiz`, `coach`, `lock`, `status`, `stars`, `storage`. Existing keys are reused read-only. Both catalogs are written separately in natural language |
| R26 | Commit messages | Given in each task. No attribution trailers (owner rule) |
| R27 | Contract defaults | Counters merge by max across devices; unlocking trusts the browser; only `draft` shows a status pill (owner, 2026-12-23) |

## Global Constraints

- **Every command runs in the dev container:** `./dev <command>`. Do not start the `web` compose
  service on port 3000 from this worktree. E2E runs use `next start` inside `./dev`, as
  `pnpm test:web` does.
- `sim-core`, `sim-wasm`, `@sd/sim`, `@sd/content` and `content/**` do not change.
- **No cross-module wiring.** The module never imports code from sub-projects 4, 6 or 7 or from
  engine 1b branches. It reads release/v1 code (`src/lab/**`, `src/shell/**`, `src/learn/gating.ts`
  types, `src/content/load.ts`) read-only. Every connection to another sub-project is an INT task
  at the end of this plan and is **not executed here**.
- **Shared files change only additively** (see "Shared files" below). With no extension, the Lab's
  DOM, behaviour and visual baselines are unchanged. Task 13 adds a regression test for this.
- All user-facing text comes from the catalogs under `challenges.*`. ESLint
  `i18next/no-literal-string` stays clean.
- TypeScript `strict` and `noUncheckedIndexedAccess`. No `any`.
- The app calls no external service. `packages/sim/test/no-external-calls.test.ts` keeps scanning
  `apps/`.
- Before each commit: `./dev pnpm --filter @sd/web lint && ./dev pnpm --filter @sd/web typecheck && ./dev pnpm --filter @sd/web test`.
- A phase ends green on `./dev pnpm test:web`.

## Review Focus

1. **Grading is the engine's.** Stars and score derive only from `verdict` plus `metrics`. The
   bonus agrees with the engine's `grade` (Task 4).
2. **No solution leaks.** `reference` and `naive` never reach a client component, an RSC payload or
   the HTML (Tasks 2, 20).
3. **Official runs.** No field of the scenario can change without the run being tagged practice
   (Task 5).
4. **Shared Lab files.** The Lab without an extension is unchanged, and the hooks are optional and
   minimal (Task 13).
5. **Store robustness.** Damaged records are skipped. Pruning never deletes the best attempt.
   Cross-tab updates arrive (Task 9).
6. **Accessibility.** Stars and status are never colour or icon alone. The quiz and the hints sheet
   manage focus (Tasks 16, 17, 21).

## Shared files (every file outside the module this plan touches)

| File | Task | Change |
|---|---|---|
| `apps/web/src/lab/run/lab-extension.ts` | 13 | **New.** `LabExtensionContext` (default `null`) and `useLabExtension()` |
| `apps/web/src/lab/LabApp.tsx` | 13 | Optional prop `extensions?: React.ReactNode` inside `LabExtensionHost`; `dropStartQuery` deletes every `LabStartQueryKey` |
| `apps/web/src/lab/run/GoalsStrip.tsx` | 13 | Renders `ext?.goalsExtra` after the goal chips |
| `apps/web/src/lab/run/Verdict.tsx` | 13 | Renders `ext?.verdictScore`, `ext?.verdictTag` and `ext?.verdictActions`. `ext?.onWhy(showWhy)` wraps the "Hỏng ở đâu?" click when present |
| `apps/web/app/[locale]/(shell)/lab/page.tsx` | 14 | Start-resolver refactor (`[challengeStart, templateStart]`), loads playable `PublicChallenge`s, reads `attempt`, passes `extensions` |
| `apps/web/app/[locale]/(shell)/challenges/page.tsx` | 10 | Renders `ChallengeList` (route owned by this sub-project) |
| `apps/web/app/[locale]/(shell)/challenges/[id]/page.tsx` | 11 | **New** route |
| `apps/web/messages/vi.json`, `apps/web/messages/en.json` | 1, and each UI task | Keys inside `challenges` only |
| `apps/web/src/i18n/same-in-both.ts` | as needed | Appended entries only |
| `apps/web/e2e/challenges-*.spec.ts` | 20, 21 | **New** files. The existing e2e files are not edited |
| `docs/feature-parity.md` | 22 | Appended section "Sub-project 5 delivery" |
| `docs/perf/challenges.md` | 21 | **New** |
| `README.md` | 22 | One line in "App" |

Read-only imports from release/v1 (no edits): `@/content/load`, `@/lab/model/from-challenge`,
`@/lab/run/failure-cause`, `@/lab/run/Verdict` (`goalLabel`), `@/lab/format`, `@/lab/labels`,
`@/lab/store/LabStores`, `@/lab/model/sim-input`, `@/learn/learn-data` (release/v1 code, read for
titles and readiness), `@/engine/EngineProvider`, `@/shell/CoachBubble`, `@/shell/command-registry`, `@/shell/search` (the text folding function),
`@/ui/*`, `@/i18n/*`.

## File Map (module)

| Path | Responsibility |
|---|---|
| `src/features/challenges/contracts.ts` | Every type and function other sub-projects may import (spec §11) |
| `src/features/challenges/types.ts` | `PublicChallenge`, `PublicMode`, `Attempt`, `AttemptGrade`, `HintLog`, `ChallengeSummary`, `Block`, `Inline` |
| `src/features/challenges/ChallengesProvider.tsx` | Context with the store, `LessonProgressReader`, `ReviewScoreSource` and `LeaderboardClient \| null`, plus local defaults |
| `content/public.ts` (server only) | `loadPublicChallenge`, `loadPublicChallenges`, `publicStub`, `contentHash` |
| `content/prose.ts` (server only) | `parseChallengeProse(md) → { title, scenario, outcome, hints }` |
| `ui/Prose.tsx` | Renders `Block[]` and `Inline[]` |
| `model/grade.ts` | `gradeAttempt`, `BONUS_RATIO` |
| `model/official.ts` | `canonicalScenario`, `officialCheck`, `restoreConditions` |
| `model/best.ts` | `betterAttempt`, `prune`, `summarize`, `primaryMode` |
| `model/unlock.ts` | `challengeLock`, `prereqState`, `PREREQ_POLICY` |
| `model/hints.ts` | `nextHint`, `canReveal` |
| `model/diff.ts` | `diffGraphs`, `metricDeltas` |
| `model/diagnosis.ts` | `buildQuiz`, `mulberry32` |
| `model/mode-switch.ts` | `switchMode(design, challenge, modeId)` |
| `model/conditions.ts` | `modeConditions(mode) → ConditionCode[]` (faults and workload changes as codes) |
| `model/submission.ts` | `submissionFromAttempt`, `attemptContext` |
| `store/attempt-store.ts` | Interface and the shared contract test suite (`describeAttemptStore`) |
| `store/memory-store.ts` | Memory fake |
| `store/idb-store.ts` | IndexedDB adapter (`sd-challenges`) |
| `store/hooks.ts` | `useSummaries`, `useAttempts`, `useHintLog`, `challengeProgress` |
| `list/ChallengeList.tsx`, `list/filters.ts` | List page body and pure filtering |
| `brief/Brief.tsx`, `brief/ModeCards.tsx`, `brief/History.tsx`, `brief/DiffView.tsx`, `brief/StartButton.tsx` | Brief page |
| `lab/ChallengeLabExtension.tsx` | Mounts the context value, recorder, panels and coach |
| `lab/AttemptBar.tsx`, `lab/HintsPanel.tsx`, `lab/AttemptsPanel.tsx`, `lab/ResultSlot.tsx`, `lab/DiagnosisQuiz.tsx`, `lab/Coach.tsx`, `lab/use-recorder.ts` | Lab pieces |
| `ui/Stars.tsx`, `ui/StatusPill.tsx`, `ui/ChallengeBadge.tsx` | Shared bits within the module |

## Phases and tasks

1. **Foundations** (Tasks 1–9): types, server data, prose, pure models, store.
2. **Pages** (Tasks 10–12): list, brief, history and diff.
3. **Lab attempt** (Tasks 13–18): hooks, attempt bar, recording and result, hints, quiz, coach.
4. **Contracts and polish** (Tasks 19–22): contract helpers, e2e, a11y, visual, perf, docs.

---

## Phase 1: Foundations

### Task 1: Module skeleton, types, contracts and provider

**Files:**
- Create: `apps/web/src/features/challenges/{types.ts,contracts.ts,ChallengesProvider.tsx,ChallengesProvider.test.tsx}`
- Modify: `apps/web/messages/{vi,en}.json` (`challenges.storage.*`, `challenges.status.*`, `challenges.stars.*`)

**Interfaces:**
- Produces: the types in spec §3.1, §7, §9 and §11, exactly as written there. It also produces
  `ChallengesProvider({ store?, lessons?, review?, leaderboard?, children })` and
  `useChallenges() → { store, lessons, review, leaderboard }`.
- Local defaults:
  - `lessons = { doneLessonIds: async () => [], subscribe: () => () => {} }`;
  - `review = { reviewMet: async () => true }`;
  - `leaderboard = null`;
  - `store` = the IndexedDB adapter (Task 9). Until Task 9 lands, the memory fake.

- [ ] **Step 1: Write the failing test.** `ChallengesProvider.test.tsx` (jsdom):
  - Without props, `useChallenges()` returns `leaderboard === null`, `await lessons.doneLessonIds()`
    equals `[]` and `await review.reviewMet("L0")` is `true`.
  - With an injected fake store, the hook returns it.
  - Outside the provider, the hook throws a clear error.
- [ ] **Step 2: Run it and see it fail.**
  `./dev pnpm --filter @sd/web exec vitest run src/features/challenges/ChallengesProvider.test.tsx`
  Expected: FAIL (module not found).
- [ ] **Step 3: Implement** the types, `contracts.ts` (re-exports types, and declares
  `ChallengeProgressSource`, `LessonProgressReader`, `ReviewScoreSource`, `LeaderboardClient`,
  `LeaderboardSubmission` and `AttemptContext`) and the provider. Catalog keys:
  - `challenges.storage.local`: vi "Lần thử được lưu trên trình duyệt này", en "Attempts are saved in this browser";
  - `challenges.status.{new,tried,passed}`: vi "Chưa thử" / "Đã thử" / "Đã qua", en "Not started" / "Tried" / "Passed";
  - `challenges.stars.label`: vi "{n}/3 sao", en "{n, plural, one {# of 3 stars} other {# of 3 stars}}".
- [ ] **Step 4: Run it and see it pass.** Then run lint, typecheck and the unit tests.
- [ ] **Step 5: Commit.** `feat(challenges): module skeleton, contracts with sub-projects 4 and 6, provider with local defaults`

### Task 2: Public challenge data on the server (no solutions)

**Files:**
- Create: `apps/web/src/features/challenges/content/{public.ts,public.test.ts}`

**Interfaces:**
- Consumes: `loadChallenge`, `loadCurriculum` and `challengeFolders` from `@/content/load`
  (read-only), and `designFromChallenge` (for the normalized `start`).
- Produces:
  - `contentHash(bytes: Uint8Array) → string` (R15);
  - `loadPublicChallenge(id, locale) → PublicChallenge | PublicChallengeStub | null`;
  - `loadPlayableChallenges(locale) → PublicChallenge[]`;
  - `exitModes(curriculum) → Map<challengeId, mode>`.

- [ ] **Step 1: Write the failing tests.**
  - `c-l0-first-launch` (vi):
    - modes `["standard","tight-budget","chaos"]` with budgets `[300,210,500]`;
    - `lockedNodes` `["users"]`;
    - `exit` `null`;
    - `contentHash` matches `/^[0-9a-f]{12}$/` and equals `contentHash(readFileSync(...))`.
  - `c-l0-exit-coffee-shop` has `exit` `{ mode: "standard" }` (from `levels.json`).
  - **Leak test:** `JSON.stringify(pub)` contains neither `"reference"` nor `"naive"`. A recursive
    key walk finds neither key. The serialized object does not contain the reference graph's
    distinguishing value: for `c-l0-size-from-estimate`, the `"readReplicas":2` that only the
    reference has.
  - A roadmap id (in the curriculum, no folder) returns a stub with `readiness: "waiting"`.
  - `../../package` and an unknown id return `null`.
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement** with an allow-list builder (R16). Title, scenario, outcome and hints
  come from Task 3's parser. **Order:** do Task 3 (Steps 1–5) before this step. Task 3 has no
  dependency on this task.
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit.** `feat(challenges): public challenge data built on the server from an allow-list, so reference and naive designs never reach the browser; content hash`

### Task 3: Prose parser and renderer

**Files:**
- Create: `apps/web/src/features/challenges/content/{prose.ts,prose.test.ts}`, `apps/web/src/features/challenges/ui/{Prose.tsx,Prose.test.tsx}`

**Interfaces:**
- `parseChallengeProse(md: string, locale: "vi" | "en") → { id; title; scenario: Block[]; outcome: Block[]; hints: { id; text: Inline[] }[] }`.
- `Block = { type: "p"; children: Inline[] } | { type: "ul"; items: Inline[][] }`.
- `Inline = { type: "text" | "strong" | "code"; value: string }`.
- Section headings come from content spec §5: `Bối cảnh`/`Scenario`, `Mục tiêu`/`Outcome`,
  `Gợi ý`/`Hints`.

- [ ] **Step 1: Write the failing tests.**
  - Parse `content/challenges/c-l0-first-launch/en.md`:
    - title "Opening a small online shop";
    - the scenario has 2 paragraphs and 1 list of 3 items, and the first item starts with
      `strong("standard")`;
    - the hints have ids `["h1","h2","h3"]`, and the bold id prefix is stripped from the text.
  - Robustness: HTML in the input stays text (`<script>` becomes a text inline); unknown headings
    are ignored; a missing section gives `[]`.
  - `Prose.test.tsx` renders `<strong>` and `<code>`, and has no `dangerouslySetInnerHTML` (the
    rendered DOM's text contains `<script>` literally).
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement.** The parser is line-based: front matter between `---` lines, `## `
  headings, `- ` list items, blank-line paragraphs, and inline `**…**` and `` `…` ``.
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit.** `feat(challenges): parse challenge prose (scenario, outcome, keyed hints) into data rendered by React, no HTML injection`

### Task 4: Grade to stars and score

**Files:**
- Create: `apps/web/src/features/challenges/model/{grade.ts,grade.test.ts}`

**Interfaces:**
- `gradeAttempt(input: { verdict: Verdict; metrics: Pick<Metrics,"costPerMonth">; budgetPerMonth: number }) → AttemptGrade`;
- `BONUS_RATIO = 0.8`.

- [ ] **Step 1: Write the failing tests.**

```ts
const v = (goals: [string, boolean][], score: number) =>
  ({ passed: goals.every(([, p]) => p), score, stars: 0, goals: goals.map(([id, passed]) => ({ id, passed, measured: 1 })) }) as Verdict;

it("all goals, within budget, cost at 80 % → 3 stars", () => {
  expect(gradeAttempt({ verdict: v([["fast", true], ["budget", true]], 100), metrics: { costPerMonth: 240 }, budgetPerMonth: 300 }))
    .toEqual({ passed: true, score: 100, stars: 3, goalsMet: true, withinBudget: true, bonus: true });
});
it("passed above 80 % of the budget → 2 stars", () => { /* cost 241 → stars 2, bonus false */ });
it("goals met, over budget → 1 star, not passed", () => { /* budget false → stars 1, passed false */ });
it("a goal missed → 0 stars even within budget", () => { /* fast false → stars 0 */ });
it("no budget goal in the verdict is treated as within budget", () => {});
```

  Engine agreement (`@sd/sim/node`): run `c-l0-first-launch`'s reference graph for the standard mode
  (built in the test from `challenge.json`, which is allowed in tests) and grade it with
  `sim.grade(run, [...goals, budget, { id: "bonus", metric: "costPerMonth", op: "<=", value: 0.8 * 300 }])`.
  Assert that `gradeAttempt(...).bonus === verdict.goals.find(g => g.id === "bonus").passed`. Do
  the same for a design whose cost sits exactly at `0.8 × budget`, built by reading the per-node
  cost, if one exists. Otherwise assert the boundary with synthetic metrics.
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement** (pure, about 25 lines).
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit.** `feat(challenges): engine verdict to 3 stars and score (goals, budget, bonus at 80 % of budget), checked against the engine's grade`

### Task 5: Official runs and restoring conditions

**Files:**
- Create: `apps/web/src/features/challenges/model/{official.ts,official.test.ts,mode-switch.ts,mode-switch.test.ts,conditions.ts,conditions.test.ts}`

**Interfaces:**
- `canonicalScenario(pc: PublicChallenge, mode: string) → { workload; faults; durationMs; seed; calibration }` (via the same merge as `designFromChallenge`);
- `officialCheck(input: SimInput, pc: PublicChallenge, mode: string) → { official: boolean; reasons: OfficialReason[] }`, where `OfficialReason = "workload" | "faults" | "duration" | "seed" | "calibration" | "locked" | "limits" | "mode"`;
- `restoreConditions(design: Design, pc, mode) → Design`;
- `switchMode(design, pc, modeId) → Design | null` (R18);
- `modeConditions(mode, start) → { faults: { kind; target; atMs }[]; workload: { key; from; to }[] }`.

- [ ] **Step 1: Write the failing tests.** Start from `designFromChallenge(challenge, "standard")`
  plus the reference-like user graph, and `buildSimInput` from `@/lab/model/sim-input`.
  - The untouched scenario is official.
  - Each of the following yields exactly its reason:
    - `baseRps` changed;
    - a fault added, removed or moved by 100 ms;
    - the faults reordered (still official);
    - `durationMs` 12 000;
    - `seed` 2;
    - a calibration override;
    - a locked node's config changed (by editing the input directly);
    - `maxNodes` exceeded;
    - a disallowed kind.
  - `restoreConditions` makes every case except locked and limits official again and keeps the
    graph.
  - `switchMode(d, pc, "chaos")` sets chaos faults and goals with budget 500, keeps the nodes and
    edges, and returns `null` for an unknown mode.
  - `modeConditions` for chaos lists 2 faults with their times; tight-budget lists none.
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement.** The deep-equal is a small structural compare (sorted keys, numbers
  compared with `===`).
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit.** `feat(challenges): official-run check over every scenario field, restore conditions, mode switch that keeps the graph`

### Task 6: Best attempt, retention, summaries

**Files:**
- Create: `apps/web/src/features/challenges/model/{best.ts,best.test.ts}`

**Interfaces:**
- `betterAttempt(a, b) → Attempt` (R20);
- `prune(attempts: Attempt[], keepLatest = 50) → { keep: Attempt[]; drop: string[] }` (per challenge and mode; never drops the best);
- `primaryMode(pc: { modes: { id }[]; exit: { mode } | null }) → string` (R7);
- `summarize(challengeId, attempts, primary) → ChallengeSummary`.

- [ ] **Step 1: Write the failing tests.**
  - Comparator ordering, one case per tie-break level.
  - `prune` of 60 attempts where the best is the oldest keeps 51 and includes the best.
  - The summary `passed` follows the primary mode only. A pass of `chaos` alone gives
    `passed: false` but `bestStars` from chaos.
  - `bestStars` is the maximum over modes.
- [ ] **Step 2: Run them and see them fail.** **Step 3: Implement.** **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit.** `feat(challenges): best attempt per mode, retention that never drops the best, summaries with the primary mode as passed`

### Task 7: Lock rules and prerequisites

**Files:**
- Create: `apps/web/src/features/challenges/model/{unlock.ts,unlock.test.ts}`

**Interfaces:**
- `challengeLock(levelId, levels: { id; exitCheck: { challenge; mode } | null }[], passedModes: (challengeId) => string[], reviewMet: Record<string, boolean>) → { locked: false } | { locked: true; byLevel: string }`;
- `prereqState(prereqs: string[], done: ReadonlySet<string>) → { done: string[]; missing: string[]; mustConfirm: boolean }`;
- `PREREQ_POLICY: "soft" | "hard" = "soft"`.

- [ ] **Step 1: Write the failing tests.**
  - L0 is always open.
  - L1 is locked by L0 until `c-l0-exit-coffee-shop` has `standard` passed. Passing `chaos` only
    does not open it.
  - A false `reviewMet["L0"]` keeps L1 locked.
  - L3 reports `byLevel: "L0"` when L0 is the first gate not passed.
  - Soft policy: `mustConfirm` is true when anything is missing. With `"hard"` (test-only override
    parameter), the result is `{ locked }` instead.
- [ ] **Steps 2–4** as usual.
- [ ] **Step 5: Commit.** `feat(challenges): level gate by exit challenge mode, soft lesson prerequisites behind one policy constant`

### Task 8: Hint progression

**Files:**
- Create: `apps/web/src/features/challenges/model/{hints.ts,hints.test.ts}`

**Interfaces:**
- `canReveal(log: HintLog, hintIds: string[]) → { next: string | null; allowed: boolean; reason: "none-left" | "run-first" | null }`;
- `afterRun(log) → HintLog` (increments `runsSinceLast`);
- `reveal(log, id, at) → HintLog` (resets `runsSinceLast`, records `runsBefore`).

- [ ] **Step 1: Write the failing tests.**
  - An empty log allows `h1`.
  - After revealing `h1`, `h2` is not allowed (`run-first`); after `afterRun` it is.
  - Revealing out of order throws.
  - After `h3`: `next: null`, `none-left`.
- [ ] **Steps 2–4.**
- [ ] **Step 5: Commit.** `feat(challenges): hints revealed in order, the next one after a run`

### Task 9: Attempt store: contract suite, memory fake, IndexedDB adapter, hooks

**Files:**
- Create: `apps/web/src/features/challenges/store/{attempt-store.ts,attempt-store.contract.ts,memory-store.ts,memory-store.test.ts,idb-store.ts,idb-store.test.ts,hooks.ts,hooks.test.tsx}`
- Modify: `apps/web/src/features/challenges/ChallengesProvider.tsx` (default store becomes `idbAttemptStore`)

**Interfaces:**
- `ChallengeAttemptStore` (spec §11.1);
- `describeAttemptStore(name, make: () => Promise<ChallengeAttemptStore>)`: one suite run against
  both adapters;
- `memoryAttemptStore(primary: (id) => string)`;
- `idbAttemptStore(primary)`;
- hooks: `useSummaries()`, `useSummary(id)`, `useAttempts(id, mode?)`, `useHintLog(id)`;
- `challengeProgress: ChallengeProgressSource`.

- [ ] **Step 1: Write the failing contract suite.** It covers:
  - add then list (newest first, filtered by mode);
  - `getAttempt`;
  - pruning through `prune` (Task 6);
  - `resetAttempts` (per mode and whole challenge);
  - `summaries` built through `summarize`;
  - hints `reveal` and `afterRun` persisted;
  - `resetHints`;
  - `subscribe` fires after every write and the unsubscribe stops it.

  IndexedDB-only cases (`fake-indexeddb/auto`):
  - a damaged record (wrong types) is skipped by `listAttempts` and `summaries`;
  - the database is named `sd-challenges` at version 1 with stores `attempts`, `hints` and `meta`;
  - a second adapter instance receives a `BroadcastChannel` change (R21; Node 24 has
    `BroadcastChannel`);
  - an open failure rejects with a typed error and does not poison the next call (like `openLabDb`).
- [ ] **Step 2: Run it and see it fail.**
- [ ] **Step 3: Implement.** `idb` is already a dependency. Validation uses `zod` (already a
  dependency) with a schema per record. Hooks use `useSyncExternalStore` over a small cache
  refreshed on `subscribe`.
- [ ] **Step 4: Run it and see it pass.** Include a smoke timing: 100 `addAttempt` calls, median
  under 10 ms (fake-indexeddb). The timing is logged, not asserted.
- [ ] **Step 5: Commit.** `feat(challenges): attempt store behind an interface (IndexedDB sd-challenges and a memory fake share one contract suite), cross-tab updates, hooks`

**Phase 1 gate:** `./dev pnpm --filter @sd/web lint && ./dev pnpm --filter @sd/web typecheck && ./dev pnpm --filter @sd/web test`.

---

## Phase 2: Pages

### Task 10: Challenge list with filters

**Files:**
- Create: `apps/web/src/features/challenges/list/{ChallengeList.tsx,ChallengeList.test.tsx,filters.ts,filters.test.ts,list-data.ts}`, `apps/web/src/features/challenges/ui/{Stars.tsx,StatusPill.tsx,ChallengeBadge.tsx}`
- Modify: `apps/web/app/[locale]/(shell)/challenges/page.tsx`, `apps/web/messages/{vi,en}.json` (`challenges.list.*`, `challenges.lock.*`)

**Interfaces:**
- `listData(locale) → ListLevel[]` (server). It reuses `learnLevels` from `@/learn/learn-data`
  read-only for titles, readiness and prerequisites, and adds `concepts` (the union of the
  prerequisite lessons' concepts), `difficulty` (R10) and `exitMode`.
- `filterChallenges(levels, query: { q; level; status; readiness; concept; difficulty }, summaries) → ListLevel[]` (pure; folding from `@/shell/search`).
- `ChallengeList({ levels })`: client component.

- [ ] **Step 1: Write the failing tests.**
  - `filters.test.ts`:
    - `"cua hang"` finds "Mở bán cửa hàng nhỏ";
    - `status: "passed"` uses the summaries;
    - `readiness: "ready"` keeps the 3 authored L0 challenges;
    - concept and difficulty filters;
    - the query round-trips through `URLSearchParams`.
  - `ChallengeList.test.tsx` (jsdom, memory store seeded with a passed `c-l0-first-launch`):
    - `challenge-progress` reads "1 / 44";
    - the row shows "Đã qua" and "2/3 sao";
    - an L1 row says it is locked by L0 and has no "Vào Lab" link;
    - the "Vào Lab" link on a ready L0 row points to `/lab?challenge=c-l0-first-launch&mode=standard`;
    - the title links to `/challenges/c-l0-first-launch`.
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement.** Layout is design-system §11 "Challenge list", reusing the milestone
  look. Keep the exact `challenge-progress` test id and its `"{done} / {total}"` format. Keep the
  "Vào Lab" quick link name (`learn.openLab`, read-only reuse), so `shell.spec.ts` and
  `challenge.spec.ts` stay green unchanged. Replace the page body import of `ChallengesView` with
  `ChallengeList` wrapped in `ChallengesProvider`.
- [ ] **Step 4: Run them and see them pass.** Then run the existing e2e files that touch this
  page: `./dev sh -c 'cd apps/web && NEXT_PUBLIC_E2E=1 pnpm build && pnpm exec playwright test e2e/shell.spec.ts e2e/challenge.spec.ts e2e/a11y.spec.ts'`.
  Expected: PASS unchanged.
- [ ] **Step 5: Commit.** `feat(challenges): challenge list with search, level, status, readiness, concept and difficulty filters, best stars and lock reasons`

### Task 11: Brief page

**Files:**
- Create: `apps/web/app/[locale]/(shell)/challenges/[id]/page.tsx`, `apps/web/src/features/challenges/brief/{Brief.tsx,Brief.test.tsx,ModeCards.tsx,ModeCards.test.tsx,StartButton.tsx,StartButton.test.tsx,Rules.tsx,StartPreview.tsx}`
- Modify: `apps/web/messages/{vi,en}.json` (`challenges.brief.*`, `challenges.modeCard.*`, `challenges.rules.*`, `challenges.hints.*` (brief part))

**Interfaces:**
- The page calls `loadPublicChallenge(id, locale)`. On `null` it calls `notFound()`. A stub
  renders read-only with "Chờ bộ mô phỏng".
- `ModeCards({ modes, selected, onSelect, bests })` is a radiogroup.
- `StartButton({ pc, mode })` checks lock and prerequisites (`challengeLock`, `prereqState` with
  `useChallenges().lessons`) and navigates to `/lab?challenge=&mode=`.

- [ ] **Step 1: Write the failing tests.**
  - `ModeCards`:
    - 3 radios;
    - arrow keys move the selection;
    - the budget reads "$300/tháng";
    - the chaos card's condition line names both faults with their times (from `modeConditions`
      and `fault.*` keys);
    - the best stars per mode come from the props.
  - `StartButton`:
    - with missing prerequisites, a confirm dialog lists them, and "Vẫn bắt đầu" navigates;
    - when locked by level, it is `aria-disabled` with an explanation.
  - `Brief`:
    - the goal tiles use `goalLabel` and show "Độ trễ p95 ≤ 50 ms";
    - the rules show "tối đa 5 thành phần, 8 máy" and the allowed kinds as pills;
    - the hints section shows only revealed hints (memory store);
    - `?mode=chaos` preselects chaos.
- [ ] **Step 2: Run them and see them fail.**
- [ ] **Step 3: Implement** design-system §11 "Challenge brief". The start preview is a static
  rendering of the start nodes with the existing node art, scaled to 85 %. No React Flow on this
  page.
- [ ] **Step 4: Run them and see them pass.**
- [ ] **Step 5: Commit.** `feat(challenges): challenge brief with goals, mode cards, rules, start preview and a start button that respects level locks and asks about prerequisites`

### Task 12: History, reset and diff

**Files:**
- Create: `apps/web/src/features/challenges/model/{diff.ts,diff.test.ts}`, `apps/web/src/features/challenges/brief/{History.tsx,History.test.tsx,DiffView.tsx,DiffView.test.tsx}`
- Modify: `apps/web/messages/{vi,en}.json` (`challenges.history.*`, `challenges.diff.*`)

**Interfaces:**
- `diffGraphs(a: Graph, b: Graph) → { nodesAdded; nodesRemoved; nodesChanged: { id; replicas?: [n, n]; kind?: [s, s]; config: { key; from; to }[] }[]; edgesAdded; edgesRemoved }`;
- `metricDeltas(a, b) → { key; from; to; better: boolean }[]`, where "better" follows the goal
  direction (lower p95 and cost, higher availability and score).

- [ ] **Step 1: Write the failing tests.**
  - `diff.test.ts`: replicas 1 → 2, a config change, an added postgres, a removed edge, and
    identical graphs giving an empty diff.
  - `History.test.tsx`:
    - rows newest first with stars, score, cost and hints;
    - the best row is marked "Tốt nhất" (text, not colour);
    - "Mở trong Lab" links to `?attempt=`;
    - picking two rows opens the diff;
    - "Làm lại chế độ này" asks to confirm and then calls `resetAttempts(id, mode)`;
    - a stale attempt shows "chấm trên phiên bản trước".
- [ ] **Steps 2–4.**
- [ ] **Step 5: Commit.** `feat(challenges): attempt history per mode with best marker, reset, and a diff between two attempts`

**Phase 2 gate:** `./dev pnpm test:web`.

---

## Phase 3: Lab attempt

### Task 13: Additive Lab hooks (shared files)

**Files:**
- Create: `apps/web/src/lab/run/lab-extension.ts`, `apps/web/src/lab/run/lab-extension.test.tsx`
- Modify: `apps/web/src/lab/LabApp.tsx`, `apps/web/src/lab/run/GoalsStrip.tsx`, `apps/web/src/lab/run/Verdict.tsx`

**Interfaces:**

```ts
export interface LabExtension {
  /** After the goal chips in the goals strip. */
  goalsExtra?: React.ReactNode;
  /** The verdict's score slot (design-system §7.3). */
  verdictScore?: React.ReactNode;
  /** A tag after the headline, e.g. "Practice run (not counted)". */
  verdictTag?: React.ReactNode;
  /** Extra buttons before "Chạy lại". */
  verdictActions?: React.ReactNode;
  /** Wraps the "Hỏng ở đâu?" click; call `next()` to show the callout. */
  onWhy?: (next: () => void) => void;
}
export const LabExtensionContext: React.Context<LabExtension | null>;  // default null
export const useLabExtension: () => LabExtension | null;
```

`LabApp` gains `extension?: React.ReactNode` and renders it as the last child inside
`ReactFlowProvider`. The extension component itself provides `LabExtensionContext` around
nothing. To keep the shared change minimal, `LabApp` wraps its children in
`<LabExtensionHost>`: a state holder whose setter is exposed by `useSetLabExtension()`, which the
extension calls. Both live in `lab-extension.ts`.

- [ ] **Step 1: Write the failing tests.** `lab-extension.test.tsx` (jsdom, `lab-harness.tsx`):
  - **Regression:** a challenge run rendered without an extension produces exactly the same
    verdict DOM (`toMatchInlineSnapshot` of `outerHTML` with dynamic ids stripped) as before the
    change. Write this snapshot first, against the unmodified files, and commit it in Step 2.
  - With an extension setting all five fields:
    - the goals strip shows `goalsExtra`;
    - the verdict shows the score, tag and actions;
    - clicking "Hỏng ở đâu?" calls `onWhy`, and its `next()` shows `why-callout`.
- [ ] **Step 2: Record the regression snapshot** against the untouched files and run it (PASS).
  Then add the extension cases and see them fail.
- [ ] **Step 3: Implement** the smallest additive edits:
  - `GoalsStrip`: `{ext?.goalsExtra}` after the `<ul>`;
  - `Verdict`: `{ext?.verdictTag}` after the title `<p>`, `{ext?.verdictScore}` before the chips
    `<ul>`, `{ext?.verdictActions}` before "Chạy lại", and the "why" button's `onClick` becomes
    `ext?.onWhy ? () => ext.onWhy!(showWhy) : showWhy`;
  - `LabApp`: the prop, plus `LabExtensionHost` around the provider children.
- [ ] **Step 4: Run them and see them pass.** Also run the whole existing Lab e2e suite and the
  visual baselines unchanged:
  `./dev sh -c 'cd apps/web && NEXT_PUBLIC_E2E=1 pnpm build && pnpm exec playwright test'`.
  Expected: PASS with no snapshot update.
- [ ] **Step 5: Commit.** `feat(lab): optional extension slots in the goals strip and the verdict (score, tag, actions, why hook) for challenge play; the Lab without an extension is unchanged`

### Task 14: Extension mount, attempt bar, mode switch, live cost, restore, open attempt

**Files:**
- Create: `apps/web/src/features/challenges/lab/{ChallengeLabExtension.tsx,AttemptBar.tsx,AttemptBar.test.tsx,use-open-attempt.ts,use-open-attempt.test.tsx}`
- Modify: `apps/web/app/[locale]/(shell)/lab/page.tsx`, `apps/web/messages/{vi,en}.json` (`challenges.attempt.*`, `challenges.official.*`)

**Interfaces:**
- `ChallengeLabExtension({ challenges: PublicChallenge[]; attemptId: string | null })`. It reads
  `design.challenge` from the store. When the id is in `challenges`, it mounts; otherwise it
  renders `null`.
- `lab/page.tsx` passes `extension={<ChallengesProvider><ChallengeLabExtension challenges={await loadPlayableChallenges(locale)} attemptId={q.attempt ?? null} /></ChallengesProvider>}` (R22). This is additive: `extension` is `undefined` only when no playable challenge exists. The attempt query is validated against `^[0-9a-z]+-[0-9a-f]{8}$`.

- [ ] **Step 1: Write the failing tests** (jsdom, `lab-harness`, memory store):
  - The attempt bar shows the mode select, `$0 / $300` live cost (from `check.costs`) turning to
    the over state above budget, and "Gợi ý · 0/3".
  - Switching to chaos is one undo step: the faults change, the goals show budget 500, and
    `undo()` restores standard.
  - After editing the workload, "Khôi phục điều kiện thử thách" appears, and clicking it restores
    the official scenario.
  - `use-open-attempt` replaces the graph with the attempt's graph when the challenge and mode
    match, ignores a mismatch with a toast, and drops `attempt` from the URL.
- [ ] **Steps 2–4.** Also check that the page payload size for the Lab with all playable public
  challenges stays under 50 KB (unit test on `JSON.stringify(await loadPlayableChallenges("vi")).length`).
- [ ] **Step 5: Commit.** `feat(challenges): attempt bar in the Lab (mode switch keeping the graph, live cost against budget, restore conditions) and opening a past attempt`

### Task 15: Recording attempts and the result in the verdict

**Files:**
- Create: `apps/web/src/features/challenges/lab/{use-recorder.ts,use-recorder.test.tsx,ResultSlot.tsx,ResultSlot.test.tsx}`
- Modify: `apps/web/messages/{vi,en}.json` (`challenges.result.*`)

**Interfaces:**
- `useRecorder(pc, store)` subscribes to `useRunsApi()`. For each new `RunRecord` with a verdict:
  1. `officialCheck(record.input, pc, mode)`;
  2. if official, `gradeAttempt` → `store.addAttempt(...)` with the engine version from
     `useEngineStore`, `hintsUsed` from the hint log, then `afterRun`;
  3. if practice, no write. Practice runs still count for `afterRun` (hint pacing).

  It exposes `lastResult: { runId; official; reasons; grade; firstPassOfMode; unlockedLevel }`.
- `ResultSlot` provides `verdictScore` (`Stars` plus "86/100"), `verdictTag` (practice) and
  `verdictActions` ("Chế độ tiếp theo", "Về đề bài").

- [ ] **Step 1: Write the failing tests.**
  - A graded official run records one attempt with the right grade, metrics subset, `graph` equal
    to `record.input.graph` and the `contentHash`.
  - A practice run records nothing and shows the tag with the first reason.
  - A free-Lab run (no verdict) is ignored.
  - The first pass of standard announces "Đạt 2/3 sao" and toasts.
  - Passing `c-l0-exit-coffee-shop` standard toasts "Đã mở cấp 1".
  - "Chế độ tiếp theo" calls `switchMode` to the next mode and appears only when the current mode
    is passed.
  - A store write failure shows the error toast and keeps the verdict.
- [ ] **Steps 2–4.**
- [ ] **Step 5: Commit.** `feat(challenges): record official graded runs as attempts after the verdict, show stars and score in the verdict, next mode and back to the brief, level unlock toast`

### Task 16: Hints panel and attempts panel in the Lab

**Files:**
- Create: `apps/web/src/features/challenges/lab/{HintsPanel.tsx,HintsPanel.test.tsx,AttemptsPanel.tsx,AttemptsPanel.test.tsx}`
- Modify: `apps/web/messages/{vi,en}.json` (`challenges.hints.*`)

- [ ] **Step 1: Write the failing tests.**
  - The hints panel is a non-modal Radix Dialog sheet:
    - focus moves into it on open and returns to the "Gợi ý" button on close;
    - the "Hiện gợi ý 1/3" reveal adds `h1`'s text and announces it;
    - the next button is `aria-disabled` with "Chạy thử một lần với gợi ý vừa rồi đã";
    - after a run it is enabled;
    - after the last hint, it reads "Hết gợi ý".
  - The attempts panel lists this mode's attempts with the best marker and "Mở trong Lab"
    (same-page `replace` through `use-open-attempt`).
- [ ] **Steps 2–4.**
- [ ] **Step 5: Commit.** `feat(challenges): hints sheet with in-order reveals paced by runs, and the attempts panel in the Lab`

### Task 17: "Where did it break?" diagnosis quiz

**Files:**
- Create: `apps/web/src/features/challenges/model/{diagnosis.ts,diagnosis.test.ts}`, `apps/web/src/features/challenges/lab/{DiagnosisQuiz.tsx,DiagnosisQuiz.test.tsx}`
- Modify: `apps/web/messages/{vi,en}.json` (`challenges.quiz.*`)

**Interfaces:**
- `buildQuiz(input: { cause: FailureCause; nodes: { id; label }[]; events; timeline; traces: TraceSummary[]; seed: number }) → { nodeOptions: string[]; answerNode: string; evidence: { id; kind: "event" | "rejections" | "saturation" | "slowest"; nodeId; atMs?; untilMs?; value?; correct: boolean }[] }`;
- `mulberry32` (R24).
- `DiagnosisQuiz` is wired through `onWhy`: on a failed official run it opens the quiz and calls
  `next()` after the answer or skip. Otherwise it calls `next()` immediately.

- [ ] **Step 1: Write the failing tests.** Synthetic timelines:
  - a `down` cause gives a correct "event" evidence at its `atMs`;
  - a `busy` cause gives a "saturation" window from the first frame at busy ≥ 0.95 to the last;
  - there are always 3 evidence options with exactly one correct, and the distractors use other
    nodes' real numbers;
  - the same seed gives the same order, and a different seed may differ (asserted on a fixed
    pair).

  Component:
  - radio lists that are keyboard-complete;
  - "Bỏ qua" calls `next`, and the attempt is written with `diagnosis: null`;
  - answering writes the attempt with its `diagnosis`. The store interface gains no method: the
    recorder holds a failed attempt until the quiz resolves, is skipped, 30 s pass or the next run
    starts, then writes it once;
  - feedback in words, then the callout.
- [ ] **Steps 2–4.**
- [ ] **Step 5: Commit.** `feat(challenges): two-step diagnosis quiz (which component, which evidence) before the callout on failed attempts, seeded option order, answers recorded`

> **Note on Step 1 of Task 17:** to keep a single write per attempt, Task 15's recorder delays the
> write for a failed official run until the quiz resolves, is skipped or times out (30 s), or the
> next run starts. A passed run is written immediately. Update `use-recorder.test.tsx` for this.

### Task 18: Workspace coach and palette commands

**Files:**
- Create: `apps/web/src/features/challenges/lab/{Coach.tsx,Coach.test.tsx,use-challenge-commands.ts}`
- Modify: `apps/web/messages/{vi,en}.json` (`challenges.coach.*`, `challenges.command.*`)

- [ ] **Step 1: Write the failing tests.**
  - The coach shows on the first attempt only (`localStorage["sd-challenge-coach"]`, with
    `try`/`catch`).
  - It has 4 steps anchored to `[data-challenge-tour]` elements inside the module's own UI.
  - Esc ends it and marks it seen; "Xem lại hướng dẫn" in the attempts panel replays it.
  - The commands registered through `useRegisterCommands` while an attempt is open are "Mở gợi ý",
    "Chế độ tiếp theo", "Khôi phục điều kiện thử thách" and "Về đề bài", in both languages.
- [ ] **Steps 2–4.**
- [ ] **Step 5: Commit.** `feat(challenges): first-attempt workspace coach and command palette entries while a challenge is open`

**Phase 3 gate:** `./dev pnpm test:web`.

---

## Phase 4: Contracts and polish

### Task 19: Contract helpers for sub-project 6 and Learn

**Files:**
- Create: `apps/web/src/features/challenges/model/{submission.ts,submission.test.ts}`, `apps/web/src/features/challenges/ui/ChallengeBadge.test.tsx`

- [ ] **Step 1: Write the failing tests.**
  - `submissionFromAttempt(a)` copies the id, mode, hash, engine version and graph, and the claimed
    grade. It contains no hint text and no metrics beyond cost.
  - `attemptContext(pc, mode, attempt, hints, includeDesign=false)` has no `graph` and no hint
    text for unrevealed hints. With `includeDesign`, the graph is present.
  - `challengeHref("c-l0-first-launch", "chaos")` gives `/challenges/c-l0-first-launch?mode=chaos`.
  - `ChallengeBadge` renders the status and stars from the store, with text.
  - `challengeProgress.passedChallengeIds()` follows R7.
- [ ] **Steps 2–4.**
- [ ] **Step 5: Commit.** `feat(challenges): contract helpers for the leaderboard, AI context and Learn badges (not wired; see integration tasks)`

### Task 20: E2E journeys and the leak check

**Files:**
- Create: `apps/web/e2e/challenges-play.spec.ts`, `apps/web/e2e/challenges-history.spec.ts`, `apps/web/e2e/challenges-leak.spec.ts`

Use the existing helpers (`addAt`, `connectByDrag`, `runOnce`) read-only.

- [ ] **Step 1: Write the journeys** (spec §17, E2E 1–9). Concrete designs:
  - **failing:** one web server, cpu 1, no database;
  - **passing (★★):** the shape of the reference that the first-launch standard mode needs, built
    by hand in the test, so the solution file is not read by the browser;
  - **cheap (★★★):** the cheapest passing design, measured once with `@sd/sim/node` while writing
    the test. The numbers go in a comment;
  - **over budget (★):** the passing design with cpu raised until the cost exceeds $300.

  Leak check: fetch `/vi/challenges/c-l0-size-from-estimate` and `/vi/lab?challenge=c-l0-size-from-estimate`
  as text, including the RSC payload (`?_rsc=` request recorded through `page.on("response")`),
  and assert there is no `"naive"`, no `"reference"` and no `"readReplicas":2`.
- [ ] **Step 2: Run them.** `./dev sh -c 'cd apps/web && NEXT_PUBLIC_E2E=1 pnpm build && pnpm exec playwright test e2e/challenges-*.spec.ts'`.
  Expected: PASS. Repeat 3 times (`--repeat-each=3`) as the flake check.
- [ ] **Step 3: Commit.** `test(challenges): e2e journeys (play, stars, practice runs, modes, persistence, history, unlock) and a check that solutions never reach the page`

### Task 21: Accessibility, visual baselines, performance

**Files:**
- Create: `apps/web/e2e/challenges-a11y.spec.ts`, `apps/web/e2e/challenges-visual.spec.ts`, `apps/web/e2e/challenges-perf.spec.ts`, `docs/perf/challenges.md`, baselines under `apps/web/e2e/__screenshots__/<arch>/challenges-*`

- [ ] **Step 1: A11y.** Axe (no serious or critical) on:
  - the list (vi, en);
  - the brief, fresh and with history;
  - the Lab attempt with the hints sheet open, the attempts panel open, the quiz open, and the
    practice tag.

  Keyboard-only journey: brief mode cards → Start → open hints → reveal → close → run (⌘↵) → open
  the quiz → answer.
- [ ] **Step 2: Visual.** The list, the brief and the verdict with ★★★ and with a practice tag,
  each light and dark, in the container (README "Visual baselines").
- [ ] **Step 3: Perf.**
  - List interactive under 1 500 ms.
  - The Lab with a challenge: first load still under 2 500 ms.
  - Median attempt write under 10 ms, measured around `addAttempt` through an e2e hook (`NEXT_PUBLIC_E2E`).
  - Run `perf.spec.ts` unchanged.

  Record the numbers in `docs/perf/challenges.md`. A miss is investigated and reported, never
  relaxed.
- [ ] **Step 4: Commit.** `test(challenges): axe and keyboard checks, visual baselines (light and dark, per architecture), performance numbers recorded`

### Task 22: Docs, delivery map, PR

**Files:**
- Modify: `docs/feature-parity.md` (append "Sub-project 5 delivery"), `README.md` (one line)

- [ ] **Step 1:** Append the delivery table. It has every row marked 5, with the task that
  delivers it or the INT task and reason, and the spec §19 done-when table with evidence.
- [ ] **Step 2:** Run the full gate: `./dev pnpm test && ./dev pnpm test:web`.
- [ ] **Step 3: Commit.** `docs: sub-project 5 delivery map, integration tasks listed, README challenges line`
- [ ] **Step 4:** Secret-scan the diff, push, and open the PR against `release/v1` (ecc:pr). The
  owner rule applies: auto-merge only when CI is green.

---

## Spec coverage

| Spec section | Tasks |
|---|---|
| §3 data, no solutions, prose | 2, 3, 20 |
| §4 list | 10 |
| §5 brief | 11 |
| §6 attempt in the Lab, official runs, recording | 5, 13, 14, 15 |
| §7 stars and score | 4, 15 |
| §8 hints, unlocking, milestone flow | 7, 8, 10, 11, 15, 16 |
| §9 history, best, diff | 6, 9, 12, 16 |
| §10 shared files | 10, 13, 14, 22 |
| §11 contracts | 1, 9, 19 |
| §12 diagnosis quiz | 17 |
| §13 coach | 18 |
| §14 anti-tamper | 2, 5, 19 (documented in spec) |
| §15 a11y | 10–18, 21 |
| §16 perf | 9, 14, 21 |
| §17 testing | every task, 20, 21 |

## Feature checklist mapping (rows marked 5)

| Row | Delivered by | Deferred to |
|---|---|---|
| Challenge list with search, difficulty, status, filters; by level and concept | 10 | Difficulty from content: INT-5-8 |
| Problem statement, numbers, goals, starting architecture | 11 | — |
| Modes per challenge with budgets; all modes available | 11, 14 | — |
| Rules: allowed kinds, max components, max instances, budget, locked components | 11, 5 (enforced by the engine's `validateGraph` and the official check) | — |
| Goals with targets and measured values, live estimated cost | 14, 15 (with sub-project 3's verdict) | — |
| Save attempt, attempt history, reset; diff between attempts | 9, 12, 15, 16 | Account storage: INT-5-4 |
| Result: pass/fail, score /100, stars, replay, next mode | 4, 15 | — |
| "Where did it break?" diagnosis quiz | 17 | — |
| Hints (3 levels, recorded) | 8, 16 | — |
| Onboarding tour, challenge workspace | 18 | Help menu entry: INT-5-10 |
| Explain result with AI, ask AI, AI-chosen chaos | contract only (19) | INT-5-6 |
| Leaderboard (cheapest passing design) | contract only (19) | INT-5-5 |

## Risks

- **Shared Lab files** (`LabApp`, `GoalsStrip`, `Verdict`) may also be touched by another branch.
  The edits are a few lines each and are covered by the Task 13 regression snapshot. A merge
  conflict is resolved by keeping both sides.
- **Catalog JSON conflicts:** all new keys sit inside `challenges`. If another branch edits a
  neighbouring namespace, the conflict is textual only and is resolved by keeping both.
- **Content changes during development** (sub-project 7 authoring): the e2e designs are measured
  against the committed challenge files. A content change that breaks them is reported, never
  papered over.
- **Engine 1b changes numbers:** the ★★★ boundary design in e2e may shift. Re-measure with
  `@sd/sim/node` and update the test design, never `BONUS_RATIO`, unless the owner decides
  otherwise.

## Integration tasks (not executed in this branch)

The INT-5-* table this section held is replaced by the integration plan
(`docs/superpowers/plans/2026-12-23-integration.md`). Where this module connects to another one:

| Was | Now | What it wires to this module |
|---|---|---|
| INT-5-1, INT-5-10 | INT-C-5 | Learn milestones and the palette use `challengeHref` and `ChallengeBadge`; Help menu replays the coach; `ChallengesView` deleted |
| INT-5-2, INT-5-3 | INT-C-4 | `ChallengesProvider.progress` = sp4's shared store; `reviewPolicy: "snapshot"`; `attemptDerivedProgress` and the local selectors removed; backfill of `sd-challenges` via `challengeRecordFromAttempts` |
| INT-5-4 | INT-C-12 | `ChallengesProvider.attempts` = sp6's `AttemptService`; `describeAttemptStore` against the account adapter |
| INT-5-5 | INT-C-13 | sp6's verifier uses `createChallengeRules` + the content loader; leaderboard |
| INT-5-6 | INT-C-19 | Tutor button in the hints sheet, verdict actions and mode picker; AI chaos |
| INT-5-7 | INT-C-15 | Profile reads the snapshot and attempts |
| INT-5-8 | INT-C-10 | `difficulty`, authored bonus goals, mode descriptions |
| INT-5-9 | INT-C-2, INT-C-9 | Readiness through sp4's `ReadinessCheck`; every authored challenge plays |
| INT-5-11 | INT-C-6 | The brief renders with sp4's prose renderer; `ui/Prose.tsx` deleted |
| — | INT-C-18 | sp6's `tutor` contribution registers through this branch's Lab host |
