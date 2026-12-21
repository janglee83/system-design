# Sub-project 4: Lessons and concept map — Design

Date: 2026-12-21
Status: Draft, waiting for owner approval

## 1. Goal

Turn the Learn placeholder into the place where a beginner actually learns:

- a **lesson reader** that renders the bilingual prose of `content/lessons/<id>/{vi,en}.md`;
- **embedded experiments** that run the lesson's scenario on the real engine, inline, and can open
  it in the Lab;
- **checks** (reading-lesson quizzes) and the **level review** that, together with the exit
  challenge, opens the next level;
- the **learning path** over the 7 levels and a **concept map**;
- **progress** stored in this browser (IndexedDB) behind a `ProgressStore` contract that
  sub-project 6 backs with an account later.

It covers every feature-parity row marked **4** in `docs/feature-parity.md` (§13 maps each row).
The product rules still apply: all text and visuals are our own, in Vietnamese and English; the
app never calls the reference site; the engine emits codes and the UI turns them into words.

### 1.1 Parallel development and the integration rule

Sub-projects 1b (engine), 4, 5 (challenges), 6 (accounts and AI) and 7 (content workflow) are
built at the same time on separate branches that all target `release/v1`. Two owner rules shape
this spec:

1. **Own modules.** New code lives in sub-project 4's own folders (§3.1). Shared files get small,
   additive changes only, and each one is listed in the plan.
