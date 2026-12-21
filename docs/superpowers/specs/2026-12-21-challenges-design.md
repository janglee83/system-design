# Sub-project 5: Challenges — Design

Date: 2026-12-21
Status: Draft, waiting for owner approval

## 1. Goal

Turn the challenge entry points that sub-project 3 built into real challenge play. A learner:

1. finds a challenge on the Challenges page;
2. reads its brief and picks a mode;
3. builds a design in the Lab;
4. gets each run graded against the mode's goals and budget, with a score, stars and "Where did it
   break?";
5. asks for hints one at a time when stuck;
6. keeps a history of attempts with a best result per mode;
7. passes the level's exit challenge (a milestone) to open the next level.

This sub-project covers every feature-parity row marked **5** (`docs/feature-parity.md`,
"Challenges", plus the challenge workspace tour in "App shell"). Rows shared with 6 (attempt
storage in an account, leaderboard, AI) get a contract here and no implementation.

Product rules from the engine spec (§1.1) still apply:

- All text and visuals are our own, in Vietnamese and English.
- The app never calls the reference site.
- The engine emits codes; the UI turns them into words.
- Grading is the engine's (`grade`, engine spec §4.4). This sub-project maps the engine's verdict to
  stars and score. It never re-implements pass/fail per goal.

### 1.1 Parallel development

Sub-projects 1b, 4, 5, 6 and 7 are built at the same time on separate branches. Each one targets
`release/v1`. Because of that, this sub-project follows four rules:

- **Own module.** New code lives in `apps/web/src/features/challenges/**`, in the new route
  `app/[locale]/(shell)/challenges/[id]/`, and in new e2e files `apps/web/e2e/challenges-*.spec.ts`.
- **Additive hooks only.** A shared file changes only by adding an optional prop, an optional
  context or a new key. When no challenge is active, the shared code behaves exactly as it does on
  `release/v1`. §10 lists every shared file.
- **Own i18n namespace.** Every new key sits under `challenges.*`. Existing keys outside it, such as
  `challengeMode.*`, `goals.*`, `verdict.*` and `metric.*`, are read and never changed.
- **No cross-module wiring.** The module talks to lessons (4), accounts, leaderboard and AI (6), the
  content workflow (7) and engine 1b only through the contracts in §11. In this branch each contract
  has a local default or a test fake. The real connections are the integration tasks INT-5-n in
  the plan. They run on their own branch after the feature branches land.

## 2. Where things live

```
apps/web/
  app/[locale]/(shell)/challenges/page.tsx         list (rewritten to render the module)
  app/[locale]/(shell)/challenges/[id]/page.tsx    brief, modes, hints preview, history (new)
  app/[locale]/(shell)/lab/page.tsx                passes the challenge extension to the Lab (additive)
  src/features/challenges/
    model/        pure logic: stars, score, official-run check, unlock, hints, diff, diagnosis, submission
    content/      server-only: public challenge data, prose parsing, content hash
    store/        ChallengeAttemptStore interface, IndexedDB adapter, memory fake, React hooks
    list/         list page components and filters
    brief/        brief page components and history
    lab/          the Lab extension: attempt bar, hints panel, result slot, diagnosis quiz, coach
    contracts.ts  everything other sub-projects may import (§11)
```

Routes:

| Route | What it shows |
|---|---|
| `/{locale}/challenges` | The list, grouped by level, with filters |
| `/{locale}/challenges/{id}?mode=` | The brief: scenario, goals, mode cards, rules, hints, history, "Start the challenge" |
| `/{locale}/lab?challenge={id}&mode={m}[&attempt={attemptId}]` | Attempt workspace: the existing Lab plus the challenge extension |

## 3. Challenge data in the app

### 3.1 Public challenge data (server only)

`loadPublicChallenge(id, locale)` reads `content/challenges/<id>/challenge.json` and the prose file
for the locale. It returns `PublicChallenge`:

