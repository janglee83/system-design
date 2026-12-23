# Sub-project 7: Multi-agent content workflow — Design

Date: 2026-12-21
Status: Approved 2026-12-23 (every default D1–D10). Amended to `docs/superpowers/specs/2026-12-23-cross-contracts.md` §11.4.
Branch: `feat/sp7-content-workflow` (from `release/v1` = `main` 7e0518e)

## 1. Goal

A repeatable pipeline that turns the roadmap stubs in `content/levels.json` into finished lessons
and challenges. Each item must be accurate, written for absolute beginners, bilingual (VI and EN
written separately), original, and proven on the real engine. Today 13 L0 lessons and 3 L0
challenges are authored, and 123 lessons and 41 challenges are stubs.

The pipeline has five parts:

1. **Tooling** in `crates/content` and `sim-cli`, all additive. `content queue` decides what can
   be written now. `content claims` proves that an experiment shows its intended directional
   effect and keeps showing it across seeds. `content lint` runs mechanical prose checks that the
   validator deliberately leaves out.
2. **Agents** in `.claude/agents/`: one author and four independent reviewers (accuracy,
   pedagogy, bilingual quality, originality).
3. **A batch driver**: a skill (`.claude/skills/content-batch/`) that owns the gated outer loop,
   and a Claude Code Workflow script (`.claude/workflows/content-batch.workflow.js`) that runs the
   parallel segment between the gates.
4. **Quality gates** that are mechanical first and judged second, ending with an owner spot-check.
5. **Batches** per level that use only the current engine. Anything that needs engine 1b, the
   lesson reader (sp4) or the challenge player (sp5) is listed as an integration task (§12) and is
   not executed in this branch.

## 2. Constraints (inherited and new)

- The content format is v1, exactly as in `docs/superpowers/specs/2026-10-20-content-format-design.md`
  and its plan's rulings R1–R21. This sub-project does not change the format, the 20 validator
  issue codes or the generated TS types.
- The validator never checks wording, and nothing in this pipeline edits the validator to make
  content pass. New checks live in new commands with their own code namespaces (`queue.*`,
  `claim.*`, `lint.*`).
- **Independence from parallel work (owner rule, 2026-12-21).** Nothing in this branch depends on
  code from engine 1b, sp4 (lesson reader), sp5 (challenges) or sp6 (accounts/AI). The tooling and
  batches run on the engine and format already on `release/v1`. Each place where this work meets
  theirs is an integration task in §12.
- Original content only. Books, courses, repositories and the reference product are a map of
  topics. Their text, exercises, scenarios, hints and visuals are never copied or lightly
  reworded. One-sentence quotations appear only in research notes, with a citation.
- Raw pages from other sites are never committed. The optional originality corpus (§6.4) lives in
  a gitignored folder.
- `sim-core` is not touched.
- Every command runs in the dev container (`./dev …`) of this worktree. The `web` service (port
  3000) is not started.

## 3. What can be written now

Classified from today's `curriculum.json`. "Now" means every engine need is available on the 1a
engine and no `engineGaps` entry names the item. Reading lessons never need the engine
(readiness `not-needed`), so they are "now" even when a gap names them for a future experiment
upgrade.

| Level | Experiments now | Reading now | Challenges now | Wait for 1b (planned names) | Wait for an uncovered gap |
|---|---|---|---|---|---|
| L0 | – | – | – | 1 (`c-l0-far-and-busy`) | – |
| L1 | 7 | 5 | 1 | 2 | 8 |
| L2 | 3 | 6 | 1 | 7 | 10 |
| L3 | 1 | 6 | 0 | 7 | 14 |
| L4 | 0 | 7 | 0 | 4 | 10 |
| L5 | 0 | 2 | 0 | 6 | 27 |
| L6 | 2 | 6 | 1 | 3 | 17 |
| **Total** | **13** | **32** | **3** | **30** | **86** |

That puts **48 items in this branch**. 30 items wait for 1b (they become integration batches,
INT-7-2 and INT-7-3). 86 items wait for engine gaps that no plan covers yet. Plan 1b is expected
to close the 13 gaps that L0–L1 need, so after it lands the "wait for a gap" column shrinks
(INT-7-1). That re-count is integration work, not done here.