2. **No cross-module wiring on this branch.** Sub-project 4 builds against the contracts it
   declares (§11) and uses local stubs and fakes for the other sides. Every place where it must
   connect to 1b, 5, 6 or 7 is listed as an integration task (`INT-4-n`, plan's final section).
   Those tasks run on their own branch after the feature branches land in `release/v1`.

The engine's existing generic APIs (`listComponents()`, `capabilities()`, `run`) are not "another
sub-project's implementation"; they shipped with sub-projects 1a and 3. Sub-project 4 reads them,
so new component kinds from 1b show up without code changes. The proof that they really do is an
integration task.

## 2. What exists today

| Piece | State | Used by this spec |
|---|---|---|
| `content/lessons/*` | 13 L0 lessons (9 experiments, 4 readings), all `status: "draft"`, validated by `sim-cli content validate` | Read as-is; the format does not change |
| `content/curriculum.json` | 136 lessons (13 written, 123 roadmap stubs), 44 challenges, per-item `engine.needs` and `readiness` | Path, readiness, concepts |
| `apps/web/src/learn/*` | 11A path placeholder: level strip, stations, "Sắp có" pills, `gating.ts`, a two-field `progress-store.ts` that nothing writes yet | Kept and extended (§3.1) |
| `apps/web/src/content/load.ts` | `loadCurriculum`, `loadChallenge`, `contentIndex`, server only | Reused; lesson loading is added in our own module |
| Engine worker, `EngineProvider` in the shell layout | `run` with optional goals returns metrics, events, timeline and a `Verdict` | Experiments run through it |
| Design system v2 §11 | Learn list, lesson page, figure card, misconception callout, next bar | Built as written |
| Product default 4 (decisions.md) | Progress in this browser behind one interface | §9 |
| Product default 5 | Levels gated by the previous exit check; locked items previewable | §8 |

## 3. Architecture

```
server (RSC)                                   client
───────────────────────────────────────        ─────────────────────────────────────────
loadLesson(id)  ─ lesson.json (zod)            LessonShell (steps, TOC, next bar)
                ─ vi.md / en.md                  ├─ ExperimentBench ── engine worker (run + goals)
parseProse(md) → sections, keyed items           ├─ CheckQuiz
renderMarkdown(mdast) → React (sanitized)        └─ useProgress() ── ProgressStore
lessonSteps(sections) → Step[]                                          ├─ LocalProgressStore (IndexedDB)
conceptGraph(curriculum, concepts.json)                                 └─ (sub-project 6: account store)
layoutConceptMap(graph) → positions (elkjs)    ConceptMap (SVG) / ConceptCards
```

- Prose is parsed and rendered **on the server** into React elements. The browser gets HTML plus
  the small interactive islands; no markdown parser ships to the client.
- Interactive parts (steps, experiment, quiz, progress) are client components. They receive
  plain data and pre-rendered React nodes (question text, option labels, feedback) as props.
- Experiments run on the shell's existing engine worker. No new worker and no engine change.

### 3.1 Module layout (own folders)

```
apps/web/app/[locale]/(shell)/learn/[lessonId]/page.tsx        lesson page, or the outline of a planned lesson
apps/web/app/[locale]/(shell)/learn/review/[levelId]/page.tsx  level review quiz
apps/web/app/[locale]/(shell)/learn/concepts/page.tsx          concept map and cards
apps/web/app/[locale]/(shell)/learn/concepts/[conceptId]/page.tsx
apps/web/src/learn/content/      server-only loaders, prose parser, markdown renderer, steps
apps/web/src/learn/reader/       LessonShell, Toc, StepView, NextBar, callouts, TermsAside
apps/web/src/learn/experiment/   control paths, input building, choice matching, bench UI
apps/web/src/learn/check/        quiz model and UI, level review
apps/web/src/learn/progress/     the ProgressStore contract, local adapter, merge, provider
apps/web/src/learn/path/         Learn home (path, list view with search and filters)
apps/web/src/learn/concepts/     concept graph, layout, map and cards
apps/web/src/learn/readiness.ts  runtime readiness (curriculum + live engine capabilities)
apps/web/e2e/learn-*.spec.ts
content/concepts/concepts.json   concept titles, topics, one-line summaries (§7.1)
```

The existing `src/learn/*` files stay where they are. `LearnView.tsx` also holds
`ChallengesView` and `Milestone`, which sub-project 5 is likely to change, so sub-project 4 does
**not** edit that file. It adds `path/LearnHome.tsx` and points `learn/page.tsx` at it. The old
`LearnView` export goes away in an integration task once sub-project 5 has landed (INT-4-6).

## 4. Content loading and markdown rendering

### 4.1 Loading

- `loadLesson(id)` (server only) accepts ids matching `^l[0-6]-[a-z0-9-]{2,60}$` and reads
  `content/lessons/<id>/{lesson.json, vi.md, en.md}`. A zod schema mirrors the generated `Lesson`
  type. A file that does not parse returns `null` and is logged, and the page shows "not found".
  The validator in CI should make this impossible, but the app never trusts a file blindly.
- Lessons are read per request and memoised in-process by id (content changes only on deploy).
  Pages stay dynamic, like today's pages, so the middleware's per-request CSP nonce keeps working.
- `learnIndex(curriculum)` gives the client a slim index: id, level, titles, kind, minutes,
  difficulty, concepts, prerequisites, readiness, status and `hasFolder`.

### 4.2 Prose parsing

`parseProse(markdown)` uses `unified` + `remark-parse` + `remark-gfm` and returns:

- `frontMatter`: `id` and `title` (a tiny YAML subset: `key: value` and `key: "quoted"`; no YAML
  library);
- `sections`: one per `##` heading, with the heading text, a stable slug, its role
  (`outcome | picture | terms | misconceptions | experiment | questions | feedback | takeaways |
  free`) found from the fixed heading table (content spec §5) in that language, and its mdast;
- `keyed`: a map from key (`M1`, `q1`, `q1.b`, `B`, `h1`) to the list item's content after the
  bold key, collected from every section, with the section it came from.

Unknown `##` headings ("Bước 1: quan sát", "Review questions", "Coming later: the experiment")
are `free` sections. Nothing in the prose is executed or interpreted beyond this.

### 4.3 Steps

Design decision 11 asks for one step per screen. `lessonSteps(sections)` maps sections to steps:

| Step | Sections |
|---|---|
| 1 Intro | Outcome + Picture it first |
| 2 Terms | Terms |
| 3 Misconceptions | Common misconceptions (each `Mx` as a callout) |
| 4…k | each `free` section between Misconceptions and Experiment/Questions, in order |
| k+1 Experiment or Questions | the interactive step: the section's prose, then the bench or the quiz |
| k+2 Takeaways | Takeaways, then every later section except Feedback (review questions, "coming later") |

Feedback is never a step. Its keyed items are data for the experiment and the quiz. Step titles
are the section headings, so they are always in the page's language.

### 4.4 Rendering and sanitization

- `renderMarkdown(mdast)` runs `remark-rehype` (`allowDangerousHtml: false`), then
  `rehype-sanitize` with an explicit allow-list, then `hast-util-to-jsx-runtime` to React
  elements. `dangerouslySetInnerHTML` is never used.
- Allowed elements: `p, strong, em, code, pre, ul, ol, li, a, table, thead, tbody, tr, th, td,
  blockquote, h3, h4, br, hr, del`. Raw HTML in markdown is dropped (remark does not parse it into
  elements, and sanitize removes anything left). No `style`, no event attributes, no `id` from
  content (ids are generated), no images (lessons have none; figures are our own components).
- Links: `http:` and `https:` only. External links get `rel="noopener noreferrer nofollow"`,
  `target="_blank"` and an "opens in a new tab" hint for screen readers. A link to the reference
  site's domain is dropped and fails a content test. Links are never fetched by the app.
- Tables get a scroll wrapper and `scope="col"` headers. Inline code uses the mono font.
- The output needs no inline script and no new CSP source, so `pageCsp` does not change.

## 5. The lesson page

Layout follows design-system §11 "Lesson page": TOC 210 · reading 640 · aside ≥ 220, max 1180,
reading text 16/26.

- **TOC** (sticky): back link "Học / Cấp N", a 4 px progress bar (steps seen ÷ steps), step links
  with a 20 px number circle (done `ok` with a check, current `accent` 600). Steps are freely
  navigable. The interactive step shows a lock-free state; only the bench's own phases lock
  (§6.3).
- **Reading column:** meta line (kind · minutes · difficulty dots with a word in the tooltip ·
  "Bản nháp" pill when `status` is `draft`), title (display), the current step.
- **Misconception callout:** `busy-soft`, 3 px `busy-line` left border, label "Hiểu lầm thường
  gặp (M1)".
- **Aside:** "Thuật ngữ trong bước này": the Terms entries whose bold term appears in the current
  step's text (accent-insensitive match); empty means the card is hidden.
- **Next bar:** previous step (secondary) and next step (primary). On the last step the primary
  button is **Hoàn thành bài** (Finish). It is enabled when the lesson's gate is passed (§6.4,
  §7.2) and otherwise says why.
- **URL:** `/learn/<id>?step=<n>` (1-based). The step is also saved to progress, so "Tiếp tục"
  returns to it. Changing step moves focus to the step heading and announces it.
- **Prerequisites:** listed under the title as links. When some are not done, a banner says so
  (§8.2).
- **Planned lesson** (roadmap stub, no folder): the same URL shows an **outline page**: title,
  level, minutes, kind, concepts, prerequisites, and what the experiment waits for, with the
  "Đang được viết" pill. Search and the concept map can link to it.

## 6. Embedded experiments