```ts
interface PublicChallenge {
  id: string;
  level: string;                 // "L0"
  title: string;                 // from the prose front matter, for the locale
  scenario: Block[];             // "## Bối cảnh" / "## Scenario", parsed (§3.2)
  outcome: Block[];              // "## Mục tiêu" / "## Outcome"
  hints: { id: string; text: Inline[] }[];  // h1..hN in the order of challenge.json `hints`
  prerequisites: string[];       // lesson ids
  lockedNodes: string[];
  limits: { maxNodes: number | null; maxInstances: number | null; allowedKinds: string[] | null };
  goals: Goal[];                 // without the implicit budget goal
  modes: PublicMode[];           // id, budgetPerMonth, faults, workloadOverride
  start: SimInput;               // graph and scenario, normalized as from-challenge.ts does
  contentHash: string;           // first 12 hex of sha256(challenge.json bytes)
  exit: { mode: string } | null; // set when a level's exitCheck names this challenge
}
```

**The solutions never reach the browser.** `reference` and `naive` designs from `challenge.json`
are dropped on the server. A unit test checks that the serialized object has no `reference` or
`naive` key at any depth. An e2e test checks that the HTML and RSC payloads of the brief and the
Lab do not contain the reference graph of `c-l0-first-launch`.

Challenges listed in `curriculum.json` but without a folder (roadmap stubs) get a
`PublicChallengeStub` instead. It has the title, brief, modes and budgets from the curriculum, and
the readiness `waiting`. The brief page shows it read-only, with "Waiting for the simulator".

### 3.2 Prose

A small server-only parser in the module reads the front matter (`id`, `title`) and the three
challenge sections. Its output is a list of blocks: paragraphs, bullet lists, and inline
**bold**, `code` and plain text. Hint items are keyed by the bold id (`- **h1**: …`, content spec
§5). The parser outputs data and React renders it, so no HTML string is ever injected. It adds
no dependency. If sub-project 4 introduces a shared markdown renderer, switching to it is an
integration task (INT-5-11).

## 4. Challenge list (`/challenges`)

- **Layout:** design-system §11 ("Challenge list"). Milestones are grouped by level, with a rail
  showing progress ("Tiến độ", N / 44) and "How it is scored". The existing `challenge-progress`
  test id and its text format stay.
- **Row:**
  - title, which links to the brief;
  - level;
  - number of modes;
  - base rps;
  - readiness pill;
  - status: not started / tried / passed;
  - best stars (★ 0–3, plus text);
  - the prerequisite lessons as links.
  - A ready, unlocked row keeps its quick **Vào Lab** link, which opens the primary mode (§8.4) in
    the Lab, so existing journeys keep working.
- **Filters** (all client-side, combinable, mirrored in the URL query so they can be shared):
  - search over the title in both languages, accent-insensitive (the same folding as the command
    palette);
  - level (L0–L6);
  - status (not started, tried, passed, 3 stars);
  - readiness (playable now, waiting);
  - concept: the union of the concepts of the challenge's prerequisite lessons, from
    `curriculum.json`;
  - difficulty: derived from the level until content has a `difficulty` field (INT-5-8).
- **Locked levels** follow §8. Their rows are dimmed, say why, and open a read-only brief.

## 5. Brief (`/challenges/{id}`)

Layout: design-system §11 "Challenge brief" (grid 1fr · 380).

- **Main column:**
  - breadcrumb and readiness pill;
  - title;
  - the scenario;
  - "Goals in every mode", as goal tiles that use the existing goal labels;
  - "Pick a mode", as a radiogroup of mode cards. Each card has the budget in mono with "/month",
    one line on the conditions (faults and workload changes, generated from data), and the
    learner's best stars and score for that mode;
  - "Hints", described in §7. The brief shows only hints that are already revealed. New hints are
    revealed in the Lab.
  - "Your attempts", the history table described in §9.
- **Rail:**
  - the start design as a static preview of the locked start nodes;
  - the rules: maximum components, maximum instances, and allowed kinds as pills;
  - the primary button **Start the challenge · {mode}**;
  - the note "Attempts are saved in this browser" (no promise of an account, as product default 4
    requires).
- An unknown id renders the existing not-found page.

## 6. Attempt in the Lab

The Lab page passes `extension={<ChallengeLabExtension … />}` when the design carries a challenge
reference. That happens on a `?challenge=` start, or when a saved design or draft has
`design.challenge`. The extension sits inside the Lab's store providers and reads and writes only
through the existing store APIs (`useDesignApi`, `useRunsApi`, `useCheck`, …).

### 6.1 Attempt bar

The bar sits in the goals strip and in the verdict strip, through the new optional
`LabExtensionContext` (§10). It contains:

- **Mode switcher** (select). It switches the scenario to the other mode and keeps the learner's
  graph. The swap is one undoable `apply` step that changes the workload, the faults and
  `challenge.mode` and `challenge.goals`.
- **Live estimated cost** against the budget, for example `$240 / $300`. The cost is the sum of the
  per-node costs the check store already computes (app-lab R10). It turns `over` when above budget.
- **Hints** button with a count (`Hints · 1/3`). It opens the hints panel.
- **Attempts** button. It opens the attempt panel: this session's graded runs and the stored best
  for the mode.
- **Restore challenge conditions.** This button shows only when the run would not count (§6.2).

The live cost and the hints button stay reachable while a verdict is open. The verdict strip
receives the same extension.

### 6.2 Official runs

Runs graded against a challenge count as an **attempt** only when the input the engine ran is the
challenge's scenario. `officialCheck(input, publicChallenge, mode)` compares:

- `workload` deep-equal to `start.workload` with the mode's `workloadOverride` applied;
- `faults` equal to the mode's faults (order-insensitive by `kind`, `target` and `atMs`);
- `durationMs`, `seed` and `calibration` equal to the start's (calibration overrides empty unless
  the start sets some);
- every locked node present with the start's kind, config and replicas;
- `graph` within `limits`. The engine's `validateGraph` already refuses a run that breaks limits,
  and the check repeats it as defence in depth.

A run that fails any check still runs and shows its verdict. The verdict is tagged **Practice run
(not counted)** with the first reason in words, and is not recorded. Nothing in the Lab panels
gets locked, so the learner can still explore. **Restore challenge conditions** resets workload,
faults, world parameters, duration and seed in one undoable step.

### 6.3 Recording

After every official graded run, the extension (subscribed to the run store) writes an `Attempt`
(§9) to the `ChallengeAttemptStore`. The write happens after the verdict renders and never delays
it. A failed write shows a toast and leaves the run on screen.

## 7. Grading, stars and score

Pass/fail per goal is the engine's verdict for the goals the run was sent with: the challenge
goals plus the implicit `budget` goal (`costPerMonth <= budgetPerMonth`, content spec §4). The
module adds a pure mapping `gradeAttempt(verdict, metrics, mode) → AttemptGrade`:

```ts
interface AttemptGrade {
  passed: boolean;      // engine verdict.passed (all goals including budget)
  score: number;        // engine verdict.score (0–100, share of goals met, rounded)
  stars: 0 | 1 | 2 | 3;
  goalsMet: boolean;    // every goal except "budget" passed
  withinBudget: boolean;
  bonus: boolean;       // costPerMonth <= BONUS_RATIO × budgetPerMonth and passed
}
```

**Stars:**

| Stars | Condition |
|---|---|
| ★ | Every challenge goal met, cost over budget |
| ★★ | Every goal met and within budget. This is **passed** |
| ★★★ | Passed, and the cost is at or under 80 % of the budget (`BONUS_RATIO = 0.8`) |
| none | Any challenge goal missed |

The engine's own `verdict.stars` (0–5) is not shown. The Lab keeps showing n/N.

The bonus is computed in TypeScript from the engine's `costPerMonth` with the engine's `<=`
comparison. A unit test grades the bonus goal through `@sd/sim/node` `grade` on fixture runs and
checks that both agree. When content gains authored bonus goals (INT-5-8), they are sent to the
engine with the run and read from the verdict instead.

Hints do not cost stars. The number of hints used is shown next to the result and stored.

**Result display:** the existing verdict strip (design 7A), not a modal. The extension fills the
strip's score slot (design-system §7.3) with the stars (icons plus the text "2/3 sao") and the
score "86/100", and adds actions:

- **Next mode**, when this mode is passed and another exists;
- **Back to the brief**.

A first pass of a mode announces itself and shows a toast. A first pass of a level's exit mode
says which level just opened.

## 8. Hints, unlocking and the milestone flow

### 8.1 Hints