These numbers come from stub `needs`, which the researcher wrote by hand. When an author
expresses an item in JSON, its real needs are computed. An item that turns out to need something
unavailable is reported and moved out of the batch; its scope is never bent to make it fit
(§8, rule G7).

## 4. Pipeline

One **item** is one lesson or one challenge. A **batch** is 4–10 eligible items from one level.

```
 [0 Gate]  content queue  -> eligible items, batch plan, research-note owners   (fails closed)
 [1 Research refresh]  one agent per research note in the batch (parallel)
 [2 Outline]  author agent per item -> outline (outcome, misconceptions, experiment design)
 [3 Draft]    author agent per item -> lesson.json / challenge.json, vi.md, en.md, claims file
 [4 Mechanical gate]  validate + claims + lint, author iterates until clean (max 6 runs)
 [5 Review]   4 reviewers per item in parallel -> structured findings
 [6 Fix]      author fixes blocking findings; reviewers re-check only those (max 2 rounds)
 [7 Integrate]  driver: remove stubs, regenerate curriculum, one commit per item, batch report
 [8 Owner spot-check]  sample per §8.3, then PR into release/v1
```

### 4.1 Stage 0: gate

`sim-cli content queue content --level L1 --batch-size 8 --json` (§5.1) returns the eligible
stubs in `levels.json` order, grouped into batches. A stub is eligible only when (a) it is a
reading lesson, or every need is available and no gap names it, and (b) each prerequisite is
authored, or comes earlier in the same batch, or is itself a stub. A stub prerequisite is allowed
because the validator accepts it. The author must not assume the learner has read a stub
prerequisite, and the pedagogy reviewer checks this. The driver refuses any item the queue does
not list. The rule fails closed: without queue output, no batch runs.

### 4.2 Stage 1: research refresh

All 123 lesson stubs already link research notes that exist (87 notes). Stage 1 refreshes them
and does not start from scratch. The queue assigns each note to exactly one owner agent per batch
(the first item in the batch that lists it), so two parallel agents never edit the same file. The
owner checks each fact against its source, adds missing facts the outline will need (each with a
citation), records engine-mapping numbers, and appends the sources' access dates. Other items read
the refreshed note after Stage 1 ends; this barrier is deliberate. Challenge stubs have no
`research` field. Their author reads the notes of the challenge's prerequisite lessons.

### 4.3 Stages 2–3: outline and draft

The author agent (`content-researcher`, updated) works on one item from outline to fix. Keeping
one agent per item preserves context across stages. The outline is held in the agent's working
memory and in the batch report; it is not committed. The draft follows the lesson standard in
`.claude/agents/content-researcher.md` and the authoring checklist in `content/README.md`. Expected
numbers are always measured (`content validate --json`, `runs[]`), never guessed. The author also
writes a claims file (§5.2) that states each directional effect the prose promises.

### 4.4 Stage 4: mechanical gate

The author loops until all three commands are clean for the item: `content validate` (no FAIL,
and no `wrong-extra-fail` unless the prose explains it), `content claims` (no blocking issue), and
`content lint` (no blocking issue). The limit is 6 loops. After that, the item is parked with its
issue list (G6).

### 4.5 Stage 5: review

Four read-only reviewer agents run in parallel on each item that passed Stage 4. Each returns
findings in one JSON shape (§7.2). They never edit files.

| Reviewer | Checks | Inputs |
|---|---|---|
| `content-review-accuracy` | Every factual claim is backed by the research note's cited sources (it may fetch a cited URL to confirm). Numbers in the prose match `validate --json` runs and the claims report. The experiment shows the stated mechanism, not an engine quirk. Lab numbers are presented as lab assumptions. | item files, research notes, validate/claims JSON |
| `content-review-pedagogy` | Written for an absolute beginner. Analogy comes first. Every term is defined on first use. Misconceptions are ones beginners really hold. Step size fits the prerequisites, and nothing assumes an unwritten (stub) prerequisite. Feedback explains the mechanism. Takeaways are short. Review questions have answers. `minutes` is realistic. | item files, prerequisite items, level outcomes |
| `content-review-bilingual` | VI and EN are each natural and written separately (not line-by-line translation). Same facts, numbers, choices and keys in both. Technical terms stay in English with a Vietnamese explanation on first use. No stray English in VI or VI in EN. | vi.md, en.md, lint number-parity output |
| `content-review-originality` | No sentence, analogy, scenario, exercise or hint resembles a source. It checks against the sources cited in the research notes (fetching them when needed), the reference-product coverage notes, and the `lint` overlap and quote output. Every fact is traceable to a cited source. | item files, research notes, `content/sources/*`, lint JSON |