### 6.1 Building the input

- `applyControl(input, path, value)` sets one value inside a copy of `experiment.base` for the
  paths in content spec §3.1: `workload.<field>`, `calibration.<field>`, `durationMs`, `seed`,
  `graph.nodes[<id>].replicas`, `graph.nodes[<id>].config.<key>`, `faults[<i>].atMs`. Any other
  path, a missing node, or a prototype key (`__proto__`, `constructor`, `prototype`) throws; the
  validator guarantees authored paths are fine.
- `experimentInput(experiment, values)` applies every control (unset → `default`) and fills
  `seed: 1` when it is absent (content ruling).
- **Parity with the validator:** a unit test runs every written experiment lesson through
  `@sd/sim/node` with `experimentInput` and asserts what `sim-cli content validate` asserts: the
  correct choice passes every goal, and each wrong choice fails exactly its `failsGoals`. If the
  TS path logic ever drifts from the Rust one, this test fails.

### 6.2 The bench (figure card)

A design-system "figure card" inside the experiment step:

- **Diagram strip** (170 px): the base graph's nodes as small 1A tiles (`NodeArt`, read-only
  import from the Lab) in breadth-first order from the clients, with the edge kinds between them.
  It is static: not a React Flow canvas.
- **Fixed settings:** traffic (rps, write ratio, profile), faults with time, duration. Values come
  from the base input. Words come from the existing catalog keys (`metric.*`, `fault.*`,
  `profile.*`).
- **Controls:** one row per control. `stepper` → a segmented stepper over the `options` (never
  free input), `select` → the shared `Select`, `toggle` → the shared `Switch`. The label is the
  config field's catalog name when the path ends in a known config key, workload field or
  calibration field; otherwise the control id is looked up under `learn.control.<id>` (a test
  fails on a missing key for any written lesson).
- **Goals:** chips "Độ trễ p95 ≤ 50 ms", which turn `ok` or `over` with the measured value after a
  run. Words for metrics come from `metric.*`, never from content.
- **Run** (accent button, ⌘↵ when focus is in the bench), **Run again** after a result, and
  **Mở trong Lab**.
- **Result:** the verdict ("Đạt 2/2 mục tiêu"), the measured values, and a small timeline chart
  of the busiest node (busy %, queued, rejected) drawn with `uplot`. The chart's cursor sweeps
  over the run in 2 s ("the animation"). **Bỏ qua hoạt ảnh** jumps to the end. Under
  `prefers-reduced-motion` the result shows at once. The sweep has a pause control (WCAG 2.2.2
  does not strictly apply under 5 s, but the control is cheap).

### 6.3 Guided phases: Predict → Observe → Fix it

1. **Predict.** Before the first run: "Với cấu hình ban đầu, hệ thống có đạt mọi mục tiêu
   không?" (yes or no). This structured prediction needs no content change. The prose's own
   "predict before you run" paragraph stays in the step text above.
2. **Observe** (unlocked by a prediction): runs the default control values. The result is
   compared with the prediction ("Bạn đoán: không đạt. Kết quả: không đạt"), and the comparison is
   recorded (feature-parity extension "prediction is recorded and compared").
3. **Fix it** (locked until Observe has run; it says why): the learner changes the controls and
   runs as often as they like. If the defaults already pass every goal, Fix it is skipped and the
   experiment counts as passed.

Feedback after each Fix-it run:

- The current values **match a choice** (every control equals the choice's `set`, unset =
  default):
  - correct choice: success, plus the `- **A**:` feedback item when it exists;
  - wrong choice: that choice's feedback item and its misconception as a callout (`Mx` text from
    the Misconceptions section). The misconception id is recorded.
