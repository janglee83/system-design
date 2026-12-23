# Multi-agent Content Workflow Implementation Plan (sub-project 7)

> **For agentic workers:** Execute task by task, in order. Steps use checkbox (`- [ ]`) syntax.
> Tooling tasks (Phase 1–2) are TDD: write the failing test, run it and see it fail for the
> stated reason, implement the minimum, see it pass, commit. Content tasks (Phase 3–4) follow the
> pipeline in the spec; their "test" is the mechanical gate G1–G5 plus review.

**Goal:** Tooling (`content queue`, `content claims`, `content lint`), agents and a batch driver
that turn roadmap stubs into reviewed, engine-proven, bilingual lessons and challenges, then the
48 items that the current engine can carry, in one PR per level.

**Architecture:** Three new modules in `crates/content` (`queue.rs`, `claims.rs`, `lint.rs`)
behind a new `crates/sim-cli/src/content_workflow.rs`. Claims live in sidecar files
`content/claims/<id>.json`, which the content loader never reads. Agents are defined in
`.claude/agents/`. The `/content-batch` skill owns the human gates. A Workflow script runs the
parallel stages. Pure Node helpers in `scripts/content-workflow/` make the gate decisions.

**Spec:** `docs/superpowers/specs/2026-12-21-content-workflow-design.md`
**Format spec and rulings:** `docs/superpowers/specs/2026-10-20-content-format-design.md`,
`docs/superpowers/plans/2026-10-20-content-format.md` (R1–R21)