- Hints come from the prose (`h1`, `h2`, `h3`, …) and are revealed **in order**.
- `h1` can be revealed at any time.
- `h(n+1)` can be revealed after `h(n)` is revealed **and** at least one graded run of this
  challenge has happened since that reveal. A disabled button says why ("Try one run with the last
  hint first").
- Reveals are stored per challenge, not per mode, with the time of each reveal. They stay revealed
  across sessions.
- The hints panel is a non-modal side sheet. Revealed hints are a list. The next hint is a button
  that reads "Show hint 2 of 3".

### 8.2 Levels

The module decides locking with one pure function, `challengeLock(challenge, levels, passed)`. Its
inputs are the levels from `curriculum.json` and the set of challenges passed in the attempt store:

- **Level gate (hard).** A challenge in level Lk is locked while an earlier level's exit check is
  not passed. The exit check is the named challenge and mode (`levels[].exitCheck`).
- The exit check's `reviewMinScore` part (the level review questions) belongs to sub-project 4.
  This branch reads it through the `ReviewScoreSource` contract, whose local default says
  "satisfied", so only the challenge part gates here. The real source is INT-5-2.

### 8.3 Lesson prerequisites

Lesson prerequisites are **soft**. The brief and the list show the prerequisite lessons, with a
tick for each one done (from the `LessonProgressReader` contract). The local default reports no
lessons done. The real reader is INT-5-3. Starting with unfinished prerequisites opens a confirm
dialog, "You have not done these lessons yet; start anyway?". The rule is one policy constant, so
it is a one-line change to make it hard.

### 8.4 What "passed" means for progress

A challenge is **passed** when its **primary mode** is passed. The primary mode is the exit mode
for a level's exit challenge, and the first mode otherwise. Other modes add stars and are shown
per mode.

### 8.5 Milestone flow

Brief → Start → build and run → verdict with stars → Next mode or Back to the brief. When a pass
completes a level's exit check, the toast says "Level 1 is open". The Challenges list then shows
the next level unlocked. The Learn page does not change in this branch (INT-5-1).

## 9. Attempts, history and best result

```ts
interface Attempt {
  id: string;                    // ulid-like, sortable
  challengeId: string;
  mode: string;
  createdAt: number;
  contentHash: string;           // the challenge version it was graded against
  engineVersion: string;
  graph: Graph;                  // exactly what ran (the SimInput graph)
  metrics: Pick<Metrics, "p50" | "p95" | "p99" | "availability" | "throughputRps" | "costPerMonth" | "requestsRejected" | "requestsTimedOut">;
  goals: { id: string; passed: boolean; measured: number | null }[];
  grade: AttemptGrade;
  hintsUsed: number;
  diagnosis: DiagnosisAnswer | null;   // §12
}
```

- **Best per mode:** passed first, then more stars, then higher score, then lower cost, then the
  earliest. One pure comparator `betterAttempt(a, b)` decides it.
- **Retention:** per challenge and mode, keep the best attempt plus the latest 50. Older ones are
  pruned on write.
- **Stale content:** an attempt whose `contentHash` differs from the current challenge is labelled
  "graded on an earlier version". It still counts for best and passed. The owner can make it not
  count with one policy constant.
- **History on the brief:** a table per mode with time, stars, score, cost and hints, and a
  "best" marker. Its actions:
  - **Open in the Lab**: `?challenge=&mode=&attempt=`. The extension loads the attempt's graph into
    the design in one `replace`.
  - **Compare**: pick two attempts and see a diff (§9.1).
  - **Reset this mode**: deletes that mode's attempts after a confirm. Revealed hints remain.
  - **Reset challenge**: deletes all attempts and hints after a confirm.

### 9.1 Diff between attempts

`diffGraphs(a, b)` is pure. It lists nodes added and removed, and changes to replicas, config keys
and kind, plus edges added and removed. Metric deltas (p95, availability, cost, score) show with
up and down arrows and words, never colour alone.

## 10. Shared files and additive hooks

| Shared file | Change |
|---|---|
| `apps/web/src/lab/run/lab-extension.ts` (new, in a shared folder) | `LabExtensionContext` with optional fields: `goalsExtra`, `verdictScore`, `verdictActions`, `verdictTag`, `onWhy`. The default value is `null` |
| `apps/web/src/lab/LabApp.tsx` | Optional prop `extension?: React.ReactNode`, rendered inside the providers. Without it, nothing changes |
| `apps/web/src/lab/run/GoalsStrip.tsx` | Renders `goalsExtra` when the context provides it |
| `apps/web/src/lab/run/Verdict.tsx` | Renders `verdictScore`, `verdictTag` and `verdictActions` when provided. `onWhy`, when provided, replaces the "Hỏng ở đâu?" handler and receives the existing `showWhy` as its continuation |
| `apps/web/app/[locale]/(shell)/lab/page.tsx` | Loads the public data of playable challenges and passes `extension`. Reads `?attempt=` |
| `apps/web/app/[locale]/(shell)/challenges/page.tsx` | Renders the module's list instead of `ChallengesView` (the route belongs to this sub-project) |
| `apps/web/messages/{vi,en}.json` | New keys inside `challenges` only |
| `apps/web/src/i18n/same-in-both.ts` | Entries appended only if a key legitimately reads the same in both languages |
| `docs/feature-parity.md` | Appends the section "Sub-project 5 delivery" |
| `README.md` | One line in the App section pointing at the challenges flow |

Existing tests stay green unchanged, including the e2e journeys in `challenge.spec.ts` and
`shell.spec.ts`, which use the "Vào Lab" quick link and `challenge-progress`. Visual baselines
for the Lab do not change. The Challenges page changes on purpose: `sweep.spec.ts` only takes
screenshots, and the new pages get new baselines in `e2e/challenges-visual.spec.ts`.

`ChallengesView` in `src/learn/LearnView.tsx` becomes unused. It is not deleted here, because the
file belongs to sub-project 4's area (INT-5-10).

## 11. Contracts with other sub-projects

All of these are exported from `apps/web/src/features/challenges/contracts.ts`. They are
independent of sub-project 4's lesson-progress types, so the two branches never edit the same
file.

### 11.1 Defined here, implemented here (local), backed by 6 later

```ts
export interface ChallengeAttemptStore {
  addAttempt(a: Attempt): Promise<void>;                         // prunes per §9
  listAttempts(challengeId: string, mode?: string): Promise<Attempt[]>;   // newest first
  getAttempt(id: string): Promise<Attempt | null>;
  resetAttempts(challengeId: string, mode?: string): Promise<void>;
  summaries(): Promise<ChallengeSummary[]>;                      // one per challenge with attempts
  hints(challengeId: string): Promise<HintLog>;
  revealHint(challengeId: string, hintId: string, at: number): Promise<HintLog>;
  resetHints(challengeId: string): Promise<void>;
  subscribe(listener: () => void): () => void;                   // fires after any write, also from other tabs
}
export interface ChallengeSummary {
  challengeId: string;
  passed: boolean;                                   // primary mode passed (§8.4)
  bestStars: 0 | 1 | 2 | 3;                          // over all modes
  modes: Record<string, { best: AttemptBrief; attempts: number }>;
  lastAttemptAt: number;
}
export interface HintLog { revealed: { id: string; at: number; runsBefore: number }[]; runsSinceLast: number }
```

The local adapter is IndexedDB database **`sd-challenges`**, version 1. It is separate from
`sd-lab`, so no shared schema bump is needed. It has the stores `attempts` (key `id`; indexes
`byChallengeMode` = `[challengeId, mode]` and `createdAt`), `hints` (key `challengeId`) and `meta`.
Damaged records are skipped and never trusted, as `db.ts` already does. Cross-tab updates go
through a `BroadcastChannel("sd-challenges")`. A memory fake with the same interface serves the
unit tests.

### 11.2 Read by others (sub-projects 4 and 6)

```ts
/** What Learn (4) and Profile (6) need about challenge progress. */
export interface ChallengeProgressSource {
  passedChallengeIds(): Promise<string[]>;
  summary(challengeId: string): Promise<ChallengeSummary | null>;
  subscribe(listener: () => void): () => void;
}
export const challengeProgress: ChallengeProgressSource;   // backed by the active ChallengeAttemptStore
export function ChallengeBadge(props: { challengeId: string }): JSX.Element;  // stars + status, for Learn's milestones
export const challengeHref: (id: string, mode?: string) => string;            // "/challenges/{id}?mode="
```

### 11.3 Needed from others (local defaults in this branch)

```ts
/** From 4: which lessons are done (prerequisite ticks). Default: none done. */
export interface LessonProgressReader { doneLessonIds(): Promise<string[]>; subscribe(l: () => void): () => void }
/** From 4: whether a level's review part of the exit check is met. Default: met. */
export interface ReviewScoreSource { reviewMet(levelId: string): Promise<boolean> }
```

These are injected through `ChallengesProvider` (React context) with the defaults. Integration
swaps the providers' values. Module code does not change.

### 11.4 Leaderboard (6): contract only

```ts
export interface LeaderboardSubmission {
  challengeId: string; mode: string; contentHash: string; engineVersion: string;
  graph: Graph;                                   // the design; the server re-simulates it
  claimed: { passed: boolean; score: number; stars: 0 | 1 | 2 | 3; costPerMonth: number };
  attemptId: string; createdAt: number;
}
export interface LeaderboardClient {
  submit(s: LeaderboardSubmission): Promise<{ accepted: boolean; rank: number | null; reason: string | null }>;
  top(challengeId: string, mode: string, limit: number): Promise<{ name: string; costPerMonth: number; stars: number; at: number }[]>;
}
export function submissionFromAttempt(a: Attempt): LeaderboardSubmission;   // pure, tested here
```

Ranking is the cheapest passing design per mode (feature parity). In this branch the
`LeaderboardClient` is `null`, and no submit button is rendered.

### 11.5 AI tutor (6): contract only

```ts
/** What an "explain this result" or "ask about the challenge" feature may read. No solutions. */
export interface AttemptContext {
  challenge: Pick<PublicChallenge, "id" | "title" | "goals" | "limits" | "modes">;
  mode: string; attempt: Attempt | null; hintsRevealed: string[];
  includeDesign: boolean;   // the learner's choice (feature parity: "can optionally see the design")
}
export function attemptContext(...): AttemptContext;   // pure, tested here
```

### 11.6 Engine kinds, generically

The module never lists component kinds, fault kinds or metric keys. Goal labels use the existing
`goalLabel`/`metric.*` keys. Mode conditions are generated from `fault.*` and `workload` keys.
Allowed kinds render through the existing component labels and art. A challenge becomes playable
when its kinds appear in the engine's `listComponents()` (the existing `readiness`). When engine
1b adds kinds, metrics or faults, no change is needed here beyond catalog keys that 1b already
owns (INT-5-9 verifies it).

## 12. "Where did it break?" diagnosis quiz

On a **failed official** run, "Where did it break?" first asks two questions in a small dialog
anchored to the verdict strip. After that it shows the existing callout.

1. **Which component broke?** A radio list of the design's nodes (by display label). The answer
   key is the node that `failureCause` (sub-project 3, read-only import) picks.
2. **What shows it?** Three evidence options:
   - the true one, built from the cause kind:
     - an outage event at t;
     - rejections starting at t;
     - a saturation window (busy ≥ 0.95 from t1 to t2, from the timeline);
     - the slowest sampled request's longest hop (from the trace summaries);
   - two distractors built from other nodes' real numbers.

   Options are shuffled with a seeded PRNG from the run input's seed, so the same run gives the
   same order.

Feedback says right or wrong in words and then reveals the callout. Learners can skip the quiz at
any time; skipping goes straight to the callout. Answers are stored on the attempt (`diagnosis`).
They never change stars or score. In the free Lab and on practice runs the button behaves as it
does today.

## 13. Challenge workspace coach

On the first attempt (`localStorage["sd-challenge-coach"]` unset), a 4-step coach uses the
existing `CoachBubble` (read-only import). The steps are goals and mode, live cost, hints, and
run and result. It can be dismissed with Esc and replayed from the attempt panel. Adding it to the
Help menu is shell work (INT-5-10).

## 14. Anti-tamper note

**Grading runs on the client and is trusted for now.** The engine runs in the learner's browser.
Attempts live in the learner's IndexedDB, and anyone with devtools can edit them. This is
acceptable while progress is personal and local. The module does three things that keep honest
results honest and make later verification possible:

- the official-run check (§6.2) keeps changed scenarios from counting by accident;
- the reference solutions never reach the browser (§3.1);
- an attempt stores the exact graph, `contentHash` and `engineVersion`. The engine is
  deterministic and gives byte-identical results natively and in wasm, so a server can re-simulate
  any submitted attempt and get the same verdict.

**Anything shared between users (leaderboard, account progress) must be verified on the server by
re-simulation in sub-project 6** (INT-5-5). A client's claimed verdict is never trusted there.

## 15. Accessibility

- Axe reports no serious violations on the list, the brief (with and without history) and the Lab
  attempt. The Lab attempt is checked with the hints panel, the attempt panel and the quiz open.
- Stars are never shown by icon alone. They have text ("2/3 sao") and an accessible name.
  Status and readiness pills use words, and the diff uses words and arrows.
- Mode cards form a `radiogroup` with arrow-key navigation. Filters are labelled controls. The
  hints sheet and the quiz dialog trap and return focus correctly. The quiz is keyboard-complete.
- Announcements (polite) cover: the stars and score after the n/N verdict, a hint revealed, a
  first pass, a level unlocked, a practice-run tag, and a reset.
- Disabled controls (the next hint, locked rows) keep focus and explain themselves
  (design-system §13.9).
- All targets are at least 24×24. Reduced motion turns off the star fill animation.

## 16. Performance

- The list renders 44 milestones and reads summaries with one IndexedDB `getAll`. Its
  interactive time is no worse than today's page (budget: under 1 500 ms local, measured).
- The brief is server-rendered. Attempt history loads after paint.
- Grading adds **no extra simulation**: stars and score come from the run's existing verdict and
  metrics. Recording an attempt happens after the verdict renders, and the median write time is
  under 10 ms (asserted in a unit benchmark with fake-indexeddb as a smoke check, and recorded in
  e2e).
- The Lab's first load and playback budgets (`docs/perf/lab.md`) are unchanged with the extension
  mounted. `perf.spec.ts` runs as is, and a new perf case loads the Lab with a challenge.
- The public challenge data passed to the Lab stays under 50 KB for all playable challenges.

## 17. Testing

- **Unit (Vitest):**
  - stars, score and bonus mapping, including agreement with the engine's `grade` through
    `@sd/sim/node`;
  - the official-run check, for every field;
  - the lock rules;
  - the hint progression;
  - `betterAttempt` and retention;
  - `diffGraphs`;
  - the evidence builder and seeded shuffle;
  - the prose parser;
  - the public-data stripping (no reference or naive);
  - the content hash;
  - `submissionFromAttempt` and `attemptContext`;
  - both store adapters against one shared contract suite (IndexedDB via fake-indexeddb, and the
    memory fake);
  - every new catalog key exists in both languages (the existing completeness tests).
- **Component (jsdom):**
  - list filters;
  - mode radiogroup;
  - hints panel states;
  - verdict slot rendering;
  - quiz flow;
  - history table and diff;
  - the Lab with no extension renders exactly as before (snapshot of the verdict DOM).
- **E2E (Playwright, in Docker):**
  1. List → filter → brief → start the standard mode → build → a failing run shows no stars, then
     the quiz → reveal h1 → run again → pass shows ★★ and the score → the history shows both runs.
  2. A cheap design gets ★★★. A design over budget with every goal met gets ★ and is not passed.
  3. Changing the workload gives "Practice run (not counted)". Restore conditions → the run
     counts.
  4. Next mode keeps the graph and swaps the scenario. Undo restores the previous mode.
  5. Reload: the best result, the stars on the list and the revealed hints persist. Reset this mode
     clears them.
  6. Open an attempt from the history in the Lab, and compare two attempts.
  7. Passing the L0 exit challenge's standard mode unlocks L1 rows on the list.
  8. The reference design never appears in the page payloads.
  9. Language switch on the brief and in an attempt. Axe on every new page and state.
- **Visual:** new baselines for the list, the brief (light and dark) and the verdict with stars.
  They live in `e2e/challenges-visual.spec.ts`, per CPU architecture, as sub-project 3 does it.

## 18. Out of scope

- Account storage, sync, the leaderboard service, AI explanations and AI-chosen chaos mode
  (sub-project 6). Only their contracts are defined here.
- Lesson pages, the level review questions and the Learn page's use of challenge progress
  (sub-project 4, INT tasks).
- Content format additions (`difficulty`, authored bonus goals, mode descriptions) and authoring
  new challenges (sub-projects 2 and 7).
- New engine components, faults and metrics (1b).

## 19. Done when

- Every feature-parity row marked 5 is delivered, or it is listed with its INT task and a reason,
  in "Sub-project 5 delivery".
- The unit, component and e2e suites pass in CI, including axe. The existing suites pass
  unchanged.
- The performance numbers in §16 are recorded in `docs/perf/challenges.md`.
- No string is hard-coded outside the catalogs, and every new key is under `challenges.*`.
- The plan's "Integration tasks" section lists every cross-module connection.
