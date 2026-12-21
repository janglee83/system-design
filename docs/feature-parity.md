# Feature checklist

Every feature observed while using the reference product on 2026-10-18, mapped to the
sub-project that delivers it, plus where we go further. Each sub-project spec must tick its
rows before it is approved. Features and interaction patterns are matched; all text, visuals
and branding are our own.

Sub-projects: **1** sim engine · **2** content format + validator · **3** canvas editor + Lab ·
**4** lessons + concept map · **5** challenges · **6** progress storage + AI tutor ·
**7** multi-agent content workflow · **A** app shell (part of 3).

## App shell

| Feature | Sub-project | Our extension |
|---|---|---|
| Top navigation: Lab, Learn, Challenges, Leaderboard | A | — |
| Global search / command palette (⌘K) across lessons, challenges, concepts | A | Search inside lesson text and engine docs |
| Language switch VI/EN | A | Missing-translation test (reference had an English string inside Vietnamese text) |
| Light/dark theme | A | Follows OS by default |
| Sign in (Google) | 6 | Local accounts too, for internal use |
| Profile menu, plan badge | 6 | No paid plan; usage stats instead |
| Onboarding tours (Lab 5 steps, workspace 8 steps) | 3, 5 | Replayable from the help menu |

## Learn

| Feature | Sub-project | Our extension |
|---|---|---|
| Lesson library with search and filters (format, difficulty, topic) | 4 | Filter by curriculum level L0–L6 and by status |
| Lesson cards: number, title, difficulty 1–3, minutes, format, topic, progress | 4 | — |
| Lesson preview: outcomes, model diagram, step list, key ideas | 4 | Prerequisites shown and enforced |
| Reading lessons with numbered steps (observe / analyse / apply) and "mark as read" | 4 | Every lesson also has a check question |
| Guided experiments: steps Observe → Fix it, locked until previous passes | 4 | Wrong-choice feedback per misconception |
| Experiment controls (number steppers, selects), fixed settings list, prediction question | 4 | Prediction is recorded and compared with the result |
| "Earned through experiments" takeaways that unlock as steps pass | 4 | Spaced-repetition review of takeaways |
| Run simulation, run again, skip animation | 1, 4 | — |
| Concept map: map and cards views, grouped by topic, difficulty filter, relations | 4 | Shows which lessons/challenges prove each concept |
| Concept detail: how it works, key points, trade-offs | 4 | Sources listed |

## Experiment bench and Lab canvas

| Feature | Sub-project | Our extension |
|---|---|---|
| Component palette with search, grouped by category | 3 | More components (plan 1b and later) |
| Drag or click to add; drag between ports to connect | 3 | Keyboard-only connect |
| Edge kinds coloured by type (HTTP, database, cache, messaging) with legend | 3 | — |
| Connection validation with message (incompatible component pairs) | 1, 3 | — |
| Inspector: label, replicas, monthly cost, settings, concurrency, replication, scaling, traffic, resources, circuit breaker | 1, 3 | **World parameters editor** (calibration overrides) and per-node overrides |
| Delete, duplicate, undo/redo, snap to grid, group, auto-layout, fit, zoom, orthogonal edges | 3 | — |
| Keyboard shortcuts sheet | 3 | Button not hidden behind another control (reference bug) |
| Save designs, open saved, start from a challenge's starting architecture | 3, 6 | Unlimited saves |
| Run with animated request dots, busy (amber) / overloaded (red) states | 1, 3 | — |
| Playback: play/pause, scrub timeline, speed | 1, 3 | — |
| Follow request: pick a sampled request, see each hop with timing | 1, 3 | — |
| Bottom tabs: Metrics, Logs, Events, Simulation | 1, 3 | Export run as JSON |
| Traffic settings: profile, total rps, write ratio, consumers per publisher, distinct clients, scenario parameters | 1, 3 | Any workload parameter, plus custom presets |
| Fault injection list (14 kinds), random draw | 1, 3 | No per-run limit; combine several |
| Run usage counter | — | Not needed (no limits) |