- **No match:** the verdict decides. All goals met: success ("Bạn tìm được một cấu hình khác cũng
  đạt"). Otherwise, generic feedback per failed goal with its measured value. Nothing is guessed.
- The **pass** comes from the engine's `Verdict` for the experiment's goals, not from matching.
  Any passing configuration passes.

### 6.4 Lesson gate and completion

An experiment lesson is passable when a Fix-it run (or the Observe run, when the defaults pass)
meets every goal. **Hoàn thành bài** then marks the lesson done. Leaving mid-way keeps the phase,
the control values and the prediction.

### 6.5 Open in the Lab

**Mở trong Lab** goes to `/lab?lesson=<id>&v=<values>`. `v` holds the control values as
`id:value` pairs, each checked against the control's options on the server. The Lab page builds a
design with `designFromLesson(lesson, values)` (our module): nodes, edges, workload, faults,
duration, seed, calibration, positions as for challenges, nothing locked, named after the lesson.
This needs one small additive branch in `app/[locale]/(shell)/lab/page.tsx` and `LabApp`'s
query-clearing helper (shared files, §14). The Lab is sub-project 3's finished module, not a
parallel one.

### 6.6 Engine errors

When the engine is loading, the bench shows the boot state. A failed run shows the existing
engine error text (`engineError.*`) with a retry, and the lesson stays readable. An input the
engine rejects (`EngineRequestError` kind `validation` or `input`) shows the translated issue
codes. That should never happen for validated content.

## 7. Checks, level review and concepts

### 7.1 Reading-lesson checks

- Question text, option labels and feedback come from keyed prose items (`q1`, `q1.a`, `q2` in
  Feedback). The JSON gives types and answers.
- `single`: a radio group. `numeric`: a number field with the unit after it. The answer is
  correct when `|x − answer| ≤ tolerance`. Input accepts both `1.000,5` (vi) and `1,000.5` (en)
  and is parsed by the locale.
- **Submit** grades the whole check at once: per question correct/incorrect (icon plus word),
  the feedback item if any, and the misconception callout for a wrong answer that has one. The
  score is "4/5 · cần 4". **Thử lại** clears the answers. Every attempt is recorded, and the best
  score is kept.
- The lesson's gate is `bestCorrect ≥ passMark`.
- Answers are **not** hidden from the client (they are in the page data). This is a learning
  aid, not an exam. Making the answers secret would need a server and is out of scope.

### 7.2 Level review (exit check, part 1)

`levels.json` says a level's exit check is "pass the exit challenge's mode **and** score at least
`reviewMinScore` on the level's review questions". There is no structured review quiz in the
content format. Sub-project 4 defines it as follows (owner decision D3):

- `/learn/review/<level>` pools every check question of the level's written reading lessons, in
  curriculum order. For L0 that is 4 lessons and about 20 questions.
- The score is correct ÷ total. The best score is stored as a `LevelReviewRecord`.
- The review opens once every written lesson of the level is done. It shows the challenge half of
  the exit check as a second row: "Vượt qua chế độ Tiêu chuẩn của «Quán cà phê trực tuyến»", with
  its state read from progress (sub-project 5 writes it, INT-4-1).

### 7.3 Concepts

- **Data.** `content/concepts/concepts.json` (new, `conceptsFormatVersion: 1`):
  `{ id, titleVi, titleEn, topic, summaryVi, summaryEn, related?: string[] }`. Topics are a fixed
  list with catalog names (`learn.topic.*`): `basics`, `network`, `compute`, `data`, `caching`,
  `messaging`, `reliability`, `consistency`, `operations`, `cost`. Sub-project 4 writes entries,
  in its own words, for the 47 concepts used by the written lessons. A unit test fails when a
  written lesson uses a concept with no entry. Concepts of roadmap stubs may stay without an
  entry; they are then left out of the map.
- **Detail prose** ("how it works, key points, trade-offs") is optional per concept, in
  `content/concepts/<id>/{vi,en}.md` with the headings `## Cách hoạt động / ## How it works`,
  `## Ý chính / ## Key points`, `## Đánh đổi / ## Trade-offs`. It is rendered by the same
  pipeline. Sub-project 4 writes it for at most a few concepts, as a sample. Producing it at scale
  is sub-project 7's workflow (INT-4-5).
- **Graph** (`conceptGraph`, pure):
  - taught by: lessons whose `concepts` contain the id;
  - builds on: A → B when a lesson teaching B has a prerequisite lesson teaching A and no lesson
    teaches both;
  - related: authored `related` entries (both directions);
  - proved by: challenges whose prerequisite lessons teach it;
  - difficulty: the lowest difficulty of the lessons that teach it;
  - learned: any lesson that teaches it is done (per learner, on the client).
- **Map view:** an SVG with topic clusters, laid out on the server with `elkjs` (`layered`,
  direction DOWN, hierarchy across topics, builds-on edges), memoised. Concepts are 28 px pills
  (learned: `ok` fill with a check; not learned: outline). It is pan and zoom free, with a scroll
  container and a fit width. Keyboard: concepts are links in DOM order by topic; arrow keys follow
  builds-on edges; Enter opens the detail. There is a list alternative (the cards view) at all
  times.
- **Cards view:** cards grouped by topic: title, summary, "Học trong: …", difficulty dots.
  Filters: topic, difficulty, learned or not. The view choice is remembered in `localStorage`.
- **Detail page:** title, topic, summary, detail sections when present, "Học trong" lessons,
  "Được kiểm chứng ở" challenges, builds on / leads to / related, and **Nguồn**: the `## Sources`
  list of the lesson research notes (`content/research/<id>.md`) behind its lessons, rendered as
  external links (§4.4). Notes under `content/sources/` are never shown.

## 8. Learning path and readiness

### 8.1 Learn home (11A, extended)

- Header: "Học", the description, the **points chip** "Cấp 0 · 18/100 điểm" (in the page header,
  not the shared top bar), and the view toggle.
- Level strip: as built in sub-project 3, with progress = done ÷ written lessons of that level.
- Path: written lessons are **links** to `/learn/<id>`. Their station shows done, current or
  upcoming. The meta line gains the lesson state ("Đang học · bước 2/5"). Planned lessons stay as
  "Sắp có" stations and link to their outline. Challenge milestones are rendered by the existing
  `Milestone` (unchanged; sub-project 5 owns it).
- At the end of each level's path there is a **level review** station (§7.2), and then the exit
  milestone.
- **Tiếp tục** card: the last lesson touched (`lastLessonId`) if not done, otherwise the first
  unlocked, not-done, written lesson in curriculum order. Its button works, with the step and time
  left.
- **List view (11B):** a search box (accent-insensitive, both languages, over titles, concepts
  and **lesson text**: a plain-text index of each written lesson's prose, built on the server and
  sent with the page, about 60 KB for 13 lessons). Filters: level, format (reading or
  experiment), difficulty, topic, status (done, in progress, not started, coming soon).
- **Points:** level score range `[a, b)` from `levels.json`; points = `a + (b − a) × done ÷
  written` for the current level, rounded down; 100 when L6 is complete. They are derived, never
  stored.

### 8.2 Gating

- **Levels** (default 5, unchanged policy): a level is open when every earlier level's exit check
  is passed. `exitPassed(level, snapshot)` = the challenge's mode is in `passedModes` **and** the
  level review's best score ≥ `reviewMinScore`. `gating.ts` gains this function. The existing
  `lockReasonLevel` keeps its signature for `ChallengesView`, with a new optional parameter for
  review scores.
- **Locked levels** stay previewable: lesson pages open read-only. The bench and quiz are
  disabled with the lock reason, and progress is not written.
- **Lesson prerequisites** (owner decision D2): **shown and soft-enforced**. A lesson with
  unfinished prerequisites opens normally, with a banner "Nên học trước: …" listing links. Nothing
  is blocked inside an open level, because the level gate already enforces order where it
  matters.

### 8.3 Readiness

Readiness = the build-time value from `curriculum.json`, then checked again against the live
engine (`readiness.ts`, pure):

| Readiness | Meaning | Path station | Lesson page |
|---|---|---|---|
| `planned` | roadmap stub, no folder | "Sắp có" pill, link to the outline | Outline page (§5) |
| `not-needed` | reading lesson | normal | Quiz gate |
| `ready` and every `engine.needs` item available live | runnable | normal | Bench |
| `blocked`, or `ready` but a needed kind, fault or metric is missing from `listComponents()`/`capabilities()` | waits for the engine | "Chờ bộ mô phỏng" pill | Prose readable; the bench is replaced by a card naming what is missing (component and fault names from the catalog; dynamic and behavior names from `learn.needs.*`) |

A blocked experiment lesson can still be **finished by reading**. Its record gets
`completedWithoutLab: true`. When the engine later makes it ready, the station shows "Có thí
nghiệm mới" until the learner passes the bench. The live check is what lets 1b's new kinds turn
lessons on without code changes (INT-4-3 proves it).

**Status** (owner decision D4): `draft` and `review` lessons are shown, with a "Bản nháp" pill on
`draft`. Today all 13 are drafts, so hiding them would empty the product.

## 9. Progress

- **Contract:** `ProgressStore` (§11.1). Sub-project 4 ships `LocalProgressStore` and an
  in-memory `MemoryProgressStore` for tests and fakes.
- **Storage:** a new IndexedDB database `sd-learn`, version 1, separate from the Lab's `sd-lab`,
  so neither module bumps the other's schema. Stores: `lessons` (key `lessonId`), `challenges`
  (key `challengeId`), `levelReviews` (key `levelId`), `meta` (key `"meta"`: `formatVersion`,
  `lastLessonId`). The old `sd-lab` kv key `progress` was never written by any code, so there is
  nothing to migrate. The placeholder `progress-store.ts` becomes a thin re-export so that
  existing imports keep working.
- **Merge semantics** (what makes account sync safe later): every record merges monotonically.
  Done never goes back; `passedAt` and `doneAt` keep the earliest; attempts and best scores keep
  the maximum; id lists are unions; `stepIndex` and the last answers or values are
  last-writer-wins by `updatedAt`. `mergeSnapshot` is pure, commutative, associative and
  idempotent (property tests). Sub-project 6 uses it to merge this browser's progress into an
  account.
- **Validation:** everything read from IndexedDB or imported goes through `parseSnapshot` (zod,
  bounded arrays and strings, no prototype keys). Damaged records are dropped, never trusted.
- **Tabs:** writes post to a `BroadcastChannel("sd-progress")`; other tabs reload and notify
  subscribers. Without `BroadcastChannel`, a `storage`-free fallback re-reads on `focus`.
- **Failure:** when IndexedDB is unavailable (private mode, blocked), the store falls back to
  memory and a one-time banner says that progress will not be kept
  ("Trình duyệt đang chặn lưu trữ…"). Wording never promises more than "on this browser"
  (`storage.*` keys).
- **Export and reset:** "Tải tiến độ" (a JSON file) and "Xoá tiến độ trên trình duyệt này" (with
  a confirmation) on the Learn page's overflow menu.

## 10. Search and the command palette

- The Learn list view searches lesson text (§8.1).
- Palette lesson items currently go to `/learn#<id>`. They change to `/learn/<id>`, which is a
  one-line change in `ShellClient.tsx` (shared, §14). Concepts are added as palette items through
  the shell's existing registration mechanism from the Learn pages only. Searching lesson body
  text from the palette would put about 60 KB into every page, so it is deferred (owner decision
  D6).

## 11. Contracts with other sub-projects

### 11.1 `ProgressStore` (implemented by sub-project 6)

File: `apps/web/src/learn/progress/contract.ts`. Sub-project 4 owns it. A change after
`release/v1` needs a note in both specs.

```ts
import type { ConfigValue } from "@sd/content";

export const PROGRESS_FORMAT_VERSION = 1 as const;

export type LessonState = "not-started" | "in-progress" | "done";
export type LevelId = "L0" | "L1" | "L2" | "L3" | "L4" | "L5" | "L6";

export interface ExperimentRecord {
  /** The learner's structured prediction before the first run (§6.3). */
  prediction: { meetsGoals: boolean; at: number } | null;
  /** Whether the Observe run matched the prediction; null before Observe. */
  predictionCorrect: boolean | null;
  observedAt: number | null;
  runs: number;
  /** Authored choice ids the learner's settings matched, first-hit order. */
  matchedChoices: string[];
  /** Misconception ids surfaced by wrong choices. */
  misconceptions: string[];
  passedAt: number | null;
  /** Control values of the first passing run. */
  passingValues: Record<string, ConfigValue> | null;
  /** Last control values (last-writer-wins). */
  values: Record<string, ConfigValue>;
}

export interface CheckRecord {
  attempts: number;
  bestCorrect: number;
  total: number;
  passMark: number;
  passedAt: number | null;
  /** Misconception ids hit by wrong answers. */
  misconceptions: string[];
  /** Last submitted answers (last-writer-wins): question id -> option id or number. */
  lastAnswers: Record<string, string | number>;
}

export interface LessonRecord {
  lessonId: string;
  state: LessonState;
  /** 0-based index of the last step viewed (last-writer-wins). */
  stepIndex: number;
  stepsSeen: number[];
  experiment: ExperimentRecord | null;
  check: CheckRecord | null;
  /** A blocked experiment lesson finished by reading (§8.3). */
  completedWithoutLab: boolean;
  startedAt: number;
  doneAt: number | null;
  updatedAt: number;
}

/** Written by sub-project 5 (challenge play) through `apply`. */
export interface ChallengeRecord {
  challengeId: string;
  /** Mode ids passed at least once. */
  passedModes: string[];
  /** Best score 0–100 over all modes, or null when never scored. */
  bestScore: number | null;
  updatedAt: number;
}

export interface LevelReviewRecord {
  levelId: LevelId;
  /** Best score 0..1. */
  bestScore: number;
  attempts: number;
  updatedAt: number;
}

export interface ProgressSnapshot {
  formatVersion: typeof PROGRESS_FORMAT_VERSION;
  lessons: Record<string, LessonRecord>;
  challenges: Record<string, ChallengeRecord>;
  levelReviews: Partial<Record<LevelId, LevelReviewRecord>>;
  lastLessonId: string | null;
}

export type ProgressChange =
  | { type: "lesson"; record: LessonRecord }
  | { type: "challenge"; record: ChallengeRecord }
  | { type: "levelReview"; record: LevelReviewRecord }
  | { type: "lastLesson"; lessonId: string; at: number };

export interface ProgressStore {
  /** "local" for this browser; "account" for sub-project 6's server-backed store. */
  readonly backend: "local" | "memory" | "account";
  /** Whether writes survive a reload (false for memory, or when IndexedDB is blocked). */
  readonly persistent: boolean;
  /** The whole snapshot; never rejects (damaged or missing data gives an empty snapshot). */
  load(): Promise<ProgressSnapshot>;
  /**
   * Merges the change into what is stored (mergeLesson/mergeChallenge/mergeLevelReview, §9) and
   * resolves with the new snapshot. Idempotent: applying the same change twice changes nothing.
   */
  apply(change: ProgressChange): Promise<ProgressSnapshot>;
  /** Merges a whole snapshot (import, or local -> account on sign-in). */
  merge(snapshot: ProgressSnapshot): Promise<ProgressSnapshot>;
  /** Called after every change, from this tab or another. Returns an unsubscribe function. */
  subscribe(listener: (snapshot: ProgressSnapshot) => void): () => void;
  /** Removes everything this store holds. */
  reset(): Promise<void>;
}

/** Pure helpers exported with the contract (apps/web/src/learn/progress/merge.ts). */
export declare function emptySnapshot(): ProgressSnapshot;
export declare function parseSnapshot(raw: unknown): ProgressSnapshot | null;
export declare function mergeSnapshot(a: ProgressSnapshot, b: ProgressSnapshot): ProgressSnapshot;
export declare function mergeLesson(a: LessonRecord | null, b: LessonRecord): LessonRecord;
export declare function mergeChallenge(a: ChallengeRecord | null, b: ChallengeRecord): ChallengeRecord;
export declare function mergeLevelReview(a: LevelReviewRecord | null, b: LevelReviewRecord): LevelReviewRecord;

/** React wiring (apps/web/src/learn/progress/ProgressProvider.tsx). */
// <ProgressProvider store={store}> — default: a LocalProgressStore created on first use.
// useProgress(): { snapshot: ProgressSnapshot; ready: boolean; persistent: boolean; apply; merge; reset }
```

Obligations of an implementer (sub-project 6): a contract test suite,
`progress/contract-suite.ts` (`runProgressStoreContract(makeStore)`), ships with sub-project 4.
Any `ProgressStore` must pass it. It checks that `load` never rejects, that `apply` is idempotent
and monotonic, that `subscribe` fires after `apply` and `merge`, that `reset` empties the store,
and the merge laws.

### 11.2 Challenge results (sub-project 5)

Sub-project 5 records a challenge result with
`store.apply({ type: "challenge", record: { challengeId, passedModes: [mode], bestScore, updatedAt } })`.
Sub-project 4 reads `snapshot.challenges` for gating, the milestone states and "proved by". On
this branch a fake writes these records in tests and e2e (an e2e-only hook behind
`NEXT_PUBLIC_E2E=1`, like the engine hook). Wiring: INT-4-1.

### 11.3 Engine kinds (1b)

There is no new API. Readiness reads `listComponents()` kinds, `capabilities().faults` and
`capabilities().metrics`. Names come from `component.<kind>` and `fault.<kind>`, which the
sub-project 3 completeness test already forces for every kind the engine lists. Proof: INT-4-3.

### 11.4 AI tutor (sub-project 6)

Sub-project 4 exposes, but does not call, a pure `lessonContext(lesson, locale, record)`: the
lesson title, outcome, current step text, misconceptions surfaced and the last bench values and
verdict, as plain text under 4 KB. It reserves a slot in the lesson aside
(`<LessonAsideSlot name="tutor" />`, empty by default). Wiring: INT-4-4.

### 11.5 Content workflow (sub-project 7)

Content shape: lessons are unchanged. Concepts follow §7.3: `content/concepts/concepts.json` and
the optional `content/concepts/<id>/{vi,en}.md`. Sub-project 4 validates both in TypeScript
tests. Moving that validation into `sim-cli content validate` and having the workflow produce
concept entries is INT-4-5.

## 12. Quality bar

### 12.1 Accessibility

- Axe: no serious or critical violations on the Learn home, a reading lesson (each step), an
  experiment lesson (before and after a run), the review page, the concept map and cards, the
  concept detail, and a planned outline. Both themes.
- Steps: the TOC is a `nav` with `aria-current="step"`. A step change moves focus to the step
  heading (`tabIndex=-1`) and announces "Bước 3 trên 6: …" through the existing `Announcer`.
- Bench: controls are labelled. A run's start, end and verdict are announced (politely), with the
  first failing goal. Goal chips carry an icon and a word, not just colour. The chart has a text
  summary (peak busy, peak queued, rejected total) and is `aria-hidden` itself.
- Quiz: `fieldset`/`legend` per question, native radios. Results are announced and linked with
  `aria-describedby`. The submit result moves focus to the score.
- Concept map: every concept is a focusable link with a full name ("Bộ nhớ đệm, chủ đề Bộ nhớ
  đệm, đã học"). Edges are decorative. The cards view is the equivalent list, one toggle away.
- Reduced motion: the chart sweep and the transitions are off, listened to live (design-system
  §1.4).
- Targets ≥ 24×24. `lang` follows the locale. No English inside Vietnamese UI (the existing
  catalog test).

### 12.2 Performance (local production build in the container, recorded in `docs/perf/learn.md`)

| Budget | Target |
|---|---|
| Lesson page first load (navigation start → step heading visible) | < 1 500 ms |
| Learn home first load | < 1 500 ms |
| Client JS added by the lesson route (gzip, beyond the shell) | < 60 KB |
| Experiment run round trip (click → verdict shown, chart sweep skipped) | < 150 ms |
| Concept map render (47 concepts) | < 200 ms after hydration |
| Server: parse and render one lesson (warm memo) | < 5 ms |

### 12.3 Security

- Sanitized, allow-listed markdown, with no `dangerouslySetInnerHTML` (a lint rule forbids it in
  `src/learn/**`). External links have `rel` set; `javascript:`, `data:` and the reference
  domain are dropped. A unit test feeds hostile markdown: raw `<script>`, `<img onerror>`,
  `[x](javascript:…)`, HTML entities, a 1 MB line and deep nesting.
- Ids from the URL (`lessonId`, `conceptId`, `levelId`, `?step`, `?v`) are checked against
  regexes and the curriculum before any file access (no path traversal).
- `?v=` values for the Lab are accepted only if they equal one of the control's options.
- Progress input (IndexedDB, imports, other tabs) passes `parseSnapshot`. Records have size caps.
- CSP: no change. A test asserts that `pageCsp` still has no `unsafe-inline` scripts, and an e2e
  test loads a lesson and a concept page with zero CSP violations.
- No network calls besides the app's own routes (the existing no-external-calls scan covers the
  new code).

## 13. Feature-parity mapping (rows marked 4)

| Row | Delivered by | Deferred, and why |
|---|---|---|
| Lesson library with search and filters (format, difficulty, topic); filter by level and status | §8.1 list view | — |
| Lesson cards: number, title, difficulty, minutes, format, topic, progress | §8.1 path and list | — |
| Lesson preview: outcomes, model diagram, step list, key ideas; prerequisites shown and enforced | §5 (the intro step plus the TOC show outcomes and steps; the bench diagram), §8.2 (prerequisites shown, soft-enforced per D2; levels hard-gated) | Hard prerequisite locking inside a level: D2 |
| Reading lessons with numbered steps and "mark as read"; every lesson also has a check | §4.3, §5, §7.1 | Experiment lessons have the bench, not a quiz |
| Guided experiments: Observe → Fix it, locked until previous passes; wrong-choice feedback per misconception | §6.3 | — |
| Experiment controls, fixed settings list, prediction question; prediction recorded and compared | §6.2, §6.3 | — |
| "Earned through experiments" takeaways that unlock as steps pass; spaced-repetition review | Takeaways step after the gate (§4.3) | Spaced repetition: D5 (takeaways are not keyed in the format) |
| Run simulation, run again, skip animation | §6.2 | — |
| Concept map: map and cards, grouped by topic, difficulty filter, relations; shows which lessons/challenges prove each concept | §7.3 | — |
| Concept detail: how it works, key points, trade-offs; sources listed | §7.3 | Detail prose at scale: INT-4-5 |
| Global search extension "search inside lesson text" (row A) | §8.1, §10 | In the palette: D6 |

## 14. Shared files touched (all small and additive)

| File | Change |
|---|---|
| `apps/web/app/[locale]/(shell)/learn/page.tsx` | Render `LearnHome` instead of `LearnView`; pass the lesson-text index, concepts and level scores |
| `apps/web/app/[locale]/(shell)/lab/page.tsx` | One branch: `?lesson=&v=` → `designFromLesson` |
| `apps/web/src/lab/LabApp.tsx` | `clearStartQuery` also deletes `lesson` and `v` |
| `apps/web/src/shell/ShellClient.tsx` | Lesson items route to `/learn/<id>` |
| `apps/web/src/learn/progress-store.ts` | Becomes a re-export of the new local store (same `Progress` shape adapter) |
| `apps/web/src/learn/gating.ts` | Adds `exitPassed` and an optional review-score parameter; existing signatures unchanged |
| `apps/web/messages/{vi,en}.json` | Keys appended under `learn.*` and `storage.*` only (next-intl has one catalog file per locale, so namespace files are not possible without changing `request.ts`) |
| `apps/web/src/i18n/same-in-both.ts` | Append any `learn.*` keys that are legitimately identical |
| `apps/web/package.json`, `pnpm-lock.yaml` | Six exact-pinned markdown packages (§15) |
| `apps/web/eslint.config.mjs` | One block: `react/no-danger` as an error for `src/learn/**` |
| `apps/web/e2e/a11y.spec.ts`, `visual.spec.ts`, `perf.spec.ts` | Appended cases only; new baselines for the Learn pages |
| `docs/feature-parity.md` | A "Sub-project 4 delivery" section at the end |

## 15. Dependencies

Exact pins, using the sub-project 3 rule (newest release at least 14 days old, checked from the
dev container in plan Task 1): `unified` 11.0.5, `remark-parse` 11.0.0, `remark-gfm` 4.0.1,
`remark-rehype` 11.1.2, `rehype-sanitize` 6.0.0, `hast-util-to-jsx-runtime` 2.3.7. They are
server-side only, so they add nothing to the client bundle (a test checks the client chunks for
`micromark`). `elkjs` and `uplot` are already in the app.

## 16. Testing

- **Unit (Vitest):** prose parser (sections, roles, keyed items, both languages, every written
  lesson); steps mapping; markdown sanitization (hostile corpus); control paths
  (`applyControl`, error paths, prototype keys); **validator parity** for every experiment lesson
  on `@sd/sim/node`; choice matching; phase machine; quiz grading (numeric tolerance, locale
  parsing); level review pooling; readiness table; gating with review scores; points; merge laws
  (property tests with a seeded generator, no new dependency); `parseSnapshot` hostile input;
  `LocalProgressStore` on `fake-indexeddb` plus `runProgressStoreContract`; the concept graph and
  concepts.json coverage; the lesson-text index; catalog keys for every control id and topic.
- **Component (jsdom):** bench phases with a fake engine client; the quiz; the TOC and next bar;
  the concept cards filters.
- **E2E (Playwright, in the container):**
  1. Open the Learn home and continue into `l0-client-server`, read to the experiment, predict,
     observe, fix it, finish; the station turns done after a reload.
  2. Reading lesson `l0-cache-basics`: fail the check, see the misconception, retry, pass.
  3. A wrong choice in `l0-throughput-and-capacity` shows its feedback and misconception.
  4. Open in Lab carries the control values; the Lab runs it.
  5. A planned lesson's outline; a blocked bench with a faked missing kind (e2e engine hook).
  6. L0 review with the fake challenge record unlocks L1 in the strip.
  7. Concept map: keyboard to a concept, open the detail, follow a lesson link.
  8. Language switch on a lesson keeps the step; theme switch.
  9. Axe on every Learn page (§12.1); zero CSP violations.
- **Visual:** baselines for the Learn home, a lesson step, the bench after a run, the quiz
  result, the concept map and cards, in light and dark, per CPU architecture (sub-project 3 rule).
- **Performance:** §12.2 budgets in `perf.spec.ts`, with the numbers recorded.

## 17. Out of scope

- Writing lessons beyond L0 (sub-project 7), and changing the content format or the Rust
  validator (INT-4-5).
- Challenge play, briefs, grading and hints (sub-project 5).
- Accounts, server storage, skills map, activity feed and the AI tutor (sub-project 6); only the
  contract, the context function and the aside slot are here.
- New engine features (1b).
- Spaced repetition (D5) and palette full-text search (D6), unless the owner says otherwise.
- Mobile layout beyond the existing "best on desktop" notice. The reading column does reflow down
  to 360 px, because reading on a phone is likely.

## 18. Done when

- Every row in §13 is delivered or deferred with a reason the owner accepted.
- The validator-parity test passes for all 9 experiment lessons, and every written lesson renders
  in both languages with no missing key.
- The unit, component, e2e, axe, visual and performance suites pass in the container, and the
  `web` CI workflow is green on the PR to `release/v1`.
- `ProgressStore`'s contract suite passes for `LocalProgressStore` and `MemoryProgressStore`.
- The integration tasks INT-4-1 … INT-4-n are written in the plan, each with an acceptance test.
- `docs/feature-parity.md` has the "Sub-project 4 delivery" section.

## 19. Owner decisions

| # | Question | Recommended default |
|---|---|---|
| D1 | Where the code lives | Extend `apps/web/src/learn/**` with subfolders, not a new `src/features/learn` (the module exists and its imports are already in place) |
| D2 | Lesson prerequisites inside an open level | Shown plus a banner; not blocked (levels stay hard-gated) |
| D3 | The "level review questions" in `levels.json` exit checks | A review quiz pooling the level's reading-lesson check questions; the score is stored per level |
| D4 | Show `draft` lessons | Yes, with a "Bản nháp" pill (all 13 are drafts) |
| D5 | Spaced-repetition review of takeaways | Deferred: it needs keyed takeaways in the content format first |
| D6 | Palette search over lesson body text | Deferred; the Learn list view has it |
| D7 | Concept data | `content/concepts/concepts.json` for the 47 used concepts, written by sub-project 4; detail prose optional, at scale through sub-project 7 |
| D8 | Experiment prediction | Structured yes/no "will the starting setup meet every goal?" (no format change) |
| D9 | Answers visible in page data | Accepted (a learning aid, not an exam) |
| D10 | Progress database | New `sd-learn` IndexedDB database (not a version bump of the Lab's `sd-lab`) |
| D11 | Markdown stack | unified/remark/rehype-sanitize rendered on the server to React (six new pinned server-only deps) |
