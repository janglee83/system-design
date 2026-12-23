# Integration Plan (release/v1)

> **For agentic workers:** Execute task by task, in order. Each task is TDD: write the acceptance
> test first, run it and see it fail for the expected reason, wire the minimum, see it pass,
> commit. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Connect sub-projects 1b, 4, 5, 6 and 7 after their feature branches have landed in
`release/v1`, using only the contracts in `apps/web/src/contracts/**`. Then take `release/v1` to
`main`.

**Spec:** `docs/superpowers/specs/2026-12-23-cross-contracts.md` (decisions A1–A11, contracts
§3–§9, per-branch amendments §11).

**Sources:** the integration tasks of `2026-12-21-lessons.md` (INT-4-1…8),
`2026-12-21-challenges.md` (INT-5-1…11), `2026-12-21-accounts-ai.md` (INT-6-1…10),
`2026-12-21-content-workflow.md` (INT-7-1…12) and `2026-12-21-sim-engine-1b.md` (INT-1b-1…6).
Each task below lists the source ids it absorbs. The map at the end shows that every source id is
covered once.

**Branch:** `feat/integration` from `release/v1`, after the merge order below. One PR per phase
into `release/v1`. The owner's PR rule applies: auto-merge only on green CI.

## Global constraints

- Every command runs in the dev container: `./dev <cmd>`. Do not start the `web` compose service on
  port 3000. E2E uses Playwright's own `next start`.
- Wiring only. A task connects modules through `@/contracts` types. If a contract proves wrong,
  stop, amend the contracts spec (both sides named), then continue. No module grows a private
  copy of another module's logic.
- Never loosen a golden, parity, property, contract-suite or leak test to make wiring pass. Report
  the failure instead.
- `sim-core` stays pure. Runtime code never calls the reference site.
- Money-spending actions are config only until the owner confirms at the time: deploying, setting
  the real `ANTHROPIC_API_KEY`, and content batches beyond the sp7 pilot (spec §10).
- Before each commit: `./dev pnpm --filter @sd/web lint && ./dev pnpm --filter @sd/web typecheck && ./dev pnpm --filter @sd/web test`.
  Each phase ends with `./dev pnpm test && ./dev pnpm test:web` green (with `db` running from
  Phase 4 on).
- Before each push: a secret scan (`git diff release/v1... | grep -nEi '(api[_-]?key|secret|token|password|BEGIN [A-Z ]*PRIVATE KEY)'`,
  reviewed by hand) and `./dev sh -c 'gitleaks detect --no-banner'` once sp6 has added it.
  `fixtures/parity/raw/`, `.content-corpus/` and `.env*` stay untracked.
- Commit messages carry no attribution trailers.

## Merge order into release/v1 (before Phase 1)

| # | Branch | Precondition |
|---|---|---|
| 0 | `feat/contracts` | This branch: types, spec and this plan |
| 1 | `feat/sim-engine-1b` | Plan done, legacy guard green |
| 2 | `feat/sp4-lessons` | §11.1 amendments applied |
| 3 | `feat/sp5-challenges` | §11.2 amendments. The Lab host lands here. Rebase on sp4 for `messages/*.json` (append-only conflicts, keep both) |
| 4 | `feat/sp6-accounts-ai` | §11.3 amendments. Adds `db` to compose |
| 5 | `feat/sp7-content-workflow` (tooling PR) | §11.4 amendments. `crates/sim-cli/src/main.rs` resolved by keeping both command sets (INT-7-12) |

After each merge, the next branch rebases. `content/curriculum.json` is regenerated
(`./dev cargo run -q -p sim-cli -- content curriculum content`) and never hand-merged.

## Review focus