## Challenges

| Feature | Sub-project | Our extension |
|---|---|---|
| Challenge list with search, difficulty, status, more filters | 5 | Filter by level and concept |
| Problem statement, numbers, goals, starting architecture | 5 | — |
| Modes per challenge (standard, tight budget, misbehaving servers, chaos) with budgets | 5 | All modes available |
| Rules: allowed component types, max components, max instances, budget, locked starting components | 1, 5 | — |
| Goals with targets and measured values, live estimated cost | 1, 5 | — |
| Save attempt, attempt history, reset | 5, 6 | Diff between attempts |
| Result modal: pass/fail, score /100, stars, replay, next mode | 1, 5 | — |
| "Where did it break?" diagnosis quiz: pick the component, then evidence (slowest request, saturation window) | 1, 5 | — |
| Hints (3 levels, recorded) | 5 | — |
| Explain result with AI | 6 | No daily limit |
| Ask AI about the challenge (Socratic, does not see the design) | 6 | Can optionally see the design |
| AI-chosen chaos mode | 6 | — |
| Leaderboard (cheapest passing design) | 6 | Optional, local |

## Profile and progress

| Feature | Sub-project | Our extension |
|---|---|---|
| Overview: continue where you left off, completed counts, next practice | 6 | Curriculum level 0–100 score |
| Learning tab (paged lesson list with status) | 6 | — |
| Skills map by topic (applied / tried / not tried) | 6 | — |
| Activity feed | 6 | — |
| Saved designs | 6 | — |
| Settings | 6 | — |

## Engine (sub-project 1) parity

| Feature | Plan |
|---|---|
| Same pass/fail per goal as the reference for the same design and scenario | 1a Task 15 |
| Numbers within tolerance (p95 ±15%, availability ±0.5 pt, …) | 1a Task 15 |
| Overridable world parameters and per-node overrides | 1a Tasks 1, 4, 6 |
| Remaining components, faults, behaviors, auto scaling, retries, circuit breaker, rate limit | 1b |

## Sub-project 3 delivery (plan `docs/superpowers/plans/2026-10-20-app-lab.md`)

Every row marked 3 or A, with the task that delivers it, or why it is deferred. Design v2
(`docs/design/build-tasks.md`, tasks DV-1 to DV-11) amended some tasks; where it changed what a row
delivers, the row says so.