### 4.6 Stage 6: fix

The author fixes every blocking finding. Only the reviewer that raised a finding re-checks it.
After 2 rounds, any open blocking finding parks the item (G6) and goes to the owner. The author
may dispute a finding in writing. The driver records the dispute, and the owner decides at
spot-check.

### 4.7 Stage 7: integrate

The driver, never a parallel agent, does the shared-file work serially. It removes the item's
stub from `levels.json` `roadmap`, sets `status`, runs `content curriculum`, runs the full
`validate`, `claims` and `lint` again on the whole tree, and commits one item per commit:
`content: add <id>`. It then writes the batch report (§9) into the PR description. The report is
not committed as a file.

## 5. Tooling (additive)

New code lives in new modules: `crates/content/src/{queue,claims,lint}.rs`, plus
`crates/sim-cli/src/content_workflow.rs`. The existing shared files gain only their wiring: two or
three `pub mod`/`pub use` lines in `crates/content/src/lib.rs`, and three enum variants plus three
match arms in `crates/sim-cli/src/main.rs`. No new crate dependencies. Output is deterministic
(BTree collections, sorted, byte-identical under any `RAYON_NUM_THREADS`).

### 5.1 `sim-cli content queue <dir> [--level Lx] [--batch-size N] [--json]`

It is a view over `content::curriculum()`, so readiness logic is not duplicated. For every item:

| Status | Meaning |
|---|---|
| `authored` | has a folder |
| `eligible` | stub; reading, or `missing` is empty and no gap names it |
| `waits-planned` | stub; `missing` names a planned feature (listed) |
| `waits-gap` | stub; one or more `engineGaps` name it (listed) |

`--batch-size` groups eligible items in `levels.json` order. Each batch lists `items`,
`researchOwners` (note id → owning item) and `prerequisiteStubs` (stub prerequisites the author
must not assume). Exit 0 always, except 2 for an unreadable dir. Queue output is never a failure.
When 1b lands and moves names out of `engine.planned`/`engineGaps`, the queue updates without a
code change (that re-check is INT-7-1).

### 5.2 Claims: `content/claims/<item-id>.json` and `sim-cli content claims <dir> [--strict] [--json]`

The validator proves that the correct choice passes and wrong choices fail. It does not prove the
lesson's direction: that the control the prose talks about moves the metric the prose names, the
way the prose says. A claims file states those directions. It lives outside the item folders,
because the loader reports any extra file inside an item folder as stray. It is a sidecar for
tooling only: the app never reads it, and format v1 is unchanged.

```json
{
  "formatVersion": 1,
  "item": "l1-horizontal-scaling",
  "seeds": [1, 2, 3, 4, 5],
  "marginPct": 10,
  "claims": [
    { "id": "more-servers-faster", "type": "compare",
      "left": "choice:A", "right": "choice:B", "metric": "p95", "op": "<", "factor": 0.5 },
    { "id": "replicas-trend", "type": "sweep",
      "control": "replicas", "from": "choice:B", "metric": "requestsRejected", "trend": "non-increasing" }
  ]
}
```

- Runs are named with the validator's labels: `choice:<X>` for lessons, `mode:<id>/reference` and
  `mode:<id>/naive` for challenges, plus `defaults` (all controls at default) for lessons.
- `compare`: `metric(left) op metric(right)`, with optional `factor` (left ≤ factor × right for
  `<`) or `delta` (absolute gap). Ops `<`, `<=`, `>`, `>=`.
- `sweep` (lessons only): starting from a run's settings, step one control through all of its
  options and require the metric trend `increasing`, `decreasing`, `non-increasing` or
  `non-decreasing`.