1. One progress store per browser. Grep shows no second store of lesson or challenge progress
   (`localProgress`, sp6's former `createLocalProgressStore`, sp5 summaries used for gating).
2. Learn and Challenges agree on every lock and pass for the same snapshot (INT-C-5).
3. The server trusts nothing from the client except the graph and ids (INT-C-13). Solutions never
   reach the browser or the model (INT-C-9, INT-C-17).
4. With no `DATABASE_URL` and no key, the app behaves as before Phase 4 (sp6's `no-backend` job).
5. The Lab without contributions is unchanged (sp5's regression snapshot still passes).

---

## Phase 1: Engine 1b

### INT-C-1: Content catalog after 1b
**Absorbs:** INT-1b-1, INT-1b-2, INT-7-1, INT-7-12, INT-7-4.
- **Modules:** `content/levels.json`, `content/curriculum.json`, `crates/content` queue, `crates/sim-cli`, `.github/workflows/content.yml`.
- **Contract:** `EngineCapabilities` (spec §9). 1b's `capabilities()` lists the 9 new kinds, all 18 faults, `dynamic` and `behaviors`.
- **Wiring:** move the built names out of `engine.planned`. Delete the 14 resolved `engineGaps` (13 L0–L1 plus `third-party-node`). Regenerate `curriculum.json`. Run `content queue --json` and diff it against the sp7 Task 25 snapshot. Run `validate`, `claims --strict` and `lint` on every authored item, and list the moved metrics and the new `thin-margin` warnings.
- **Acceptance:**
  - [ ] `pnpm content:validate` has no `content.blocked` for a moved name. `engine.planned` is empty except `fields`, and `counts.engineGaps` drops by 14.
  - [ ] The 16 L1/L0 items of INT-1b-2 show `missing: []`. The queue lists every L1 stub as `eligible`.
  - [ ] `claims --strict` and `lint` are green. A claim that no longer holds is reported to the owner, not weakened. Moved prose numbers are updated with bilingual parity green.
  - [ ] `sim-cli --help` lists `content queue|claims|lint` and 1b's commands. The content CI job runs all four content steps.
- **Commit:** `chore(content): engine 1b catalog moves, gaps closed, curriculum regenerated`

### INT-C-2: App readiness and metrics on 1b
**Absorbs:** INT-4-3, INT-5-9, INT-1b-3, INT-1b-5, INT-1b-6, plus collapsing the 1b placeholder types.
- **Modules:** `src/learn/readiness.ts` (4), `src/features/challenges` list and diagnosis (5), Lab fault list (3), `src/contracts/engine.ts`.
- **Contract:** `ReadinessCheck`, `MissingNeed`, `AnyMetricKey`, `FaultKind1b` (spec §9).
- **Wiring:**
  - Point sp5's readiness at sp4's `ReadinessCheck`.
  - In `contracts/engine.ts`, set `AnyFaultKind = FaultKind` and `AnyMetricKey = keyof Metrics` now that the generated unions contain them. The type test changes to `toEqualTypeOf`.
  - Offer zone `a`–`c` and region `r1`–`r3` targets for `zone-down`/`region-down`. Group the new inspector fields.
  - The diagnosis quiz picks the node of a `throttle`/`open` trace step.
- **Acceptance:**
  - [ ] Unit: `liveReadiness` turns every lesson whose needs are now available into `ready` with no change in `src/learn`. sp4's validator-parity test passes for every experiment lesson.
  - [ ] Unit: a goal on each new metric grades with `grade()`, and a design without the feature fails it with `measured: null`.
  - [ ] Unit: one 1b challenge's fault conditions and goals render from the catalogs. The catalog completeness test covers every new code.
  - [ ] E2E: the fault list offers zone targets. A cause with a `throttle` step picks the throttling node in the quiz.
- **Commit:** `feat(integration): readiness, goals and fault targets read the 1b engine generically`

## Phase 2: One progress store

### INT-C-3: Mount the store in the shell
**Absorbs:** INT-6-1 (provider part), INT-4-2 (local half).
- **Modules:** `app/[locale]/(shell)/layout.tsx`, `src/learn/progress/ProgressProvider.tsx` (4).
- **Contract:** `ProgressStore & ProgressSyncPort` (spec §3).
- **Wiring:** mount `<ProgressProvider>` once in the shell layout, so Learn, Challenges, Lab and Account share one `LocalProgressStore`. Remove the per-page providers.
- **Acceptance:**
  - [ ] E2E: finish `l0-client-server` on `/learn`, open `/challenges` and `/account`: one IndexedDB open of `sd-learn` per page load (counted through the e2e hook), and the same snapshot.
  - [ ] Unit: `runProgressStoreContract("local")` with the event cases passes.
- **Commit:** `feat(integration): one progress store for the whole shell`

### INT-C-4: Challenges write and read the shared progress
**Absorbs:** INT-4-1, INT-5-2, INT-5-3, INT-6-2.
- **Modules:** `src/features/challenges/ChallengesProvider.tsx` and the recorder (5), `src/learn/progress` (4).
- **Contract:** `ProgressChange` `challenge`, `ProgressSelectors`, `CauseChangeMap` (spec §3.2).
- **Wiring:**
  - Pass `useProgress()`'s store as `ChallengesProvider.progress`. Flip `reviewPolicy` to `"snapshot"`, and delete the branch-only `"assume-met"` policy and `attemptDerivedProgress`.
  - One-time backfill on first load: fold `sd-challenges` summaries and hints with `challengeRecordFromAttempts` and `apply(..., "import")`. It is idempotent by the merge laws, and a `meta` flag skips repeats.
  - The hint panel reads `hintsRevealed` from the snapshot (union with any local log).
  - Remove sp4's e2e fake challenge writes from journeys that now play the real challenge.
- **Acceptance:**
  - [ ] E2E: pass `c-l0-exit-coffee-shop` standard with the L0 review not done → L1 stays locked on Learn and Challenges. Do the review → both unlock. The concept detail's "Được kiểm chứng ở" shows the challenge as passed.
  - [ ] E2E: finish `l0-database-basics` → the first-launch brief ticks it, and Start no longer asks to confirm it.
  - [ ] Unit: recording the same official attempt twice leaves the snapshot equal (idempotent). The backfill run twice equals once.
- **Commit:** `feat(integration): challenge results, hints and gating through the shared progress store`

### INT-C-5: Learn and Challenges views agree
**Absorbs:** INT-4-6, INT-4-8, INT-5-1, INT-5-10.
- **Modules:** `src/learn/LearnView.tsx`, `LearningPath.tsx`, `progress-store.ts` shim, `gating.ts` (4); `challengeHref`, `ChallengeBadge` (5); shell palette, onboarding and help menu.
- **Contract:** `ProgressSelectors.challengePassed`, `challengeHref`.
- **Wiring:**
  - Learn milestones and concept "proved by" link to `challengeHref(id)` and render `<ChallengeBadge>`.
  - Palette challenge items and the first-run checklist open the brief. Add "Replay the challenge guide" to the Help menu.
  - Delete `ChallengesView`, the old `LearnView` export and the `localProgress` shim.
- **Acceptance:**
  - [ ] E2E: pass `c-l0-first-launch` standard → `/vi/learn` shows "Đã qua · 2/3 sao" on its milestone, and the title opens the brief.
  - [ ] `shell.spec.ts` "finds a challenge in Vietnamese" expects the brief URL.
  - [ ] Unit: one fixture snapshot gives the same lock state from both pages. Lint/grep finds no `ChallengesView`, `LearnView` or `localProgress`.
- **Commit:** `feat(integration): Learn path and Challenges share badges, links and locks`

## Phase 3: Content and the Lab

### INT-C-6: One prose renderer
**Absorbs:** INT-5-11, INT-7-6, INT-4-5.
- **Modules:** `src/learn/content` (4), `src/features/challenges/content` and `ui/Prose.tsx` (5), `crates/content`, `crates/content/src/lint.rs` (7).
- **Contract:** `HeadingTable`, `KeyedItemKey`, `ProseText`, `RenderGuarantees` (spec §4).
- **Wiring:**
  - The brief renders the scenario and outcome with sp4's `renderMarkdown`, and hints come from sp4's keyed items. Delete `ui/Prose.tsx` and the line parser.
  - Move the `concepts.json` schema and coverage checks into `crates/content` (`content.concept-missing`, `content.concept-schema`), export the type with ts-rs, and keep sp4's zod guard over the generated type.
  - Add a test that `lint.rs` headings equal `HeadingTable`. Hand concept entries to sp7's workflow.
- **Acceptance:**
  - [ ] sp5's brief and Prose tests pass unchanged against the shared renderer. No `dangerouslySetInnerHTML` (lint).
  - [ ] E2E visits every authored lesson in `/vi` and `/en`: no console error, no axe violation, and the bench loads its controls.
  - [ ] `sim-cli content validate content` fails on a lesson with an unknown concept and passes on the repo.
  - [ ] The heading cross-check test passes.
- **Commit:** `feat(integration): one prose parser and renderer for lessons, concepts and challenges`

### INT-C-7: Open a lesson experiment in the Lab
**Absorbs:** the e2e part of sp4 Task 14 (moved by spec §6).
- **Modules:** `app/[locale]/(shell)/lab/page.tsx` (resolver list), `learn/experiment/lab-start.ts` (4).
- **Contract:** `LabStartResolver`, `LabStartQueryKey`.
- **Wiring:** add `lessonLabStart` to the resolver list between challenge and template (one line).
- **Acceptance:**
  - [ ] E2E: after a passing bench run, "Mở trong Lab" opens the Lab with the design named after the lesson. Run gives the same p95 as the bench (displayed precision). The URL loses `lesson` and `v`.
  - [ ] Unit: a query with both `challenge` and `lesson` resolves to the challenge.
- **Commit:** `feat(integration): lesson experiments open in the Lab`

### INT-C-8: Status policy in the app
**Absorbs:** INT-7-8 (resolved by A8).
- **Contract:** `StatusPolicy` (all listed, pill on `draft`).
- **Wiring:** challenges show the same pill as lessons for `draft`. No status is hidden.
- **Acceptance:**
  - [ ] Unit: a `review` and a `published` item are listed without the pill, and a `draft` item with it, on Learn, the brief and the list.
- **Commit:** `feat(integration): one status policy for lessons and challenges`

### INT-C-9: Every authored challenge plays in the app
**Absorbs:** INT-7-7.
- **Modules:** sp5 `ChallengeRules`, `@sd/sim/node`, `content/challenges/**`.
- **Contract:** `ChallengeRules.buildChallengeInput`, `challengeGoals`.
- **Wiring:** a test that, for every authored challenge and mode, builds the reference and naive designs (test-side read of `challenge.json`) through `ChallengeRules` and runs them.
- **Acceptance:**
  - [ ] The metrics are byte-equal to `sim-cli content validate --json` runs. The reference passes and the naive fails its `failsGoals`.
  - [ ] sp5's leak e2e still passes.
- **Commit:** `test(integration): authored challenges play identically in the app and sim-cli`

### INT-C-10: Content format additions
**Absorbs:** INT-5-8, INT-7-9, INT-7-5.
- **Modules:** `crates/content` types, `packages/content`, `content/**`, sp5 `list-data.ts`/`gradeAttempt`, sp7 `claims.rs`.
- **Contract:** a format change ships with a migration of every item and claims file (INT-7-9).
- **Wiring:**
  - Add the optional `difficulty` (1–3), authored `bonus` goals and mode description keys to `challenge.json`, plus authored `dynamic`/`behaviors` needs (1b open item).
  - sp5 reads them when present (else the R10 difficulty and `StarRule`).
  - sp7 adds a `timeline` claim type once 1b's series shape exists.
  - Each addition needs an owner ruling before it starts (see Open questions).
- **Acceptance:**
  - [ ] Validator tests for the new fields. A challenge with `difficulty: 3` filters as hard.
  - [ ] An authored bonus goal gives ★★★ only when the engine passes it.
  - [ ] `validate`, `claims --strict`, `lint` and `curriculum --check` are green on the migrated tree.
- **Commit:** `feat(content): optional difficulty, bonus goals and declared dynamic needs`

## Phase 4: Accounts

### INT-C-11: Progress sync over the store's sync port
**Absorbs:** INT-4-2 (account half), INT-6-1 (sync part).
- **Modules:** sp6 `features/account/sync` and `app/api/sync/progress`; sp4 `LocalProgressStore`, `merge.ts`.
- **Contract:** `ProgressSyncPort`, `ProgressEvent`, `ProgressReducer.parseEvent` (spec §3.5).
- **Wiring:**
  - When signed in, the sync engine gets the shell's store as its port.
  - The server swaps its envelope schema for `parseEvent`.
  - "Keep separate" moves `sd-learn` aside and calls `reset()`.
  - The wording moves from `storage.local` to sp6's account keys when signed in.
- **Acceptance:**
  - [ ] E2E: finish a lesson signed out, sign in → it stays done. Finish another on context A → it shows on context B after sync. Gating unlocks the next level in both. The existing sp4 suite is green.
  - [ ] Server test: an event with a mismatched cause/change, over 4096 bytes, or with a prototype key is rejected. Resending a batch stores nothing new.
- **Commit:** `feat(integration): progress syncs through the local store's event log`

### INT-C-12: Attempts in the account
**Absorbs:** INT-5-4, INT-6-4.
- **Modules:** sp5 recorder, `ChallengesProvider.attempts`, history UI; sp6 `AttemptService`, `/api/attempts`.
- **Contract:** `AttemptSubmission`, `AttemptRecord`, `AttemptService` (spec §5).
- **Wiring:**
  - When signed in, provide `attempts`. The recorder submits each official attempt.
  - History shows the verified status or the reject reason, and the diff uses server history merged with local (dedup by id).
  - On first sign-in, the local `sd-challenges` attempts are submitted through the queue.
- **Acceptance:**
  - [ ] E2E: pass a mode signed in → the attempt appears verified in history on a second context.
  - [ ] E2E: edit the calibration, then run → the practice tag shows locally and nothing is submitted. A hand-built submission with overrides → `attempt.overrides`.
  - [ ] sp5's `describeAttemptStore` suite passes for the account-backed adapter.
- **Commit:** `feat(integration): challenge attempts submitted, verified and listed per account`

### INT-C-13: Real challenge rules and the leaderboard
**Absorbs:** INT-6-3, INT-5-5.
- **Modules:** sp6 `server/attempts/verify`, `leaderboard`; sp5 `model/rules.ts`; `src/content/load.ts`.
- **Contract:** `ChallengeRules`, `LeaderboardClient`, `StarRule` (spec §5, A5).
- **Wiring:**
  - Implement the server `ChallengeRules` from sp5's `challengeRules` plus the content loader, and remove `fake-rules.ts` and the test-only fixture path from the build.
  - Provide `leaderboard` in `ChallengesProvider`, and add a "submit" action on a passed best attempt for opted-in users.
- **Acceptance:**
  - [ ] Server test: for every published challenge and mode, the reference verifies as passed and the naive as failed, with verdicts equal to the browser's (golden comparison).
  - [ ] Server test: an edited `claimed` cost or a non-passing graph is not ranked (`claimMatched: false` logged). A genuine pass ranks by cost, then p95, then time.
  - [ ] E2E: the submit button appears only with a client and opt-in. The board shows handles only.
- **Commit:** `feat(integration): server-verified leaderboard on the real challenge rules`

### INT-C-14: Re-verification triggers
**Absorbs:** INT-6-8, INT-6-9 (content-hash part).
- **Modules:** sp6 engine pool, `leaderboard:reverify`, deploy script; 1b `engineVersion()`; sp7 publish step.
- **Contract:** `EngineVersionRule`, `contentHash`.
- **Wiring:**
  - Add 1b's override fields (if any) to the ranked-attempt check.
  - The deploy step runs `leaderboard:reverify`.
  - A content PR that changes a published challenge's hash notes "reverify on deploy" in its batch report.
- **Acceptance:**
  - [ ] Server test: golden fixtures are byte-equal between the pool and in-process. A 1b override field → `attempt.overrides`.
  - [ ] Changing a published challenge's goal marks affected best rows `stale`.
- **Commit:** `feat(integration): leaderboard re-verifies after engine or content changes`

### INT-C-15: Profile reads shared progress and concepts
**Absorbs:** INT-4-7, INT-5-7, INT-6-9 (skills part).
- **Modules:** sp6 profile pages; sp4 `useProgress`, `conceptGraph`, `learnIndex`; sp5 summaries and attempts.
- **Contract:** `ProgressSnapshot`, `ProgressSelectors.lastActivity`, the activity feed from events (`cause`).
- **Wiring:**
  - Profile pages get the snapshot from `useProgress()` and topics from `conceptGraph`.
  - The activity feed reads the local event log (`activity.<cause>` catalog keys).
  - The overview score uses `levels.json` scores.
- **Acceptance:**
  - [ ] E2E: finishing `l0-cache-basics` moves the "caching" topic and the learning tab in the same session.
  - [ ] E2E: a challenge pass appears in the activity feed with stars. The skills map lists every curriculum concept that has an entry.
- **Commit:** `feat(integration): profile reads the shared progress and concept graph`

### INT-C-16: Lab designs sync badge
**Absorbs:** INT-6-10.
- **Modules:** sp3 designs dialog, sp6 sync engine.
- **Wiring:** a sync badge in the designs dialog, and a sync trigger after save.
- **Acceptance:**
  - [ ] E2E: save in the Lab → the badge goes from "syncing" to "synced" within 5 s, and the design shows on a second context.
- **Commit:** `feat(integration): design sync state in the Lab`

## Phase 5: AI tutor

### INT-C-17: Tutor content and learner state
**Absorbs:** INT-6-6, INT-4-4, INT-7-10.
- **Modules:** sp6 `server/tutor/context`; sp4 `proseText`, `LessonAsideSlot`; synced progress events.
- **Contract:** `TutorContentSource`, `ProseText`, `TutorLearnerState`, `TutorButtonProps` (spec §7).
- **Wiring:**
  - The real `TutorContentSource` sits over sp4's parser. Learner state comes from the user's synced events (`learnerState`).
  - Register `TutorButton mode="ask"` in the lesson aside slot.
- **Acceptance:**
  - [ ] Server test: for every published lesson and challenge, the source returns the required sections; never reference or naive graphs; hints only up to the revealed ids; no check answers before `check.submitted`.
  - [ ] For every authored lesson, each wrong choice's misconception and feedback text is found in both languages.
  - [ ] E2E (fake provider): ask on a lesson page and see a streamed answer.
- **Commit:** `feat(integration): tutor reads lessons and challenges through the shared prose projection`

### INT-C-18: Tutor in the Lab
**Absorbs:** INT-6-5.
- **Modules:** Lab host (5), sp6 `tutorLabContribution`, Help menu.
- **Contract:** `LabExtensionContribution` (`tutor`, order 10).
- **Wiring:** register the tutor contribution with an "explain" verdict action, and add "ask" in Help. `getGraph` comes from the design store.
- **Acceptance:**
  - [ ] E2E: run in the free Lab → Explain → a streamed answer. With a challenge, the challenge's score slot stays and both action sets show in order.
  - [ ] E2E: tutor off → a disabled button with its reason. The no-contribution regression snapshot is unchanged.
- **Commit:** `feat(integration): explain a Lab run with the tutor`

### INT-C-19: Tutor in the challenge workspace and AI chaos
**Absorbs:** INT-5-6, INT-6-7.
- **Modules:** sp5 hints sheet, verdict actions, mode picker; sp6 tutor routes.
- **Contract:** `TutorSubject` `challenge`, `TutorButtonProps.onChaos`, `PublicMode` shape for a generated mode.
- **Wiring:** "Ask about the challenge" in the hints sheet, "Explain this result" in the verdict, and "AI chaos" in the mode picker, which runs the returned faults as a practice mode (not ranked).
- **Acceptance:**
  - [ ] Unit: the request body never contains `reference`, `naive` or unrevealed hint text, and contains the graph only when `includeDesign`.
  - [ ] E2E (fake provider): chaos returns valid faults and the mode runs with them. Invalid kinds never reach the engine.
- **Commit:** `feat(integration): tutor and AI chaos in the challenge workspace`

### INT-C-20: Explanations cover 1b codes
**Absorbs:** INT-1b-4.
- **Modules:** sp6 `summarizeRun`, prompt fixtures; 1b event codes.
- **Acceptance:**
  - [ ] Prompt fixtures hold one run per new fault kind, and the fake-model explanation test sees the fault code and the affected node in the run summary.
- **Commit:** `test(integration): tutor run summaries cover every 1b fault and event code`

## Phase 6: Content on the 1b engine (owner-gated spend)

### INT-C-21: L1 batch on 1b
**Absorbs:** INT-7-2.
- [ ] **Owner go-ahead first** (A6, about $2.6 per item, 10 items).
- [ ] The queue lists all 10 items as eligible (INT-C-1). Run the sp7 Phase 3 steps.
- **Acceptance:** G1–G5 green; every item has claims; `c-l1-exit-regional-store` passes its standard mode with reference and naive designs; owner spot-check approved; the INT-C-6 e2e visits the new lessons.

### INT-C-22: L2–L6 batches for items that waited only for 1b
**Absorbs:** INT-7-3.
- [ ] **Owner go-ahead per level** (28 items plus any that INT-C-1 unblocked).
- **Acceptance:** G1–G5 green per level; every item is merged or parked with a reason. `c-l0-far-and-busy` waits for the per-mode calibration ruling.

### INT-C-23: Uncovered engine gaps handed on
**Absorbs:** INT-7-11.
- [ ] Turn sp7's ranked gap list into input for the next engine plan. No code.
- **Acceptance:** the next engine plan names the gaps it closes; INT-C-1 is scheduled again after it.

---

## Final: release/v1 → main checklist

- [ ] Every INT-C task above is merged into `release/v1` or deferred by the owner with a reason. The source-id map below is complete.
- [ ] **Full gates** on `release/v1` in the container:
  - `./dev pnpm test` (Rust, wasm, packages, content, Node helpers);
  - `./dev pnpm test:web` (unit, e2e, axe, visual, perf with recorded numbers);
  - golden native vs wasm byte-identical, parity, and the legacy guard;
  - `content validate`, `claims --strict`, `lint`, `curriculum --check`;
  - sp6 `server-db` suite with `db`, the `no-backend` job, and `pnpm audit --prod`;
  - gitleaks clean.
- [ ] **orch-review** (ECC) over `main...release/v1`. Fix every blocking finding and re-run until clean.
- [ ] **QA on a preview:**
  - production build of `web-prod` started locally in the container on a non-3000 port, with `db`, the fake tutor provider and the test sign-in;
  - browser-qa / e2e-runner over the journeys: learn → experiment → check → review → exit challenge → unlock; sign-in → sync on two contexts; attempt → leaderboard (opt-in); tutor explain/ask/chaos; tutor off; no-backend.
  - No real deploy and no real key.
- [ ] **Owner UI review** on the preview (UI review flow): the owner walks Learn, lessons, concept map, Challenges, brief, Lab attempt, Account, Leaderboard and the tutor panel. Split the feedback into "planned" vs "fix now", fix the fix-now items on `release/v1`, and re-run the affected gates.
- [ ] Docs: `docs/feature-parity.md` delivery sections for 1b and sub-projects 4–7 agree with what shipped; the README has app, accounts and tutor sections; `docs/deploy.md` is final.
- [ ] Open the PR `release/v1` → `main` with a description (what shipped, deferrals, owner decisions A1–A11, money actions still pending). Merge only on green CI.
- [ ] After the merge: deploying (A1), setting the key (A2) and further content batches (A6) each wait for the owner's explicit go-ahead.

## Source-id map

| Source | INT-C | Source | INT-C | Source | INT-C |
|---|---|---|---|---|---|
| INT-1b-1 | 1 | INT-5-1 | 5 | INT-6-6 | 17 |
| INT-1b-2 | 1 | INT-5-2 | 4 | INT-6-7 | 19 |
| INT-1b-3 | 2 | INT-5-3 | 4 | INT-6-8 | 14 |
| INT-1b-4 | 20 | INT-5-4 | 12 | INT-6-9 | 14, 15 |
| INT-1b-5 | 2 | INT-5-5 | 13 | INT-6-10 | 16 |
| INT-1b-6 | 2 | INT-5-6 | 19 | INT-7-1 | 1 |
| INT-4-1 | 4 | INT-5-7 | 15 | INT-7-2 | 21 |
| INT-4-2 | 3, 11 | INT-5-8 | 10 | INT-7-3 | 22 |
| INT-4-3 | 2 | INT-5-9 | 2 | INT-7-4 | 1 |
| INT-4-4 | 17 | INT-5-10 | 5 | INT-7-5 | 10 |
| INT-4-5 | 6 | INT-5-11 | 6 | INT-7-6 | 6 |
| INT-4-6 | 5 | INT-6-1 | 3, 11 | INT-7-7 | 9 |
| INT-4-7 | 15 | INT-6-2 | 4 | INT-7-8 | 8 |
| INT-4-8 | 5 | INT-6-3 | 13 | INT-7-9 | 10 |
| — | — | INT-6-4 | 12 | INT-7-10 | 17 |
| — | — | INT-6-5 | 18 | INT-7-11 | 23 |
| — | — | — | — | INT-7-12 | 1 |
| sp4 Task 14 e2e | 7 | | | | |

## Open questions (owner input wanted; none blocks the feature branches)

1. **Counters across devices** take the maximum, not a sum (`runs`, `attempts`). A sum would need per-device counters. Default: max.
2. **Gating trusts the browser's grade.** The server never writes progress; only the leaderboard is verified. Default: keep it this way (personal progress).
3. **`review` status pill.** A8 labels `draft` only, so `review` items show as normal. Default: no pill on `review`.
4. **INT-C-10 format additions** (`difficulty`, authored bonus goals, mode descriptions, per-mode calibration for `c-l0-far-and-busy`, declared dynamic needs): each one changes format v1. Default: rule on them one at a time when INT-C-10 starts.
5. **Event log growth.** Every bench run and step view is one event (about 300 B). Default: no compaction in v1, revisit at 10 000 events per user.
6. **Local accounts** (A4: off). Default: keep sp6's flagged code (unset everywhere) rather than drop the task. Dropping it removes `@node-rs/argon2`.