**Cross-sub-project contracts:** `docs/superpowers/specs/2026-12-23-cross-contracts.md` (§11.4
lists this plan's amendments; applied on 2026-12-23). App-facing integration is scheduled in
`docs/superpowers/plans/2026-12-23-integration.md` (INT-C-*).

**Tech stack:** Docker dev container (`./dev <cmd>`, Rust 1.85.1, Node 24, pnpm 10); serde,
serde_json, rayon, clap, insta, assert_cmd, tempfile (all already in `Cargo.lock`); `node --test`.

## Rulings and owner decisions

Rulings R-1 to R-8 are what this plan implements. The owner accepted every recommended default
D1–D10 on 2026-12-23; the rows show the accepted value.

| # | Topic | Ruling / recommended default |
|---|---|---|
| R-1 | Independence | No task uses code from 1b, sp4, sp5 or sp6. Batches cover only items the queue marks `eligible` on today's engine. Every cross-module connection is an INT-7-n task (final section). |
| R-2 | Format | Format v1 is frozen here. No change to `types.rs`, the 20 validator codes, `packages/content` or the TS types. Claims are sidecar files outside item folders, because `tree.rs` reports any extra file inside an item folder as stray. |
| R-3 | Code namespaces | New commands use `queue.*`, `claim.*` and `lint.*` codes with their own issue type (`WorkflowIssue`). `ContentIssue::new` asserts its code is in `codes::ALL`, so it is not reused. |
| R-4 | Shared files | Edits to shared files are wiring only: `crates/content/src/lib.rs` (+3 `pub mod`, +1 `pub use`), `crates/sim-cli/src/main.rs` (+3 `ContentCmd` variants, +3 match arms delegating to `content_workflow.rs`), `.github/workflows/content.yml` (+2 steps), `package.json` (+2 scripts), `.gitignore` (+1 line), `content/README.md` (a workflow section), `.claude/agents/content-researcher.md`. Content PRs touch `content/**` only. |
| R-5 | Reading lessons | A reading stub is eligible even when an engine gap names it: the gap describes a later experiment upgrade, not a need. |
| R-6 | Stub prerequisites | Allowed (the validator accepts them). The queue lists them per batch, and the pedagogy reviewer blocks prose that assumes the learner has read one. |
| R-7 | Driver writes shared state | Only the driver (main loop) writes `levels.json` and `curriculum.json` and makes commits. Agents never run git. |
| R-8 | Determinism | `queue`, `claims` and `lint` output is byte-identical across runs and thread counts (BTree collections, sorted output, `par_iter().map().collect()`). |
| D1 | Pipeline runner | **Default:** the skill plus the Workflow script, with the skill's sequential Agent-tool fallback when Workflow is not available. Alternative: skill only. |
| D2 | PR granularity | **Default:** one PR per level (L1 … L6), each batch a commit series inside it. Alternative: one PR per batch. |
| D3 | Reviewer set | **Default:** 4 reviewers (accuracy, pedagogy, bilingual, originality), max 2 fix rounds, then park. |
| D4 | Originality corpus | **Default:** enabled. Gitignored `.content-corpus/` with short plain-text extracts of cited pages; `lint --corpus` blocks a shared run of 10+ words. Alternative: reviewer judgement only. |
| D5 | Status on merge | **Accepted:** items land as `"review"`; after the spot-check the owner approves the flip to `"published"` in the same PR. This is the workflow's own release record: the app lists every status and shows drafts with a "Bản nháp" pill (contracts A8, `StatusPolicy`). |
| D6 | Experiment → reading conversion | **Default:** not allowed without per-item owner approval. Gap-blocked experiments wait. |
| D7 | Models | **Default:** Opus 5.5 for every agent. Option: Sonnet 5.5 for pedagogy and bilingual review (about 10 % cheaper). |
| D8 | Spot-check sample | **Default:** every challenge, every disputed or 2-round item, and 25 % of the other lessons (at least 2), chosen deterministically by `sample.mjs`. |
| D9 | Claims strictness in CI | **Default:** `--strict` (missing claims file is blocking for experiment lessons and challenges) from Task 13 onward. |
| D10 | Agent config changes | **Default:** the owner reviews the agent and skill files in the tooling PR before any batch runs (Task 14 stops for this). |

## Global constraints

- Every build or test command runs in this worktree's container: `./dev <cmd>`. Never start the
  `web` service.
- `sim-core` is not modified. `crates/content` changes are new files plus wiring in `lib.rs`.
- Fixture and test text is our own; nothing from books or the reference product.
- Commit messages carry no attribution trailers (owner rule).
- Before each tooling commit: `./dev cargo fmt --all` and
  `./dev cargo clippy -p content -p sim-cli --all-targets -- -D warnings`.
- Before each push: a secret scan (`git diff release/v1... | grep -nEi 'api[_-]?key|secret|token|password|BEGIN .*PRIVATE'`
  shows nothing new), and nothing from `.content-corpus/` or `fixtures/parity/raw/` is staged.

## Review focus

1. **Claims cannot be vacuous.** A claim that compares a run with itself, or a sweep over a
   control the run does not set, is `claim.parse`. Tests in Tasks 4 and 6.
2. **Seed flips are caught.** Test in Task 7, using a fixture whose goal sits at the threshold.
3. **Locale numbers.** `12.000` (VI) equals `12,000` (EN); `0,5` equals `0.5`; a year like `2026`
   is not split. Tests in Task 10.
4. **Queue never lies.** A stub that needs a planned feature, or that a gap names, is never
   `eligible` unless it is a reading lesson. Test in Task 1.
5. **Reviewers are read-only.** `check-agents` fails if a reviewer gains Write or Edit. Task 15.

## File map

| Path | Responsibility |
|---|---|
| `crates/content/src/workflow_issue.rs` | NEW: `WorkflowIssue { code, path, id?, field?, blocking, measured?, detail? }` and code lists |
| `crates/content/src/queue.rs` | NEW: `queue(tree, level?, batch_size?) -> Queue` |
| `crates/content/src/claims.rs` | NEW: claims types, parser, evaluator |
| `crates/content/src/lint.rs` | NEW: prose lint rules, corpus overlap |
| `crates/content/src/lib.rs` | wiring only |
| `crates/content/tests/fixtures/claims/**` | NEW: good and broken claims files for the `good/` tree |
| `crates/content/tests/workflow_golden.rs` | NEW: golden text output of queue, claims, lint |
| `crates/sim-cli/src/content_workflow.rs` | NEW: `queue`, `claims` and `lint` handlers |
| `crates/sim-cli/src/main.rs` | wiring only |
| `crates/sim-cli/tests/content_workflow_cli.rs` | NEW: exit codes, `--json`, determinism |
| `content/claims/*.json` | NEW: claims per experiment lesson and challenge |
| `content/lint.json` | NEW: banned terms, number allow-list |
| `scripts/content-workflow/{findings,sample,check-agents}.mjs` + `*.test.mjs` | NEW |
| `.claude/agents/content-review-{accuracy,pedagogy,bilingual,originality}.md` | NEW |
| `.claude/agents/content-researcher.md` | updated: pipeline role, claims, contracts |
| `.claude/skills/content-batch/SKILL.md` | NEW: gated outer loop |
| `.claude/workflows/content-batch.workflow.js` | NEW: Stages 1–6 |
| `.github/workflows/content.yml`, `package.json`, `.gitignore`, `content/README.md` | wiring |

## Phases

| Phase | Tasks |
|---|---|
| 1. Tooling: queue, claims, lint, CLI, L0 backfill, CI | 1–13 |
| 2. Agents, helpers, driver, pilot | 14–17 |
| 3. Level batches on the current engine | 18–24 |
| 4. Close-out | 25 |
| Integration tasks (not executed in this branch) | INT-7-1 … INT-7-12 |

---

## Phase 1: Tooling

### Task 1: `WorkflowIssue` and `queue` classification

**Files:** create `crates/content/src/workflow_issue.rs`, `crates/content/src/queue.rs`; modify
`crates/content/src/lib.rs` (wiring).

**Interfaces:** `pub fn queue(tree: &ContentTree, level: Option<LevelId>, batch_size: Option<usize>) -> Result<Queue, Report>`
(the `Err` is the validation report when the curriculum cannot be built).
`Queue { items: Vec<QueueItem>, batches: Vec<Batch> }`,
`QueueItem { id, level, kind: ItemKind, lesson_kind: Option<LessonKind>, status: QueueStatus, missing: Vec<String>, gaps: Vec<String>, prerequisites: Vec<String> }`,
`enum QueueStatus { Authored, Eligible, WaitsPlanned, WaitsGap }` (kebab-case in JSON).

- [ ] **Step 1: failing tests** in `queue.rs` using `test_util::good_tree()` and `edit_levels`:

```rust
#[test]
fn stub_needing_a_planned_component_waits() {
    let mut t = good_tree();
    edit_levels(&mut t, |v| add_stub(v, "L0", "l0-fx-later", "experiment",
        json!({"components": ["client", "redis"]})));
    let q = queue(&t, None, None).unwrap();
    let it = q.items.iter().find(|i| i.id == "l0-fx-later").unwrap();
    assert_eq!(it.status, QueueStatus::WaitsPlanned);
    assert_eq!(it.missing, vec!["component:redis"]);
}

#[test]
fn stub_named_by_a_gap_waits_unless_reading() {
    let mut t = good_tree();
    edit_levels(&mut t, |v| {
        add_stub(v, "L0", "l0-fx-exp", "experiment", json!({"components": ["client"]}));
        add_stub(v, "L0", "l0-fx-read", "reading", json!({}));
        v["engineGaps"]["fx-gap"] = json!({"description": "x", "neededBy": ["l0-fx-exp", "l0-fx-read"]});
    });
    let q = queue(&t, None, None).unwrap();
    assert_eq!(status(&q, "l0-fx-exp"), QueueStatus::WaitsGap);
    assert_eq!(status(&q, "l0-fx-read"), QueueStatus::Eligible); // R-5
}

#[test]
fn authored_items_are_authored_and_level_filter_applies() {
    let q = queue(&good_tree(), Some(LevelId::L0), None).unwrap();
    assert!(q.items.iter().all(|i| i.level == LevelId::L0));
    assert_eq!(status(&q, "l0-fx-capacity"), QueueStatus::Authored);
}
```

`add_stub` and `status` are test helpers in the same module. The stub JSON shape is
`RoadmapLesson` (copy the fields of an existing stub in `content/levels.json`).

- [ ] **Step 2:** `./dev cargo test -p content queue::` fails (module missing).
- [ ] **Step 3:** implement by building `curriculum(tree)` and mapping each item: a folder means
  `Authored`; a stub with `kind == reading` means `Eligible`; any `engineGaps.neededBy` hit means
  `WaitsGap`; a non-empty `engine.missing` means `WaitsPlanned`; otherwise `Eligible`. Keep the
  `levels.json` order.
- [ ] **Step 4:** tests pass, then fmt and clippy.
- [ ] **Step 5:** commit `feat(content): queue classifies roadmap stubs by engine readiness`.

### Task 2: batch planning and research ownership

**Interfaces:** `Batch { index, items: Vec<String>, research_owners: BTreeMap<String, String>, prerequisite_stubs: BTreeMap<String, Vec<String>> }`.

- [ ] **Step 1: failing tests:**
  - With 5 eligible stubs and `batch_size = 2`, there are 3 batches of sizes 2, 2, 1, in
    `levels.json` order.
  - Two items in one batch that list the same research note: the owner is the first of them.
  - A stub prerequisite that is not authored and not earlier in the batch appears in
    `prerequisite_stubs[item]`.
  - An eligible item whose prerequisite is a later eligible stub is still batched (the validator
    already rejects a prerequisite listed after the item, so this cannot occur in a valid tree;
    the test asserts the order is unchanged).
  - `batch_size = 0` gives `Err` from the CLI layer (Task 3), not a panic; here `None` means one
    batch with every eligible item.
- [ ] **Step 2:** the tests fail.
- [ ] **Step 3:** implement. Challenge stubs get research owners from their prerequisites' notes
  only when no lesson in the batch owns those notes (they read and never write, so they get no
  entry).
- [ ] **Step 4:** pass, fmt, clippy.
- [ ] **Step 5:** commit `feat(content): queue groups eligible stubs into batches with research-note owners`.

### Task 3: `sim-cli content queue`

**Files:** create `crates/sim-cli/src/content_workflow.rs`, `crates/sim-cli/tests/content_workflow_cli.rs`;
wire `ContentCmd::Queue { dir, level: Option<String>, batch_size: Option<usize>, json }` in `main.rs`.

- [ ] **Step 1: failing CLI tests** (assert_cmd, on `crates/content/tests/fixtures/good`):
  - exit 0. The text output has one line per item, `<status> <id> [missing…] [gaps…]`, then
    `batch <n>: <ids>`.
  - `--json` parses as `Queue`.
  - `--level L9` exits 2 with `unknown level`; `--batch-size 0` exits 2.
  - Running it twice gives identical bytes.
- [ ] **Step 2:** fail. **Step 3:** implement. **Step 4:** pass.
- [ ] **Step 5:** run on the real tree and check the counts against spec §3:
  `./dev cargo run -q -p sim-cli -- content queue content --json | node -e '…count by level/status…'`
  must give L1 eligible = 13, L2 = 10, L3 = 7, L4 = 7, L5 = 2, L6 = 9. If a count differs,
  investigate and report. Do not change the spec numbers to match.
- [ ] **Step 6:** commit `feat(sim-cli): content queue`.

### Task 4: claims file types and parsing

**Interfaces:** `ClaimsFile { format_version: u32, item: String, seeds: Vec<u32> (default [1]), margin_pct: f64 (default 10), claims: Vec<Claim> }`;
`enum Claim { Compare { id, left: RunRef, right: RunRef, metric, op, factor: Option<f64>, delta: Option<f64> }, Sweep { id, control, from: RunRef, metric, trend: Trend } }`
(serde tag `type`, `deny_unknown_fields`); `RunRef` parsed from `defaults` | `choice:<A-F>` | `mode:<id>/reference` | `mode:<id>/naive`.
Loader `load_claims(dir: &Path) -> BTreeMap<String, Result<ClaimsFile, WorkflowIssue>>` reads `<dir>/claims/*.json`
(the only new I/O; kept in `claims.rs::load_claims`, mirroring `tree.rs`).

- [ ] **Step 1: failing tests** (`claim.parse` each): unknown field; `formatVersion` 2; empty
  `claims`; duplicate claim id; `left == right`; both `factor` and `delta`; `factor <= 0`; a seed
  list with duplicates or longer than 10; `marginPct` outside `[0, 50]`; a file name that differs
  from `item`. Plus `claim.unknown-item` when `item` is neither a lesson nor a challenge folder.
- [ ] **Step 2–4:** fail, implement, pass.
- [ ] **Step 5:** commit `feat(content): claims file format and parser`.

### Task 5: evaluate `compare` claims

**Interfaces:** `pub fn check_claims(tree: &ContentTree, claims: &BTreeMap<…>, strict: bool) -> ClaimsReport`
(`ClaimsReport { items: Vec<ClaimsItem>, passed, failed, warnings }`,
`ClaimsItem { id, issues: Vec<WorkflowIssue>, runs: Vec<RunSummary> }`). Runs reuse
`engine_input::lesson_input` / `mode_input` and `sim_core::simulate`, labelled like the validator
plus `@seed<n>`.

- [ ] **Step 1:** add `crates/content/tests/fixtures/claims/good/l0-fx-capacity.json` with two
  compare claims that hold on the good tree (measure first with `content validate --json` on
  `good/`, and keep the measured numbers in a comment in the test). Failing tests:
  - Good claims pass.
  - Flipping the op gives `claim.compare-fails` with `measured` = the left value and `detail` =
    `"right=<value>"`.
  - `choice:Z` gives `claim.unknown-run`. `mode:x/reference` on a lesson gives `claim.unknown-run`.
  - A blocked item (edit the good tree to use `redis`) is skipped with no runs and no issues.
  - A metric that is `null` (not measured) gives `claim.compare-fails` with `detail` = `"not measured"`.
- [ ] **Step 2–4:** fail, implement, pass.
- [ ] **Step 5:** commit `feat(content): compare claims on engine runs`.

### Task 6: evaluate `sweep` claims

- [ ] **Step 1: failing tests:**
  - A sweep of `cpu` over `[1, 2, 4]` from `choice:B` on `p95` with `trend: non-increasing` passes.
  - The same with `increasing` gives `claim.trend-fails`, with `detail` listing
    `option=value` pairs in order.
  - An unknown control gives `claim.unknown-control`.
  - A sweep on a challenge gives `claim.parse` (lessons only).
  - A control whose options are not numeric is still swept in the authored option order.
- [ ] **Step 2–4:** fail, implement, pass.
- [ ] **Step 5:** commit `feat(content): sweep claims over a control's options`.

### Task 7: seeds, margins, missing claims, `--strict`

- [ ] **Step 1: failing tests:**
  - With `seeds: [1, 2, 3]`, every choice is run for each seed. A fixture lesson whose correct
    choice sits exactly on its `p95` goal under seed 1 (build it with `edit_json` and a
    `poisson` arrival) gives `claim.seed-flip` naming the seed and goal, or the test records
    that the engine is seed-insensitive for that input and uses a constructed `RunSummary` set
    through the internal `grade_runs` function instead. Both paths must be covered; do not drop
    the test.
  - A goal measured within `marginPct` of its threshold gives `claim.thin-margin` (warning),
    with `measured` set.
  - An experiment lesson or challenge with no claims file gives `claim.missing` (warning), or a
    blocking issue with `strict = true`. Reading lessons never get it.
  - Determinism: `check_claims` with `RAYON_NUM_THREADS=1` and with the default number of
    threads serialises to identical JSON.
- [ ] **Step 2–4:** fail, implement, pass.
- [ ] **Step 5:** commit `feat(content): seed robustness, thin margins and missing-claims rule`.

### Task 8: claims text report and golden test

- [ ] **Step 1:** create `crates/content/tests/workflow_golden.rs`, which snapshots (insta) the
  text reports of `check_claims` on `fixtures/claims/good` and `fixtures/claims/broken`. `broken/`
  holds one file per `claim.*` code, written by hand. The test asserts every code in
  `workflow_issue::CLAIM_CODES` appears in the broken report.
- [ ] **Step 2:** fail, because the text output does not exist yet. **Step 3:** implement
  `ClaimsReport::to_text` with lines `PASS <id>` / `WARN <id> <code> …` / `FAIL <id> <code> …`
  and the summary line `N items: P passed, F failed, W warnings`.
- [ ] **Step 4:** accept the snapshots after reading them.
- [ ] **Step 5:** commit `test(content): golden claims reports cover every claim code`.

### Task 9: `sim-cli content claims`

- [ ] **Step 1: failing CLI tests:** exit 0 on the good fixture; exit 1 on broken; `--strict`
  turns `claim.missing` into exit 1; `--json` parses; output is identical across two runs and
  across `RAYON_NUM_THREADS=1`; exit 2 for an unreadable dir.
- [ ] **Step 2–4:** fail, wire `ContentCmd::Claims { dir, strict, json }`, pass.
- [ ] **Step 5:** commit `feat(sim-cli): content claims`.

### Task 10: lint rules (number parity, banned terms, quotes, length, untranslated)

**Heading table (contracts §4, §11.4):** `lint.rs` holds `HEADINGS`, a mirror of the app's
`HeadingTable` (`apps/web/src/contracts/content.ts`) for the `lesson` roles (`outcome`, `picture`,
`terms`, `misconceptions`, `experiment`, `questions`, `feedback`, `takeaways`) and the `challenge`
roles (`scenario`, `outcome`, `hints`) in `vi` and `en`, with a comment naming the TS constant as
its twin. Concept roles are added when sp4 defines their strings. INT-C-6 adds the test that
compares the two tables. Per-section number parity looks sections up by role through this table.
A unit test asserts that `HEADINGS` equals the headings `prose_check.rs` requires, so the mirror
cannot drift from the validator.

**Interfaces:** `pub fn lint(tree: &ContentTree, cfg: &LintConfig, corpus: Option<&Corpus>) -> LintReport`;
`LintConfig { banned: Vec<String>, number_allow: BTreeMap<String, Vec<String>> }` read from
`<dir>/lint.json` (missing file = empty config).

- [ ] **Step 1: failing unit tests**, one or more per code:
  - Number normalisation: VI `12.000` = EN `12,000`; VI `0,5` = EN `0.5`; `1.5` in VI (a decimal
    written the English way) is reported; `2026`, `p95`, `p99`, `M1`, `q1` and `h1` are ignored
    as non-quantities; numbers inside fenced code are ignored.
  - `lint.number-parity` is checked per keyed item (`- **B**:`) and per required section, and the
    report names the section and the differing numbers.
  - `lint.banned-term` is case-insensitive, whole word.
  - `lint.long-quote`: 12 words in `“…”` is reported, 11 is not; a `> ` block counts.
  - `lint.length` warns at both bounds. `lint.untranslated` warns on an 8-word unaccented line in
    vi.md and ignores table rows, code and `**term**` glosses.
- [ ] **Step 2–4:** fail, implement, pass.
- [ ] **Step 5:** commit `feat(content): prose lint rules`.

### Task 11: corpus overlap

- [ ] **Step 1: failing tests:** a corpus file that shares a 10-word run with en.md, after
  lower-casing, punctuation stripping and whitespace collapse, gives `lint.overlap` with the
  matched text in `detail` (cut to 120 characters); 9 words does not; a VI corpus file checks
  vi.md; an empty or missing corpus dir gives no issues. Matching uses a rolling hash over
  10-grams in a `BTreeSet<u64>` with exact confirmation, so it is deterministic.
- [ ] **Step 2–4:** fail, implement, pass.
- [ ] **Step 5:** commit `feat(content): corpus overlap check for originality`.

### Task 12: `sim-cli content lint`

- [ ] **Step 1: failing CLI tests:** exit codes 0, 1 and 2 as for claims; `--corpus <dir>`;
  `--json`; determinism.
- [ ] **Step 2–4:** fail, wire `ContentCmd::Lint { dir, corpus, json }`, pass.
- [ ] **Step 5:** run `content lint content` on the real L0 tree. Record every issue. Fix L0
  prose only for blocking issues that are real mistakes, one commit per item
  (`content: fix <code> in <id>`). A false positive is fixed in the rule plus a unit test, never
  through the allow-list, unless the difference is deliberate in the prose.
- [ ] **Step 6:** commit `feat(sim-cli): content lint`.

### Task 13: L0 claims backfill, lint config, CI and scripts

- [ ] **Step 1:** write `content/claims/<id>.json` for the 9 L0 experiment lessons and the 3 L0
  challenges. Each states the direction its prose promises (for example
  `l0-throughput-and-capacity`: `choice:A p95 < 0.1 × choice:B p95`, and a sweep of `cpu` from
  `choice:D` with `requestsRejected` non-increasing), with `seeds: [1,2,3,4,5]`. Run
  `content claims content --strict` until it passes. If a claim the prose makes does not hold,
  stop and report it to the owner. Do not weaken the claim and do not edit the prose without
  approval.
- [ ] **Step 2:** `content/lint.json` with `banned` (the reference product's name and the titles
  of the books in `content/sources/books.md` that lessons must not name) and an empty allow-list.
- [ ] **Step 3:** `.github/workflows/content.yml`: add steps
  `./target/ci/sim-cli content claims content --strict` and `./target/ci/sim-cli content lint content`
  after validate. `package.json`: `content:claims` and `content:lint`. `.gitignore`:
  `.content-corpus/`.
- [ ] **Step 4:** `./dev pnpm test` and `./dev pnpm content:validate content:claims content:lint`
  are green. Time the CI job on the PR; the content job must stay under 3 minutes warm (spec §12
  of the content-format spec).
- [ ] **Step 5:** commit `content: claims for L0 experiments and challenges; ci: run claims and lint`.

## Phase 2: Agents, helpers, driver, pilot

### Task 14: agent definitions (owner review gate)

**Files:** create the four `content-review-*.md` files; update `content-researcher.md`.

- [ ] **Step 1:** write each reviewer with: frontmatter (`name`, `description`, `tools` per spec
  §6.1, `model`); its checklist (spec §4.5); its inputs; the finding JSON (spec §7.2) as the only
  output; "never edit files, never run git"; the originality rules copied from the researcher
  definition.
- [ ] **Step 2:** update `content-researcher.md` with a pipeline section: research-owner mode vs
  author mode; claims files; the author → driver contract (spec §7.1); the max-6 mechanical loop;
  that it writes only its own item paths; parked-item reporting; and "measure, never guess". It
also says that an experiment item's keyed misconceptions and feedback feed the tutor and the
bench through `ProseText` (contracts §4), so keys stay exactly `M*`, `A`–`F`, `q*` and `h*`.
- [ ] **Step 3:** **stop and ask the owner to review the agent files (D10).** Continue only after
  approval.
- [ ] **Step 4:** commit `chore(agents): content author pipeline role and four content reviewers`.

### Task 15: Node helpers (TDD)

**Files:** `scripts/content-workflow/findings.mjs`, `sample.mjs`, `check-agents.mjs` and their
`*.test.mjs`.

- [ ] **Step 1: failing tests** (`./dev node --test scripts/content-workflow/`):
  - `findings`: a schema reject (missing `evidence` downgrades blocking to advisory); dedupe of
    two reviewers' findings on the same normalised evidence, keeping both reviewer names and the
    strictest severity; `decide(item, findings, round)` returns `pass` with no blocking finding,
    `fix` with a blocking finding and round < 2, `park` with a blocking finding at round 2.
  - `sample`: the same batch id gives the same sample; it includes every challenge and every
    flagged item; it takes 25 % of the rest, at least 2, rounded up.
  - `check-agents`: on the real `.claude/agents/`, every `content-review-*` lacks Write, Edit and
    NotebookEdit, and every content agent mentions the workflow spec path. On a temporary copy
    with `Write` added to a reviewer, the check fails.
- [ ] **Step 2–4:** fail, implement, pass. Add `"test:content-workflow": "node --test scripts/content-workflow/"`
  to `package.json` and call it from the root `test` script.
- [ ] **Step 5:** commit `feat(content-workflow): finding gate, spot-check sampler and agent config check`.

### Task 16: `/content-batch` skill and Workflow script

- [ ] **Step 1:** write `.claude/skills/content-batch/SKILL.md`: arguments `<level> [--batch n]`.
  Steps: run the queue (abort if the batch is empty) → call Workflow
  `content-batch.workflow.js` with `{ level, batch, items, researchOwners, prerequisiteStubs }`
  (or the documented sequential fallback) → apply `findings.mjs decide` → Stage 7 integration
  (serial, per spec §4.7) → `sample.mjs` → batch report → stop for the owner.
- [ ] **Step 2:** write `.claude/workflows/content-batch.workflow.js` (`meta` with phases Research,
  Author, Review, Fix). It validates `args` and throws on a bad shape (fail closed). It runs
  research owners in `parallel`, then authors in `parallel` (cap 4), then reviewers per item in
  `parallel` with the finding schema, then up to 2 fix rounds for items with blocking findings
  (the reviewer that raised each one re-checks). It returns
  `{ items: [{ id, author, findings, rounds }] }`. It makes no gate decisions.
- [ ] **Step 3:** test: `./dev node --check .claude/workflows/content-batch.workflow.js`, and a
  `dryRun: true` argument returns the stage plan without starting agents. Assert that in a small
  node test that loads the file as text and evaluates `meta`, or skip it if the Workflow runtime
  cannot be loaded outside Claude Code; record which.
- [ ] **Step 4:** commit `feat(content-workflow): content-batch skill and workflow script`.
- [ ] **Step 5:** open the tooling PR `feat/sp7-content-workflow` → `release/v1`
  (Tasks 1–16) with a description; auto-merge on green CI.

### Task 17: pilot (2 items)

- [ ] **Step 1:** on `feat/sp7-content-l1` (from `release/v1` after the tooling PR merges), run
  `/content-batch L1` restricted to `l1-vertical-scaling` (experiment) and `l1-stateless-servers`
  (reading).
- [ ] **Step 2:** record tokens per stage and wall-clock time, review statistics, and every
  friction point (agent instructions that were unclear, gate false positives).
- [ ] **Step 3:** fix the agent, skill or helper problems found (each fix TDD'd where it touches a
  helper). Update spec §11 with the measured numbers (docs commit).
- [ ] **Step 4:** owner spot-check of both items (both are always sampled in the pilot).
- [ ] **Step 5:** commits: one per item (`content: add <id>`), and
  `docs(content-workflow): pilot measurements`.
- [ ] **Step 6:** stop. Record the measured cost per item against contracts A6 (about $2.6 per
  item) in the report to the owner. No batch runs after the pilot without the owner's go-ahead.

## Phase 3: Level batches on the current engine

Every batch task has the same steps:

0. **Owner go-ahead for this level's batch** (money-spending, contracts A6 and §10). Without it,
   stop.
1. `git fetch && git rebase origin/release/v1`, then `content curriculum` if `curriculum.json`
   conflicts (never hand-merge it).
2. `content queue content --level <L> --batch-size 8 --json`. The batch is exactly the queue's
   eligible list. If it differs from the list below, use the queue and explain the difference in
   the batch report.
3. `/content-batch <L>`.
4. G1–G5 on the whole tree, then the owner spot-check (D8), then the status flip (D5).
5. PR per D2 with the batch report as its description. Auto-merge on green CI.

### Task 18: L1 batch 1 (experiments, 6 after the pilot)

`l1-vertical-limits`, `l1-horizontal-scaling`, `l1-load-balancer-intro`, `l1-n-plus-one`,
`l1-lb-redundancy`, `l1-public-entry-point`.

### Task 19: L1 batch 2 (reading and a challenge, 5)

`l1-reverse-proxy-and-gateway`, `l1-availability-zones`, `l1-dns-and-global-entry`,
`l1-rolling-deploys`, `c-l1-no-single-point`. Stub prerequisites the queue lists (for example
`l1-health-checks`, which waits for a gap) must not be assumed in the prose. Then open the L1 PR
(pilot + batches 1–2 = 13 items).

### Task 20: L2 (10)

Experiments `l2-indexes`, `l2-read-replicas`, `l2-db-failover`; reading `l2-sql-vs-nosql`,
`l2-data-modeling`, `l2-write-patterns`, `l2-denormalization`, `l2-schema-evolution`,
`l2-search-indexing`; challenge `c-l2-failover-drill`. Two batches (5 + 5). L2 PR.

### Task 21: L3 (7)

Experiment `l3-observability-basics`; reading `l3-sync-vs-async`, `l3-rate-limit-algorithms`,
`l3-dead-letter-queues`, `l3-service-discovery`, `l3-auth-basics`, `l3-slos-error-budgets`. L3 PR.

### Task 22: L4 (7, reading only)

`l4-why-distributed-is-hard`, `l4-pacelc`, `l4-consistency-models`, `l4-replication-strategies`,
`l4-logical-clocks`, `l4-gossip`, `l4-anti-entropy`. Reading checks carry the whole lesson, so
the pedagogy reviewer also checks that each `single` question tests understanding, not recall. L4
PR.

### Task 23: L5 (2, reading only)

`l5-interview-framework`, `l5-estimation-deep-dive`. Combined with Task 22 into one PR if the
owner prefers (D2).

### Task 24: L6 (9)

Experiments `l6-capacity-planning`, `l6-cost-tradeoffs`; reading `l6-multi-region-basics`,
`l6-paxos-and-friends`, `l6-event-sourcing-cqrs`, `l6-slo-alerting`, `l6-observability-at-scale`,
`l6-zero-downtime-migrations`; challenge `c-l6-cost-cut`. L6 PR.

## Phase 4: Close-out

### Task 25: report and hand-off

- [ ] **Step 1:** update `content/REPORT.md` with a new section for this run: items added per
  level, items parked with reasons, needs discovered (stub needs that were wrong), new
  `engineGaps` candidates (proposed in the report, not added to `levels.json` without owner
  approval), total tokens, cost and time against spec §11.
- [ ] **Step 2:** `content queue content --json` snapshot attached to the hand-off message. Hand
  the integration list below to the coordinator.
- [ ] **Step 3:** commit `content: sub-project 7 run report`.

---

## Integration tasks (not executed in this branch)

Each task connects this sub-project to another module. None of them runs here. The integration
plan (`docs/superpowers/plans/2026-12-23-integration.md`) schedules all of them, and its INT-C-*
tasks are authoritative where they differ from the detail below: INT-7-1, -4 and -12 → INT-C-1;
INT-7-6 → INT-C-6; INT-7-7 → INT-C-9; INT-7-8 → INT-C-8; INT-7-5 and -9 → INT-C-10; INT-7-10 →
INT-C-17; INT-7-2 → INT-C-21; INT-7-3 → INT-C-22; INT-7-11 → INT-C-23. The content-only tasks
(INT-7-2, -3, -4, -11) keep their detail here too.

### INT-7-1: Re-check readiness after engine 1b

- **Modules:** `crates/content` (queue, curriculum) × engine 1b (`sim-core` capabilities,
  `content/levels.json` `engine.planned` and `engineGaps`).
- **Contract:** 1b does not edit `levels.json` on its branch. INT-C-1 moves the built names out
  of `engine.planned` (components, faults, dynamic, behaviors) and deletes the 14 resolved
  `engineGaps`. `sim_core::capabilities()` reports every built component, fault and metric. The queue
  needs no code change.
- **Wire:** rebase onto `release/v1` with 1b merged; run `content queue content --json`; diff it
  against the Task 25 snapshot.
- **Acceptance:** every L1 stub is `eligible`, and each stub that the 13 closed gaps or the 1b
  planned names covered has moved to `eligible`. `content validate`, `claims --strict` and `lint`
  stay green on all authored items.

### INT-7-2: L1 batch on the 1b engine

- **Modules:** content pipeline × engine 1b.
- **Contract:** the items are `l1-lb-algorithms`, `l1-health-checks`, `l1-session-store`,
  `l1-autoscaling`, `l1-cdn-static-content`, `l1-object-storage-for-assets` (waiting for gaps 1b
  closes), `c-l1-photo-news`, `c-l1-day-and-night` (same), and `c-l1-launch-day`,
  `c-l1-exit-regional-store` (waiting for 1b planned names). The queue must list all 10 as
  `eligible` first (INT-7-1).
- **Wire:** run the Phase 3 batch steps for L1 with the 1b engine.
- **Acceptance:** G1–G5 green; every item has claims; `c-l1-exit-regional-store` (the L1 exit
  check) passes its standard mode with reference and naive designs; owner spot-check approved.

### INT-7-3: L2–L6 batches for items that wait only for 1b

- **Modules:** content pipeline × engine 1b.
- **Contract:** the 30 `waits-planned` items in spec §3, minus the 2 L1 challenges in INT-7-2 (28 items), plus any gap item that INT-7-1 shows 1b unblocked outside L1, run per level.
  `c-l0-far-and-busy` also needs per-mode calibration, which format v1 lacks. It waits for a
  format decision (INT-7-9) and is not forced.
- **Wire:** Phase 3 steps per level, after INT-7-1.
- **Acceptance:** G1–G5 green; every item either merged or parked with a reason.

### INT-7-4: Calibration drift check after 1b

- **Modules:** authored content × 1b calibration changes.
- **Contract:** 1b may change calibration constants. Authored items keep their meaning, and only
  their numbers may move.
- **Wire:** on the 1b merge commit, run `validate`, `claims --strict` and `lint`; list every
  changed run metric and every new `thin-margin`.
- **Acceptance:** no blocking issue. Where a number moved, the prose numbers are updated in the
  same PR (bilingual parity still green). A claim that no longer holds is reported to the owner
  and the engine team, and is not weakened.

### INT-7-5: Dynamic features and behaviors in authored items

- **Modules:** `crates/content` format × engine 1b (open item in the content-format plan, Task 25).
- **Contract:** 1b adds a way for an authored item to declare `dynamic` and `behaviors` needs.
  Queue and claims read it through `curriculum()`. Claims about time behaviour (autoscaling
  reaction, retry storms) need per-tick series in `RunSummary` or a new claim type.
- **Wire:** extend `claims.rs` with a `timeline` claim type only after 1b defines the series
  shape. Add tests first.
- **Acceptance:** an autoscaling lesson's claims file states "p95 recovers within N s after the
  surge" and passes on the 1b engine.

### INT-7-6: Lessons render in the sp4 reader

- **Modules:** `content/lessons/**` × sp4 lesson reader (`apps/web`).
- **Contract:** format v1 prose: front matter `id`/`title`; required `##` sections; keyed items
  `- **KEY**: …`; tables; inline code; review questions. The reader shows every authored lesson in
  VI and EN.
- **Wire:** sp4's loader enumerates `content/lessons/*` (not a hard-coded list).
- **Acceptance:** sp4's e2e visits every authored lesson id in `/` (VI) and `/en` with no console
  error and no axe violation, and the experiment panel loads the lesson's controls and choices.

### INT-7-7: Challenges play in sp5

- **Modules:** `content/challenges/**` × sp5 challenge player × the wasm engine.
- **Contract:** format v1 `challenge.json`. In the app worker, the reference design of each mode
  passes every goal and the naive design fails its `failsGoals`, giving the same metrics as
  `sim-cli` (same engine, same seed).
- **Wire:** an sp5 test that loads every authored challenge, builds reference and naive per mode,
  and runs them through `@sd/sim`.
- **Acceptance:** every authored challenge and mode matches the `sim-cli content validate --json`
  runs exactly (byte-equal metrics).

### INT-7-8: Status semantics in the app

No app change. Every status is listed and `draft` carries the "Bản nháp" pill (contracts A8,
`StatusPolicy`). D5's flip to `published` stays the workflow's release record. (Scheduled as
INT-C-8 in the integration plan only to confirm this.)

### INT-7-9: Format changes from sp4/sp5 (or 1b)

- **Modules:** `crates/content` types × any sub-project that bumps `formatVersion` or adds fields.
- **Contract:** a format change ships with a migration of every authored item and every claims
  file, and the validator, queue and claims stay green.
- **Wire:** a migration script in the PR that changes the format.
- **Acceptance:** `content validate`, `claims --strict`, `lint` and `curriculum --check` are green
  on the migrated tree; `c-l0-far-and-busy` becomes expressible if per-mode calibration is added.

### INT-7-10: AI feedback reads lesson keys (sp6)

- **Modules:** content prose keys × sp6 AI feedback.
- **Contract:** sp6 reads the misconception (`M*`) and feedback (`A`–`F`, `q*`) keyed items
  read-only. Content never adds AI-specific fields.
- **Wire:** sp6 parses prose with the same rules as `crates/content/src/prose.rs` (or uses its
  output).
- **Acceptance:** for every authored lesson, sp6 finds each wrong choice's misconception and
  feedback text in both languages.

### INT-7-11: Uncovered engine gaps

- **Modules:** `content/levels.json` `engineGaps` × future engine plans.
- **Contract:** 86 items wait for gaps no plan covers. The Task 25 report ranks the gaps by the
  number of items each unblocks, and adds any needs discovered during batches.
- **Wire:** the coordinator turns the ranked list into engine plan input.
- **Acceptance:** each future engine plan names the gaps it closes; INT-7-1 runs again after it.

### INT-7-12: CI and `sim-cli` merge with 1b

- **Modules:** `crates/sim-cli/src/main.rs`, `.github/workflows/content.yml` × engine 1b.
- **Contract:** sp7 adds only `ContentCmd` variants and match arms; 1b adds its own commands.
  Both sets survive the merge.
- **Wire:** whoever merges second resolves `main.rs` by keeping both sets.
- **Acceptance:** `./dev pnpm test` green; `sim-cli content queue|claims|lint` and 1b's commands
  all appear in `sim-cli --help`; the content CI job runs all four content steps.

## Spec coverage

| Spec | Tasks |
|---|---|
| §3 what can be written now | 1–3 (queue), 18–24 |
| §4 pipeline stages | 14, 16, 17, Phase 3 |
| §5.1 queue | 1–3 |
| §5.2 claims | 4–9, 13 |
| §5.3 lint | 10–12 |
| §5.4 Node helpers | 15 |
| §6 agents and driver | 14, 16 |
| §7 contracts | 14, 15, 16 |
| §8 gates | 13, 15, Phase 3 |
| §9 batch report | 16, Phase 3, 25 |
| §10 PR flow | 16 (tooling PR), Phase 3 |
| §11 cost | 17, 25 |
| §12 integration | INT-7-1 … INT-7-12 |
| §14 done-when | 13, 16, 17, 24, 25 |

## Risks

1. **The Workflow tool is unavailable** in the session that runs batches. The skill's sequential
   fallback keeps output identical; only wall-clock time grows (about 3×).
2. **The engine is seed-insensitive** for most 1a inputs (constant arrivals), so `seed-flip` rarely
   fires. Margins (`thin-margin`) carry most of the drift protection. Task 7 covers both paths.
3. **Stub needs are wrong.** An "eligible" experiment may turn out to need a 1b feature once it
   is expressed in JSON. It is parked and reported, and the batch continues (G7).
4. **Reviewer noise.** Too many advisory findings slow batches. The pilot tunes reviewer
   instructions before Phase 3.
5. **Number-parity false positives** from prose such as "two" vs "2". The rule compares digits
   only; spelled-out numbers are the bilingual reviewer's job.
6. **Rate limits.** At about 0.9 M tokens per item, a batch of 8 can hit subscription limits. The
   driver records progress per item, so a stopped batch resumes from the first unfinished item.