| Row | Sub-project | Delivered by | Deferred, and why |
|---|---|---|---|
| Top navigation: Lab, Learn, Challenges, Leaderboard | A | Task 6 | — |
| Global search / command palette (⌘K) across lessons, challenges, concepts | A | Task 32 (lessons, challenges, concept tags, components, commands, both languages, accent-insensitive; also "Show shortcuts" and "Replay the tour") | Our extension "search inside lesson text and engine docs" waits for sub-project 4: there are no lesson pages or engine docs to index yet |
| Language switch VI/EN, with a missing-translation test | A | Tasks 4, 6, 8, 35 (on narrow screens the switch folds into Help, which shows a globe hint) | — |
| Light/dark theme, following the OS by default | A | Tasks 5, 6 | — |
| Onboarding tours (Lab, workspace), replayable from the help menu | 3, 5 | Lab: Task 33 as amended by DV-10, a first-run checklist (5 tasks that tick themselves) with "Chỉ cho tôi" coach steps, replayable from Help and ⌘K | The challenge workspace tour belongs to sub-project 5, which builds that workspace |
| Component palette with search, grouped by category | 3 | Task 12 as amended by DV-3 (category rail and drawer, search across categories, hover card) | "More components" is engine work (plan 1b). The palette, inspector and translations pick new kinds up from `listComponents()`; the completeness test forces their catalog keys |
| Drag or click to add; drag between ports; keyboard-only connect | 3 | Tasks 12, 13, 16, 34 (C connects from the focused node, announces the result and returns focus) | — |
| Edge kinds coloured by type, with legend | 3 | Task 11 as amended by DV-5 (legend in the controls cluster, counts per kind) | — |
| Connection validation with a message | 1, 3 | Tasks 13, 14 | — |
| Inspector: label, replicas, monthly cost, settings, concurrency, replication, scaling, traffic, resources, circuit breaker; world parameters editor and per-node overrides | 1, 3 | Tasks 15, 21: label, replicas, cost, every engine `ConfigField` (resources: vCPU and memory; replication: read replicas; balancing method), per-node overrides, world parameters; groups can be renamed and ungrouped | Concurrency, auto scaling, per-node traffic and circuit breaker settings do not exist in the engine yet (plan 1b). They will render with no UI change because the inspector is driven by `ConfigField` metadata |
| Delete, duplicate, undo/redo, snap to grid, group, auto-layout, fit, zoom, orthogonal edges | 3 | Tasks 10, 16, 17 | Orthogonal edges: replaced on purpose by curved edges in Design v2 (`docs/design/design-system.md` §6.1, DV-5), the owner's choice for readability; everything else in the row is delivered |
| Keyboard shortcuts sheet, button not hidden | 3 | Task 33: the sheet opens with ?, from Help → Phím tắt, and from ⌘K; it lists the one shortcut table (`shortcuts.ts`) | — |
| Save designs, open saved, start from a challenge's starting architecture; unlimited saves | 3, 6 | Tasks 29, 30, 31 (a challenge also pins its goals and mode before the first run) | Storage in an account (sync across devices) is sub-project 6; designs stay in this browser until then |
| Run with animated request dots, busy/overloaded states | 1, 3 | Tasks 26, 27 | — |
| Playback: play/pause, scrub, speed | 1, 3 | Task 25 | — |
| Follow request: pick a sampled request, see each hop with timing | 1, 3 | Task 28 | — |
| Bottom tabs Metrics, Logs, Events, Simulation; export run as JSON | 1, 3 | Tasks 23, 24 | — |
| Traffic settings: profile, total rps, write ratio, consumers per publisher, distinct clients, scenario parameters; any workload parameter and custom presets | 1, 3 | Tasks 18, 19 | "Consumers per publisher" can be set as a scenario parameter and is saved, but the engine does not read it until plan 1b adds messaging; the UI says so next to the field |
| Fault injection list (14 kinds), random draw; no limit, combine several | 1, 3 | Task 20 | 10 of the 14 kinds are listed but disabled ("coming soon") until plan 1b implements them; `capabilities()` switches them on with no UI change |
| Run usage counter | — | — | Not needed: there are no run limits |

Beyond the rows: "Where did it break?" in the Lab names the cause the run's evidence points to (an
outage first, then unreachable nodes, rejections, a partial outage, peak busy last). The challenge
diagnosis quiz itself is sub-project 5.

### Done when (spec §12)

| Item | Status | Evidence |
|---|---|---|
| Every row marked 3 or A is implemented, or listed as deferred with a reason | Done | The table above: 20 rows, each with a task, a deferral reason, or both |
| The e2e suite passes in CI, including axe | Locally done; CI pending on the PR | Local gate on the final commit: lint, typecheck, unit, production build and Playwright (functional, axe, visual, performance) all pass. The `web` workflow run on the PR is the CI evidence |
| The performance targets in §7 are met and recorded | Done locally; CI row pending | `docs/perf/lab.md`: first load 290 ms (< 2 500), 30-node run 3.9 ms (< 50), playback frame median 16.7 ms (≤ 17.5) |
| No hard-coded user-facing string outside the message catalogs | Done | `i18next/no-literal-string` in `pnpm --filter @sd/web lint` is clean; the vi/en parity and catalog-key tests pass |