- Seed robustness: every choice (or every mode design) is re-run for each of `seeds`. Each goal's
  pass/fail outcome must be the same as with seed 1, and every claim must hold on every seed.
- Margin: a goal whose measured value is within `marginPct` % of its threshold gets a warning.
  It is the early sign that a calibration change could flip the item.

Codes: `claim.parse`, `claim.unknown-item`, `claim.unknown-run`, `claim.unknown-control`,
`claim.compare-fails`, `claim.trend-fails`, `claim.seed-flip` (all blocking); `claim.thin-margin`
and `claim.missing` (warnings). With `--strict`, `claim.missing` becomes blocking. CI runs
`--strict` after the L0 backfill (plan Task 13). A blocked item (`content.blocked`) is skipped
with no runs. Reading lessons need no claims.

### 5.3 `sim-cli content lint <dir> [--corpus <dir>] [--json]`

These are mechanical prose checks. They are separate from `validate`, which stays wording-free by
design.

| Code | Blocking | Rule |
|---|---|---|
| `lint.number-parity` | yes | Per keyed item and per required section, the multiset of numbers in vi.md equals the one in en.md, after locale normalisation (VI `12.000` / `0,5` = EN `12,000` / `0.5`; `%`, `ms` and `s` units kept). An allow-list in `content/lint.json` covers deliberate differences. |
| `lint.banned-term` | yes | Learner prose names a term from `content/lint.json` `banned` (the reference product's name, book titles, "as in <book>"). Sources belong in research notes. |
| `lint.long-quote` | yes | A quoted span (`"…"`, `“…”`, `«…»`, `> ` block) of 12 or more words in learner prose. |
| `lint.overlap` | yes | With `--corpus`: a run of 10 or more consecutive normalised words shared with any corpus file (§6.4). |
| `lint.length` | no | A prose file outside `[300, 2200]` words (lesson) or `[150, 1200]` (challenge). |
| `lint.untranslated` | no | In vi.md, a prose line (not code, table or term list) with 8 or more words and no Vietnamese diacritics; in en.md, a line with Vietnamese diacritics outside a term gloss. |

### 5.4 Agent-facing scripts (Node, tested with `node --test`)

`scripts/content-workflow/`:

- `findings.mjs`: the review-finding schema (§7.2), dedupe across reviewers (keyed on item, file,
  normalised evidence), and the gate decision (`pass`, `fix`, `park`).
- `sample.mjs`: picks the owner spot-check sample deterministically from the batch id (§8.3).
- `check-agents.mjs`: checks agent frontmatter. Reviewers must not have Write, Edit or NotebookEdit
  tools. Every content agent must name the spec. The test fails on drift.

## 6. Agents and where they run

### 6.1 Definitions (`.claude/agents/`)

| Agent | Tools | Model (default) | Role |
|---|---|---|---|
| `content-researcher` (exists; updated) | all | inherit (Opus 5.5) | research refresh, outline, draft, measure, claims, fixes |
| `content-review-accuracy` | Read, Grep, Glob, Bash (sim-cli only), WebFetch, WebSearch | Opus 5.5 | §4.5 |
| `content-review-pedagogy` | Read, Grep, Glob | Opus 5.5 | §4.5 |
| `content-review-bilingual` | Read, Grep, Glob, Bash (lint only) | Opus 5.5 | §4.5 |
| `content-review-originality` | Read, Grep, Glob, Bash (lint only), WebFetch, WebSearch | Opus 5.5 | §4.5 |

Agent definitions are configuration. The owner reviews each change (as in the content-format
plan, Task 25).

### 6.2 Driver

- **Skill** `.claude/skills/content-batch/SKILL.md` (entry point, `/content-batch L1`). It owns the
  gated outer loop: Gate 0 (queue), the Workflow call, Stage 7 integration and commits, the batch
  report, and the hand-off to the owner. Native workflows cannot pause for approval, so the gates
  stay in the main conversation.
- **Workflow** `.claude/workflows/content-batch.workflow.js` runs Stages 1–6 for one batch:
  research owners in parallel, then authors in parallel (concurrency capped at 4), then reviewers
  per item in parallel, then fix rounds. It returns per-item results and raw findings. Gate
  decisions run in `findings.mjs` in the main loop, so they are unit-tested. The script is thin
  glue with no logic that needs its own tests.
- **Fallback.** When the Workflow tool is not available in a session, the skill runs the same
  stages with the Agent tool, sequentially per item and with reviewers in parallel. The output is
  the same; only wall-clock time differs.

### 6.3 Parallel safety inside a batch

Authors write only `content/lessons/<id>/`, `content/challenges/<id>/` and `content/claims/<id>.json`.
Research owners write only their assigned `content/research/<note>.md`. Only the driver writes
`levels.json` and `curriculum.json`, and it makes all commits. Agents never run `git`.

### 6.4 Originality corpus (optional, local)

During Stage 1, research owners may save short plain-text extracts of the pages they cite to
`.content-corpus/<note>/<n>.txt`. The folder is gitignored and never committed. `lint --corpus`
compares learner prose against it. This gives a mechanical overlap signal without storing raw
pages in the repo. Whether to enable it is owner decision D4.

## 7. Contracts

### 7.1 Author → driver (per item, structured)

`{ id, status: "ready"|"parked", files: [...], validate: {passed, warnings[]}, claims: {passed},
lint: {passed, warnings[]}, measured: {label: {metric: value}}, needsDiscovered: [...],
notes: string }`

### 7.2 Review finding

`{ reviewer, item, file, section?, key?, severity: "blocking"|"advisory", category, evidence
(exact quoted text from our file), problem, fix, source? (URL or research-note line for accuracy
and originality) }`. A blocking finding with no `evidence` is downgraded to advisory, because a
finding must point at text.

## 8. Quality gates

### 8.1 Mechanical (must all hold for every item in a PR)

- G1 `content validate content`: 0 FAIL. Any `wrong-extra-fail` warning is explained in the prose.
- G2 `content claims content --strict`: 0 blocking. A `thin-margin` warning is either fixed or
  justified in the batch report.
- G3 `content lint content`: 0 blocking.
- G4 `content curriculum content --check` passes.
- G5 The full `./dev pnpm test` stays green, so no engine or format file changed.

### 8.2 Judged

- G6 Every reviewer has 0 open blocking findings after at most 2 fix rounds. If not, the item is
  parked: it is left out of the PR, its stub stays, and the batch report lists it.
- G7 Scope honesty: an item whose point the engine cannot show is parked and reported, never
  forced. Converting a stubbed experiment into a reading lesson needs owner approval per item
  (D6).

### 8.3 Owner spot-check

Per batch, the owner reads: every challenge, every item that had a disputed or 2-round blocking
finding, and a deterministic 25 % sample of the remaining lessons (at least 2), chosen by
`sample.mjs` from the batch id. The owner either approves the PR or sends items back. Sent-back
items re-enter at Stage 6 with the owner's notes as blocking findings.

### 8.4 Status

Items that pass G1–G6 land with `status: "review"`. The owner's spot-check approval flips the
batch to `"published"` in a final commit on the same PR (D5). That flip is the workflow's own
release record. The app lists every status and shows `draft` with a "Bản nháp" pill (contracts
A8, `StatusPolicy`), so INT-7-8 needs no app change.

## 9. Batch report (PR description)

It holds the items added, with readiness and measured headline numbers; parked items with
reasons; needs discovered (items whose real needs differ from their stub, which feeds
`engineGaps`); thin margins; reviewer statistics (raw, unique, blocking, resolved, disputed);
sources added; tokens and wall-clock per stage; and the spot-check sample list.

## 10. Batching, branches and PRs

- **Tooling PR** (plan Phases 1–2): `feat/sp7-content-workflow` → `release/v1`.
- **One PR per level** (D2), from `feat/sp7-content-<level>` branched from `release/v1` after the
  tooling PR merges. A level with more than 10 eligible items is split into batches, and each
  batch is a commit series inside the level PR. Order: L1, L2, L3, L4, L5, L6 (by curriculum
  order; L4 and L5 hold only reading lessons in this branch).
- A content PR touches only `content/**`. `content.yml` runs on it. The
  owner's PR-merge rule applies: auto-merge only on green CI.
- **Rebase rule.** `curriculum.json` is generated, so it is never hand-merged: after a rebase, run
  `content curriculum` and commit the result. For `levels.json`, sp7 only deletes `roadmap` stubs.
  Other sub-projects edit `engine` and `engineGaps`, so textual conflicts are rare and are resolved
  by keeping both edits and regenerating.

## 11. Throughput and cost (estimates, to be re-measured in the pilot)

Per item, at Opus 5.5 list prices ($4 input, $20 output, $0.20 cache read per million tokens),
assuming about 80 % of input tokens are cache reads:

| Stage | Input tokens | Output tokens |
|---|---|---|
| Research refresh (one note ≈ 1.5 items) | 100 k | 7 k |
| Outline + draft + mechanical loop | 400 k | 30 k |
| Four reviewers | 240 k | 16 k |
| Fix round (average 1) | 100 k | 8 k |
| **Total** | **≈ 840 k** | **≈ 61 k** |

That is about $0.80 for input and $1.22 for output, so **≈ $2.0 per item, or ≈ $2.6 with a 30 %
rework margin**. In this branch, 48 items come to about **$125**. All 164 items come to about
**$430** API-equivalent. On a subscription the binding limit is the rate limit, not dollars.
Running pedagogy and bilingual review on Sonnet 5.5 would cut about 10 % (D7). The default stays
Opus.

Wall-clock: about 30–45 agent-minutes per item. With 4 items in parallel, a batch of 8 takes
about 1.5–2.5 h of machine time, plus about 1 h of owner spot-check. At one batch a day, the 48
in-branch items take about 6–7 working days. The pilot (plan Task 17) measures real numbers and
updates this table.

## 12. Integration tasks (not executed in this branch)

The details are in the plan's final section. The integration plan
(`docs/superpowers/plans/2026-12-23-integration.md`) schedules them as INT-C-* tasks. Summary:

| Id | Modules | Connection |
|---|---|---|
| INT-7-1 | content tooling × engine 1b | Re-run `queue` after 1b; 1b's catalog edits make items eligible |
| INT-7-2 | content × engine 1b | L1 batch on the 1b engine (L1's remaining 10 items) |
| INT-7-3 | content × engine 1b | L2–L6 batches for the other 1b-planned items (`c-l0-far-and-busy` also needs per-mode calibration) |
| INT-7-4 | content × engine 1b calibration | Re-validate and re-claim every authored item after 1b; drift fixes |
| INT-7-5 | content format × engine 1b | Authored items declaring `dynamic`/`behaviors` (open item from the content-format plan) feed queue and claims |
| INT-7-6 | content × sp4 reader | Every authored lesson renders in VI and EN |
| INT-7-7 | content × sp5 player | Every authored challenge plays; reference passes and naive fails in the app worker |
| INT-7-8 | content status × sp4/sp5 | No app change: every status listed, `draft` pill (A8) |
| INT-7-9 | content format × sp4/sp5 | Any format change migrates content and claims files |
| INT-7-10 | content × sp6 AI | AI feedback reads keyed misconceptions and feedback read-only |
| INT-7-11 | content × future engine plans | Ranked list of the uncovered gaps blocking 86 items |
| INT-7-12 | CI × 1b's sim-cli changes | Merge of `main.rs` wiring; `content.yml` steps still run |

## 13. Out of scope

Engine features, format changes, app rendering, the 30 items that wait for 1b and the 86 that
wait for uncovered gaps, translations beyond VI and EN, and any authoring UI.

## 14. Done when

- `queue`, `claims` and `lint` are merged with unit, golden and CLI tests. CI runs `claims --strict`
  and `lint`.
- The 9 authored L0 experiment lessons and the 3 L0 challenges have claims files that pass.
- Agents, skill, workflow script and Node helpers are merged, with `check-agents` green.
- The pilot has measured cost and time, and §11 is updated.
- Every one of the 48 now-eligible items is either merged with `status` per D5 or parked with a
  reason in its level PR report.
- The integration task list is handed to the coordinator.

## 15. Owner decisions

Listed with recommended defaults in the plan's rulings table (D1–D10).
