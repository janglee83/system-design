# Accounts, Progress Sync, Leaderboard and AI Tutor Implementation Plan (sub-project 6)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Optional accounts on our own backend, local-first sync of progress and designs, a leaderboard whose results the server re-verifies with the deterministic engine, a profile area, and a Claude-backed tutor that switches off cleanly without an API key.

**Architecture:** Next.js 15 route handlers (Node runtime) in `apps/web/app/api/**` call server-only modules in `apps/web/src/server/**` (Drizzle + `pg` on Postgres 17, `arctic` OAuth, opaque hashed sessions, a `worker_threads` engine pool running `@sd/sim/node`, the Anthropic SDK). Browser code lives in `apps/web/src/features/account/**` and `apps/web/src/features/tutor/**`; it keeps IndexedDB as the source the UI reads and syncs through a small JSON protocol. Progress is an event log folded by one pure reducer shared by browser and server.

**Tech Stack:** as the app plan, plus PostgreSQL 17 (compose service `db`), `drizzle-orm`, `drizzle-kit`, `pg`, `arctic`, `@node-rs/argon2`, `@anthropic-ai/sdk`, `server-only`, `fast-check` (dev), gitleaks (CI image). Versions are pinned in Task 2.

**Spec:** `docs/superpowers/specs/2026-12-21-accounts-ai-design.md`

**Previous plans (style, APIs):** `docs/superpowers/plans/2026-10-20-app-lab.md`, `docs/superpowers/plans/2026-10-20-content-format.md`

**Feature checklist:** `docs/feature-parity.md` (rows marked 6; spec §14)

## Amendments: cross-sub-project contracts (2026-12-23)

`docs/superpowers/specs/2026-12-23-cross-contracts.md` §11.3 overrides this plan wherever they differ. Shared types come from `@/contracts` (`apps/web/src/contracts/**`, types only, never edited on this branch; a needed change stops work and goes to the coordinator). `features/account/contracts.ts` only re-exports `@/contracts`.

| Task | Amendment |
|---|---|
| Global | One progress model (contracts §3): sp4's `ProgressStore`, `ProgressSnapshot`, `ProgressEvent` (`{ id, v: 1, occurredAt, cause, change }`) and `ProgressSyncPort`. This branch has no own event union, snapshot, store or reducer. The server never writes progress. Owner decisions A1–A5 are recorded; local accounts stay off (A4). |
| 1 | Replaced: `features/account/contracts.ts` re-exports; `learnerState(events): TutorLearnerState` and `revealedHints(events, challengeId)`, pure, with tests. `fast-check` stays for sync and budget property tests. |
| 3 | `progress_events` adds `cause` (text, not null). `type` = `change.type`, `subject_id` = record id (`lessonId`, `challengeId`, `levelId`, or the lesson id of `lastLesson`), `payload` = the whole event (≤ 4096 bytes UTF-8). |
| 9 | Local accounts stay behind `SD_LOCAL_ACCOUNTS`, unset in `.env.example`; `docs/deploy.md` says not to enable it. |
| 13 | Events are validated with an envelope schema: `id` uuid, `v: 1`, `occurredAt` finite, `cause` ∈ `ProgressCause`, `change.type` ∈ `CauseChangeMap[cause]`, serialized ≤ 4096 bytes, ≤ 500 per request. INT-C-11 swaps it for sp4's `parseEvent`. |
| 15–17 | Task 17's stores and provider are deleted. Progress sync is `syncProgress(port: ProgressSyncPort, api, cursorStore)` looping `pending(500)` → POST → `acknowledge` → `ingest` while `more`, tested with an in-memory fake port. Design sync is unchanged. "Keep separate" goes through an injected `moveLocalProgressAside()`, faked here, wired in INT-C-11. |
| 20 | `verifyAttempt(rules: ChallengeRules, pool, submission: AttemptSubmission)`: the submission carries `graph` only. Stale hash or engine version → `attempt.stale`; unknown challenge → `attempt.unknown-challenge`; `rules.officialGraph` code → rejected; plus the server's own scan of `graph` for per-node overrides (defence in depth). Grade with `challengeGoals` and the shared star rule (`{ bonusRatio: 0.8 } satisfies StarRule`); store `claimMatched`. |
| 21 | No progress events from verified results. `GET /api/attempts` returns `AttemptRecord[]`. |
| 22, 24 | `LeaderboardClient` / `LeaderboardRow` / `LeaderboardBoard` from the contract; handle only (A5). |
| 25, 26 | Profile pages take a `ProgressSnapshot` from a provider port (faked here) and topics as input (INT-C-15 passes sp4's `conceptGraph`). |
| 27–31 | Body is `TutorRequest`; content from `TutorContentSource` returning `ProseText` (fake here); learner state from `learnerState(events)` of the user's synced events; limits `{ … } satisfies TutorLimits`; errors are `TutorErrorCode`. Context tests include "no quiz answers before submission", "no unrevealed hints", "no reference or naive designs". |
| 32 | `TutorButton(props: TutorButtonProps)`; also exports `tutorLabContribution(props): LabExtensionContribution` (id `tutor`, order 10) for INT-C-18. |
| 34 | Deploy guide targets A1. `ANTHROPIC_API_KEY` is set only in the host's secret store by the owner (A2); deploying and setting the key need the owner's confirmation. |

## Rulings on spec ambiguities and owner decisions

Rows marked **OD** are owner decisions; the plan implements the recommended default unless the owner overturns it before Phase 1 starts.

| # | Topic | Ruling |
|---|---|---|
| R1 | Backend shape | Route handlers inside `apps/web`; no separate service. Server modules under `apps/web/src/server/**` import `server-only`. |
| R2 | Database | Postgres 17 (`postgres:17-alpine`, exact patch pinned in Task 2). Compose service `db`, no host port published, so parallel worktrees never collide. `dev` and `web` depend on it (healthy). |
| R3 | Query layer and migrations | Drizzle + `pg`; SQL migrations generated by `drizzle-kit`, committed, forward-only, expand-then-contract. |
| R4 | Test databases | Each Vitest file in project `server-db` creates `sd_test_<random>` from a migrated template database `sd_template` and drops it after. Missing `DATABASE_URL` in CI fails, never skips. |
| R5 (OD) | Auth providers | Google + GitHub OAuth, each on only when configured; local username/password accounts behind `SD_LOCAL_ACCOUNTS=1` with optional invite codes. |
| R6 | Account linking | Never by email. Linking only from Settings while signed in. No email or avatar stored. |
| R7 | Sessions | Opaque 32-byte token, SHA-256 at rest, cookie `__Host-sd_session`, 30 days sliding / 90 absolute. |
| R8 | CSRF | SameSite=Lax + mandatory `Origin` = `SD_PUBLIC_ORIGIN` + `application/json` on every state-changing route. No CSRF token. |
| R9 | Accounts off | No `DATABASE_URL` → no account UI, all `/api/**` except `/api/tutor/status` return 404 `feature.off`; the app behaves exactly as today. |
| R10 | Progress model | Event log + shared pure reducer (`reduceProgress`), proven order-independent and idempotent by property tests. |
| R11 | Design sync | Snapshot diff of `sd-lab` against `sd-account` metadata; revisions; conflicts keep both copies; tombstones kept 90 days. `sd-lab` schema untouched. |
| R12 (OD) | Merge on sign-in | Automatic union with a one-time summary; only when the browser holds another user's data does it ask. |
| R13 (OD) | Sign-out default | Keep local copy; second button clears it. |
| R14 (OD) | Design cap | 5 000 live designs per account, 512 KB each. |
| R15 | Leaderboard verification | Server re-runs the engine; ranked attempts may not use calibration or per-node overrides; locked nodes, limits, content hash and engine version enforced. Client verdict stored only as a signal. |
| R16 (OD) | What is ranked | Per challenge+mode: cheapest verified pass (tie: p95, then time). Global: total best stars (tie: total cost, then time). Opt-in, off by default, by handle. |
| R17 (OD) | Tutor model | `claude-sonnet-5-5`, configurable. Effort `low` for ask, `medium` for explain/chaos. Server-side refusal fallback `fallbacks: "default"` (beta `server-side-fallback-2026-07-01`) on. |
| R18 (OD) | Tutor budget | $50/month global cap; 20 requests/hour and 100/day per user; signed-in users only. |
| R19 | Tutor privacy | No conversation storage; usage counts only. |
| R20 | Tutor tools | None. Chaos output is structured JSON validated against `capabilities()` and the design. |
| R21 | Engine pool | `worker_threads`, size `min(4, cpus-1)`, 2 s timeout per run, queue bound 100 (503 `engine.busy` beyond). |
| R22 (OD) | Hosting | Docker image on one small VM or a container platform (Fly.io-class) with managed Postgres; guide in `docs/deploy.md`. This branch provisions nothing. |
| R23 | i18n | New keys only under top-level `account.*` and `tutor.*` in both catalogs; leaderboard page strings under `account.leaderboard.*` (the existing `leaderboard.*` keys stay, unused keys removed only in the integration branch). |
| R24 | Integration rule | This branch does not edit sub-project 4, 5, 1b or 7 code. Every connection is an `INT-6-n` task at the end of this plan, built here against contracts with fakes. |
| R25 | Commits | One commit per task with the message given; no attribution trailers. Secret scan before every push. |

## Global Constraints

- Every build and test command runs in the dev container: `./dev <command>`. Do **not** start the `web` service on port 3000 from this worktree (another worktree may own it); e2e uses Playwright's own `next start` inside the container.
- The browser never calls an external host. The server calls only the allowlist in `src/server/egress.ts` (Anthropic API, enabled OAuth endpoints), only when configured. The reference-site scan stays as is.
- No secret, token, cookie, captured response or personal data is committed. `.env*` is gitignored except `apps/web/.env.example`. gitleaks runs in CI and locally before each push (`./dev sh -c 'gitleaks detect --no-banner'` via the pinned image, Task 6).
- All user-facing text comes from `messages/{vi,en}.json` under `account.*` / `tutor.*`; both written natively, neither a translation of the other.
- Exact dependency versions; no upgrades during the plan.
- TypeScript strict and `noUncheckedIndexedAccess`; zod `strict()` on every request body and env.
- Every query that touches user data takes a `UserId` obtained from the session, never from the request.
- Shared files are edited additively only (list below). No edit to sub-project 4, 5, 1b or 7 code (R24).

## Review Focus

1. Access control: IDOR tests exist for every user-owned resource.
2. Sync never loses data: conflict and tombstone paths have tests for both orders.
3. Leaderboard trusts nothing from the client except the design and ids.
4. Tutor: no secret reachable by the model or the browser; budget reservation is atomic; disabled mode constructs no client.
5. Migrations are reviewable SQL and safe against the previous app version.
6. The app with no `DATABASE_URL` and no `ANTHROPIC_API_KEY` is unchanged (regression e2e job).

## File Map

Owned (new):

```
apps/web/.env.example
apps/web/drizzle.config.ts
apps/web/app/api/auth/[provider]/start/route.ts, .../callback/route.ts
apps/web/app/api/auth/local/{sign-in,sign-up}/route.ts, apps/web/app/api/auth/test/sign-in/route.ts
apps/web/app/api/auth/sign-out/route.ts, apps/web/app/api/auth/sign-out-all/route.ts
apps/web/app/api/me/route.ts, apps/web/app/api/me/export/route.ts, apps/web/app/api/me/identities/route.ts
apps/web/app/api/sync/progress/route.ts, apps/web/app/api/sync/designs/route.ts
apps/web/app/api/attempts/route.ts
apps/web/app/api/leaderboard/route.ts
apps/web/app/api/tutor/status/route.ts, apps/web/app/api/tutor/chat/route.ts, apps/web/app/api/tutor/chaos/route.ts
apps/web/app/[locale]/(shell)/account/** (sign-in, overview, learning, skills, activity, designs, settings)
apps/web/src/server/** (config, http, csrf, log, egress, rate-limit, db/{schema,client,migrations,repos}, auth/*, sync/*, engine/*, attempts/*, leaderboard/*, tutor/*)
apps/web/src/features/account/** (contracts.ts, progress/*, sync/*, attempts/*, ui/*)
apps/web/src/features/tutor/** (TutorButton, TutorPanel, stream client, safe markdown)
apps/web/scripts/{db-migrate,leaderboard-reverify,admin}.mjs
apps/web/e2e/account*.spec.ts, apps/web/e2e/tutor.spec.ts, apps/web/e2e/no-backend.spec.ts
.github/workflows/secrets.yml
docs/deploy.md
```

Shared files, additive edits only:

| File | Edit | Task |
|---|---|---|
| `compose.yaml` | `db` service, `db-data` volume, `DATABASE_URL`/test env on `dev`, `depends_on` for `dev` and `web` | 2 |
| `compose.ci.yaml` | nothing unless the CI cache needs `db` tmpfs (decided in Task 2) | 2 |
| `Dockerfile` | new `web-prod` stage at the end (dev stage unchanged) | 34 |
| `.gitignore` | `.env`, `.env.local`, `.env.*.local`, `!apps/web/.env.example` | 2 |
| `.github/workflows/web.yml` | migrate step; a `no-backend` job running the regression e2e; path filter adds `apps/web/src/server/**` (already covered by `apps/web/**`) | 3, 33 |
| `apps/web/package.json`, `pnpm-lock.yaml` | dependencies and scripts `db:generate`, `db:migrate`, `leaderboard:reverify`, `admin` | 2, 3, 23 |
| `apps/web/next.config.ts` | `serverExternalPackages: ["@node-rs/argon2"]` | 9 |
| `apps/web/vitest.config.ts` | second project `server-db` (node environment) | 3 |
| `apps/web/eslint.config.mjs` | rules: no `server-only` imports from client files; no `sql.raw` outside migrations | 4 |
| `apps/web/src/security/csp.test.ts` | one case asserting no third-party host | 33 |
| `apps/web/src/shell/TopBar.tsx` | one `<AccountMenu />` slot | 12 |
| `apps/web/src/shell/command-registry.tsx` | account commands (sign in, profile, sign out) appended | 12 |
| `apps/web/app/[locale]/(shell)/leaderboard/page.tsx` | placeholder replaced (page owned by 6 per app spec §3) | 24 |
| `apps/web/messages/{vi,en}.json` | new top-level `account`, `tutor` | every UI task |
| `docs/feature-parity.md` | new section "Sub-project 6 delivery" | 35 |
| `README.md` | "Accounts and tutor" section | 35 |

## Phases and tasks

Each task: write the failing test, run it and see it fail for the expected reason, implement the minimum, run it and see it pass, commit. Commands: unit `./dev pnpm --filter @sd/web test -- <path>`; DB `./dev pnpm --filter @sd/web test -- --project server-db <path>`; e2e `./dev sh -c 'cd apps/web && pnpm build && pnpm exec playwright test <spec>'`.

## Phase 1: Contracts and foundations

### Task 1: Contract re-exports and learner state

**Files:** Create `apps/web/src/features/account/contracts.ts` (re-exports `@/contracts` only), `apps/web/src/features/account/progress/learner.ts`, `learner.test.ts`. Add dev dependency `fast-check` (Task 2 pins it).

**Interfaces:** `learnerState(events: readonly ProgressEvent[], subject: TutorSubject): TutorLearnerState`, `revealedHints(events, challengeId): string[]`.

- [ ] **Step 1: Failing tests:** revealed hints are the sorted union of `hintsRevealed` across every `challenge` change for that challenge; lesson step is the `stepIndex` of the latest lesson change for the subject lesson (ties by event id); misconceptions are the union of experiment and check misconceptions; `submittedAnswers` is null until a `check.submitted`/`check.passed` event exists, then the latest `lastAnswers`; shuffling and duplicating events gives the same state (fast-check).
- [ ] **Step 2: Run and see them fail.**
- [ ] **Step 3: Implement** as pure folds.
- [ ] **Step 4: Run and pass.**
- [ ] **Step 5: Commit** `feat(account): contract re-exports and learner state for the tutor`

### Task 2: Postgres in compose, dependency pins, env files

**Files:** Modify `compose.yaml`, `.gitignore`, `apps/web/package.json`, `pnpm-lock.yaml`. Create `apps/web/.env.example`, `apps/web/src/test/compose-db.test.ts`.

- [ ] **Step 1: Failing test** `compose-db.test.ts`: parses `compose.yaml`; `db` uses an exact `postgres:17.x-alpine` tag, has a `pg_isready` healthcheck, publishes no ports; `dev` and `web` `depends_on.db.condition == service_healthy`; `.gitignore` ignores `.env` and does not ignore `apps/web/.env.example`; `.env.example` lists every variable in spec §10 with an empty or `dummy` value; the existing exact-pin test still passes.
- [ ] **Step 2: Fail.**
- [ ] **Step 3:** Check registry dates from the container (`./dev pnpm view <pkg> time --json`) and pin the newest release at least 14 days old of `drizzle-orm`, `drizzle-kit`, `pg`, `@types/pg`, `arctic`, `@node-rs/argon2`, `@anthropic-ai/sdk`, `server-only`, `fast-check`; record the table in this plan's appendix. Add the `db` service (`POSTGRES_PASSWORD=sd-dev-only` is a local throwaway value, documented as such), volume `db-data`, and on `dev`: `DATABASE_URL=postgres://sd:sd-dev-only@db:5432/sd`, `SD_TEST_DATABASE_ADMIN_URL=postgres://sd:sd-dev-only@db:5432/postgres`.
- [ ] **Step 4: Pass**, and `./dev pnpm install` succeeds.
- [ ] **Step 5: Commit** `build(account): Postgres 17 in compose, pinned server dependencies, .env.example`

### Task 3: Schema, first migration, migrate script, test-database harness

**Files:** Create `apps/web/drizzle.config.ts`, `src/server/db/{schema.ts,client.ts}`, `src/server/db/migrations/0000_init.sql`, `scripts/db-migrate.mjs`, `src/server/db/test-db.ts`, `src/server/db/schema.test.ts`. Modify `vitest.config.ts` (project `server-db`), `apps/web/package.json` (scripts), `.github/workflows/web.yml` (migrate step).

- [ ] **Step 1: Failing tests:** migrating an empty database creates every table of spec §4 with the listed keys, uniques and cascades (query `information_schema`); `drizzle-kit generate` against the migrated database produces no new migration (drift check); migrating twice is a no-op; `createTestDb()` gives an isolated database per file and drops it in `afterAll`.
- [ ] **Step 2: Fail.**
- [ ] **Step 3: Implement** the schema, generate `0000_init.sql`, review it by hand (citext extension, `seq` bigserial columns, indexes on `(user_id, seq)`), write the migrate script (uses an advisory lock so two instances never migrate at once).
- [ ] **Step 4: Pass.**
- [ ] **Step 5: Commit** `feat(server): database schema, first migration and isolated test databases`

### Task 4: Server foundations: config, route helper, CSRF, logging

**Files:** Create `src/server/{config.ts,http.ts,csrf.ts,log.ts}` with tests. Modify `eslint.config.mjs`.

**Interfaces:** `loadConfig(env)` → typed config with `features: { accounts, google, github, local, tutor, testAuth, fakeTutor }`; `route({ method, body?: ZodSchema, maxBytes, auth: "required"|"optional"|"none" }, handler)` returning a Next route handler that applies feature gating, Origin check, content type, size limit, zod, session lookup, `Cache-Control: no-store`, error envelope `{ error: { code } }`, request id and one log line.

- [ ] **Step 1: Failing tests:** config fails fast on `DATABASE_URL` without `SD_PUBLIC_ORIGIN`/`SD_COOKIE_SECRET`; refuses `SD_AUTH_TEST_PROVIDER` or `SD_TUTOR_PROVIDER=fake` with `NODE_ENV=production`; optional features switch off when unset. `route`: POST without `Origin` → 403 `csrf.origin`; wrong origin → 403; `text/plain` → 415; body over limit → 413 (measured on the stream, not on `Content-Length` alone); unknown key → 400 `request.invalid`; accounts off → 404 `feature.off`. Logger redacts `cookie`, `authorization`, `password`, `question`, `token` keys. Lint: a client file importing `@/server/*` fails the rule test.
- [ ] **Step 2–4:** fail, implement, pass.
- [ ] **Step 5: Commit** `feat(server): config, route helper with CSRF and size limits, redacting logger`

### Task 5: Rate limiter

**Files:** `src/server/rate-limit.ts`, `rate-limit.test.ts` (server-db).

- [ ] **Step 1: Failing tests:** `hit(key, limit, windowSec)` allows `limit` then denies with `retryAfter`; a new window resets; 50 concurrent hits on one key allow exactly `limit` (atomic `INSERT … ON CONFLICT DO UPDATE … RETURNING`); `purgeExpired()` removes old rows.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(server): Postgres fixed-window rate limiter`

### Task 6: Egress allowlist and secret scanning

**Files:** `src/server/egress.ts`, `src/server/egress.test.ts`, `.github/workflows/secrets.yml`.

- [ ] **Step 1: Failing tests:** scan every non-test file under `apps/web/src` and `apps/web/app` for `https?://host`: hosts in client code → only none (relative URLs); hosts in `src/server` → only the allowlist (`api.anthropic.com`, Google and GitHub OAuth/user-info hosts); `egress.ts` exports `assertAllowed(url)` that throws for others. Workflow test (yaml parse): gitleaks image pinned by exact version, runs on push and pull_request, `permissions: contents: read`.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `ci: server egress allowlist and gitleaks secret scan`

## Phase 2: Accounts

### Task 7: Sessions

**Files:** `src/server/auth/session.ts`, `cookies.ts`, tests (unit + server-db).

- [ ] **Step 1: Failing tests:** `createSession(userId)` stores only the hash; `getSession(token)` returns null for expired, absolute-expired or unknown tokens; sliding refresh at most once per day; `revoke`, `revokeAll`; cookie helper emits `__Host-sd_session; HttpOnly; Secure; SameSite=Lax; Path=/` for https origins and `sd_session; HttpOnly; SameSite=Lax; Path=/` for http dev; HMAC-signed short cookie round-trips and rejects tampering and age > 10 min.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(auth): hashed opaque sessions and cookie helpers`

### Task 8: OAuth with Google and GitHub

**Files:** `src/server/auth/oauth.ts`, `app/api/auth/[provider]/{start,callback}/route.ts`, tests with a fake provider (injected `fetch` against recorded-shape JSON written by us; no real calls).

- [ ] **Step 1: Failing tests:** start redirects to the provider with `state`, PKCE `S256` challenge (and `nonce` for Google) and sets the signed cookie; callback rejects missing or mismatched state, expired cookie, nonce mismatch, unknown provider, disabled provider; success upserts `identities(provider, subject)`, creates the user with a generated handle on first sign-in, rotates the session, clears the OAuth cookie, redirects to the `returnTo` path only if it is a same-origin relative path (open-redirect test); the same subject signs into the same user; the same email from another provider makes a separate user (R6).
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(auth): Google and GitHub sign-in with PKCE, state and nonce`

### Task 9: Local accounts (feature-flagged)

**Files:** `src/server/auth/local.ts`, `app/api/auth/local/{sign-up,sign-in}/route.ts`, tests. Modify `next.config.ts` (`serverExternalPackages`).

- [ ] **Step 1: Failing tests:** off without `SD_LOCAL_ACCOUNTS` (404); sign-up requires a valid invite when codes are set (compare hashed); username rules; password 12–128 chars; argon2id hash stored; sign-in success sets a session; wrong password and unknown user give the same `auth.failed` and similar timing (dummy hash verify); 5 failures per 15 min per username and per IP → 429.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(auth): optional local accounts with argon2id and throttling`

### Task 10: Test sign-in provider

**Files:** `app/api/auth/test/sign-in/route.ts`, test.

- [ ] **Step 1: Failing tests:** 404 unless `SD_AUTH_TEST_PROVIDER=1`; config refuses it in production (Task 4); `POST { handle }` creates or reuses a user and signs in.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `test(auth): test-only sign-in provider for e2e`

### Task 11: `/api/me`: profile, sign-out, export, delete, identities

**Files:** `app/api/me/**`, `app/api/auth/sign-out*/route.ts`, `src/server/db/repos/users.ts`, tests.

- [ ] **Step 1: Failing tests:** GET returns `{ id, displayName, handle, locale, leaderboardOptIn, identities[], tutorUsageToday, features }`; PATCH validates handle (unique, charset, reserved words) and display name; sign-out revokes the current session, sign-out-all revokes every session; export returns every table's rows for this user only; DELETE requires `{ confirmHandle }` equal to the handle, cascades everything, clears the cookie; linking an identity while signed in, unlinking refused when it is the last sign-in method. IDOR: none of these accept a user id.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(account): profile, sign-out, export and account deletion endpoints`

### Task 12: Sign-in page and account menu

**Files:** `app/[locale]/(shell)/account/sign-in/page.tsx`, `src/features/account/ui/{AccountMenu,SignInOptions,useMe}.tsx`, tests. Modify `TopBar.tsx` (one slot), `command-registry.tsx` (append), catalogs (`account.*`).

- [ ] **Step 1: Failing tests:** with accounts off the menu renders nothing; signed out it shows "Sign in"; the sign-in page lists only enabled methods as links to `/api/auth/<p>/start?returnTo=…`; signed in, the menu shows initials, display name, tutor usage today, sync state slot, Profile, Settings, Sign out; keyboard and axe (component test with jest-axe-equivalent via Playwright later); catalog completeness passes for new keys.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(account): sign-in page and account menu in the top bar`

## Phase 3: Sync

### Task 13: Progress sync endpoint

**Files:** `app/api/sync/progress/route.ts`, `src/server/sync/progress.ts`, tests (server-db).

- [ ] **Step 1: Failing tests:** stores events with dedup on `(user_id, id)`; rejects unknown `type` and payloads over 4 KB; returns events with `seq > since` in order, at most 500, `more` flag; another user's events never appear; 2 MB body limit; 60 requests/min/user.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(sync): idempotent progress event sync`

### Task 14: Design sync endpoint

**Files:** `app/api/sync/designs/route.ts`, `src/server/sync/designs.ts`, tests.

- [ ] **Step 1: Failing tests:** new design accepted at revision 1; matching `baseRevision` → `revision+1`; mismatch → `conflict` with the server copy, server row unchanged; delete over a newer edit → conflict, edit kept; tombstones returned on pull; design failing `validateDesign` or over 512 KB → per-item `design.invalid`; the 5 001st live design → `design.quota`; two concurrent writes with the same base: exactly one wins (row lock); tombstone purge after 90 days.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(sync): design sync with revisions, conflicts and tombstones`

### Task 15: Client sync engine

**Files:** `src/features/account/sync/{account-db.ts,diff.ts,engine.ts,leader.ts}`, tests (fake-indexeddb, fake fetch).

- [ ] **Step 1: Failing tests:** `diff(localDesigns, syncedMeta)` finds new, changed, deleted; push then pull updates `sd-account` metadata; a `conflict` answer creates a local copy named with `account.sync.conflictSuffix` and stores the server version under the original id; a remote tombstone deletes a clean local design and re-uploads a dirty one as new; backoff doubles to 10 min and resets on success; only the Web Locks leader syncs (two engines, one lock); triggers: start, interval while visible, `online`, 2 s after a change signal.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(sync): local-first sync engine with snapshot diff and conflict copies`

### Task 16: Sign-in merge and sign-out choices

**Files:** `src/features/account/sync/{merge.ts,signout.ts}`, `ui/{MergeNotice,ForeignDataDialog,SignOutDialog}.tsx`, tests.

- [ ] **Step 1: Failing tests:** first sync after sign-in uploads all local events and designs and shows counts once; `sd-account.meta.userId` of another user → dialog; "keep separate" moves data aside under a namespaced key and starts empty, nothing deleted; "sign out and remove" does a final sync then clears designs, progress and `sd-account`; plain sign-out keeps them.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(account): merge local data on sign-in, keep-or-clear on sign-out`

### Task 17: (deleted by the contracts amendment)

The local store is sp4's. Its sync is Task 15's `syncProgress`; wiring is INT-C-11.

### Task 18: Sync indicator and sync e2e

**Files:** `ui/SyncIndicator.tsx`, `apps/web/e2e/account-sync.spec.ts`.

- [ ] **Step 1: Failing e2e:** context A signed out saves a design (through the Lab UI, already merged) and records a lesson event (through the store in a test page under `app/[locale]/(shell)/account/_e2e` only built with `NEXT_PUBLIC_E2E=1`); signs in with the test provider; summary notice shows; context B signs in as the same user and sees the design in the Designs tab; both edit it offline, reconnect, and a conflict copy exists in both. Indicator states: synced, syncing, offline, error (with retry).
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `test(sync): two-browser sync journey and the sync indicator`

## Phase 4: Attempts and leaderboard

### Task 19: Engine pool on the server

**Files:** `src/server/engine/{pool.ts,worker.ts}`, tests.

- [ ] **Step 1: Failing tests:** `run(input)` returns the same `SimResult` JSON as `@sd/sim/node` in-process for every file in `fixtures/golden` (byte-equal); a run over 2 s is terminated and the worker replaced (use a test hook that loops); queue over 100 → `engine.busy`; `engineVersion()` exposed.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(server): worker-thread engine pool with timeouts`

### Task 20: Attempt verification against the `ChallengeRules` contract

**Files:** `src/server/attempts/verify.ts`, `src/server/attempts/fake-rules.ts` (test-only), tests.

**Interfaces:** `verifyAttempt(rules: ChallengeRules, pool, submission)` → `AttemptRecord`. `ChallengeRules` = `{ get(challengeId) → { challenge, contentHash } | null, buildChallengeInput, challengeGoals }` (spec §13.2). The fake builds input from a fixture challenge written for this test.

- [ ] **Step 1: Failing tests:** honest passing design → `verified`, verdict equals the claimed one; any `calibration` or per-node override → `attempt.overrides`; a locked node removed or edited → `attempt.locked`; limits exceeded → `attempt.limits`; wrong content hash or engine version → `attempt.stale`; a client-claimed pass for a failing design → stored `verified.passed = false` and `attempt.mismatch` logged; the server uses the challenge's seed and duration even if the design file carries others.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(attempts): server re-verification of challenge attempts`

### Task 21: Attempts API and history

**Files:** `app/api/attempts/route.ts`, `src/server/db/repos/attempts.ts`, `src/features/account/attempts/service.ts` (implements `AttemptService` with an offline queue), tests.

- [ ] **Step 1: Failing tests:** POST verifies and stores (idempotent by id); 10/min and 300/day per user; GET history filtered by challenge and mode, newest first, own rows only; the client service queues while signed out or offline and flushes on sync; `challenge.attempted`/`challenge.passed` events are recorded from the **verified** result.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(attempts): attempt submission, history and offline queue`

### Task 22: Leaderboard data

**Files:** `src/server/leaderboard/{update.ts,query.ts}`, `app/api/leaderboard/route.ts`, tests.

- [ ] **Step 1: Failing tests:** a verified pass updates `leaderboard_best` only when cheaper (tie on p95, then earlier); per challenge+mode query returns opted-in users only, ranked, paged 50, with the caller's own rank even if outside the page; global board sums best stars per challenge+mode across published challenges; opting out hides rows at once; stale rows excluded.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(leaderboard): verified best results, per-challenge and global boards`

### Task 23: Re-verify job and admin script

**Files:** `scripts/leaderboard-reverify.mjs`, `scripts/admin.mjs`, `src/server/leaderboard/reverify.ts`, tests.

- [ ] **Step 1: Failing tests:** with a changed engine version or content hash, every affected best attempt is re-run; failures marked `stale` with the reason; unchanged versions do nothing; admin commands `hide-entry`, `reset-password`, `purge` work and log.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(leaderboard): re-verification after engine or content changes, admin script`

### Task 24: Leaderboard page

**Files:** `app/[locale]/(shell)/leaderboard/page.tsx` (replace placeholder), `src/features/account/ui/leaderboard/*`, tests, e2e `account-leaderboard.spec.ts`.

- [ ] **Step 1: Failing tests:** challenge and mode pickers, ranked table (handle, cost, p95, date), "you" row highlighted, global tab; signed out: public boards plus "Your best on this browser" from local progress; opt-in toggle inline when signed in and not opted in; e2e: two test users submit attempts via the API with a fixture challenge served by the fake rules (test build only), the cheaper ranks first; axe clean.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(leaderboard): leaderboard page with local bests when signed out`

## Phase 5: Profile

### Task 25: Overview, learning and activity

**Files:** `app/[locale]/(shell)/account/{page,learning/page,activity/page}.tsx`, `ui/profile/*`, tests.

**Interfaces:** consumes `ProgressSnapshot` and a `CurriculumView` prop shape (`{ levels, lessons, challenges }`) built from the curriculum the app already loads; no sub-project 4/5 component is imported.

- [ ] **Step 1: Failing tests:** continue card uses `lastActivity`; counts; curriculum score 0–100 from passed levels; learning list paged 20 with status; activity list translates each event type; all work signed out from local data.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(profile): overview, learning list and activity feed`

### Task 26: Skills map, designs and settings

**Files:** `app/[locale]/(shell)/account/{skills,designs,settings}/page.tsx`, `ui/profile/*`, tests.

- [ ] **Step 1: Failing tests:** skills grouped by topic, applied/tried/not tried from snapshot + curriculum concepts; designs list with sync state and "open in Lab" link; settings edit name, handle, opt-in, identities, sign out everywhere, export download, delete with typed confirmation; tutor privacy sentence present.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(profile): skills map, designs and settings`

## Phase 6: AI tutor

### Task 27: Tutor model interface, status and disabled mode

**Files:** `src/server/tutor/{model.ts,anthropic.ts,fake.ts,pricing.ts}`, `app/api/tutor/status/route.ts`, tests.

**Interfaces:** `TutorModel.stream({ system, cacheablePrefix, messages, maxTokens, effort, schema? }) → AsyncIterable<TutorChunk>` ending with `{ usage, stopReason }`. The Anthropic implementation uses `client.messages.stream(...)` with model from config, `output_config.effort`, `fallbacks: "default"` and beta `server-side-fallback-2026-07-01` on the beta messages endpoint, `cache_control` on the stable prefix, `output_config.format` for chaos; typed SDK errors mapped to `tutor.rate-limited`, `tutor.unavailable`, `tutor.bad-request`.

- [ ] **Step 1: Failing tests:** no key → status `{ enabled:false, reason:"not-configured" }` and the factory never imports or constructs the SDK client (spy); fake provider streams canned text; pricing has an entry for the configured model; the request builder (pure) produces the expected params snapshot for each mode (model id, effort, max_tokens, fallbacks, no sampling params); `stop_reason: "refusal"` maps to `tutor.refused`.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(tutor): model interface, Anthropic and fake providers, status endpoint`

### Task 28: Budget and per-user limits

**Files:** `src/server/tutor/budget.ts`, tests (server-db).

- [ ] **Step 1: Failing tests:** reserve fails when `spent + reserved + r > cap`; 100 concurrent reservations never exceed the cap; settle replaces the reservation with actual cost (cached input priced as cache reads); a failed call releases the reservation; month rollover creates a new row with the configured cap; hourly and daily per-user limits; `tutor_usage` increments.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(tutor): atomic monthly budget and per-user limits`

### Task 29: Context and prompt builder

**Files:** `src/server/tutor/{prompt.ts,context.ts,summary.ts,injection-cases.json}`, `src/server/tutor/fake-content.ts` (test-only), tests.

**Interfaces:** `buildTutorRequest({ mode, locale, content: TutorContentSource, progress, design?, runSummary?, question?, history? })`. `summarizeRun(result, verdict)` → compact text.

- [ ] **Step 1: Failing tests:** system prompt is constant per mode and locale (cache-stable: byte-equal across calls); lesson/challenge text comes from the content source by id, hints only up to the revealed level, reference and naive designs never present (assert on a fake challenge that has them); design included only when `includeDesign` or mode is `explain`/`chaos`; node labels quoted inside the data block; every injection case stays inside the data block and the system text is unchanged; size limits enforced with `tutor.too-long`.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(tutor): context builder with solution and hint guards`

### Task 30: Chat route (SSE)

**Files:** `app/api/tutor/chat/route.ts`, tests.

- [ ] **Step 1: Failing tests:** signed out → 401 `tutor.sign-in`; disabled → 404 `feature.off`; limit hit → 429 with `retryAfter`; cap reached → 503 `tutor.resting` with the reset date; `explain` re-runs the design through the engine pool and never reads a client result field (schema has none); response is `text/event-stream` with `delta`, `done` (usage-free), `error` events; client abort cancels the upstream stream and settles the budget with what was used.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(tutor): streaming chat route with limits and budget`

### Task 31: Chaos pick route

**Files:** `app/api/tutor/chaos/route.ts`, `src/server/tutor/chaos.ts`, tests.

- [ ] **Step 1: Failing tests:** model output (fake) validated: unknown kinds, kinds disabled in `capabilities()`, targets not in the design, times outside the run are dropped; zero valid faults → `tutor.chaos-empty`; at most 4 faults; reasons trimmed to 200 chars.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(tutor): AI-chosen chaos faults validated against the engine`

### Task 32: Tutor panel and button

**Files:** `src/features/tutor/{TutorButton,TutorPanel,stream-client,SafeMarkdown}.tsx`, tests, e2e `tutor.spec.ts` (fake provider, on a test-only page under `account/_e2e`).

- [ ] **Step 1: Failing tests:** `SafeMarkdown` renders paragraphs, lists, bold, code; drops HTML, images, external links, `javascript:` URLs (hostile corpus); stream client parses SSE across chunk boundaries and handles abort; button disabled with reason when off or signed out; "Let the tutor see my design" toggle off by default in `ask`; limits and usage shown; e2e: ask, see streamed answer, stop button, error state; axe. No sub-project 3/4/5 page is changed (INT-6-5…7).
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `feat(tutor): tutor panel, safe rendering and streaming client`

## Phase 7: Hardening and delivery

### Task 33: Security pass and the no-backend regression job

**Files:** `src/server/security.test.ts`, `e2e/no-backend.spec.ts`, modify `csp.test.ts`, `.github/workflows/web.yml`.

- [ ] **Step 1: Failing tests:** table-driven over every route: unauthenticated access, cross-user access (IDOR) for designs, events, attempts, me; CSRF origin; size limits; `no-store`; security headers present on `/api/**`; HSTS only on https origins; CSP has no third-party host. `no-backend.spec.ts` runs the existing journeys with no `DATABASE_URL` and no key and asserts no account UI and no request to `/api/**` except `/api/tutor/status`. CI gains a job running it.
- [ ] **Step 2–4.** Then run the `ecc:security-review` skill on the branch diff and fix blocking findings.
- [ ] **Step 5: Commit** `test(security): route-wide access, CSRF and header checks; no-backend regression job`

### Task 34: Production image and deployment guide

**Files:** modify `Dockerfile` (new final stage `web-prod`: build, `next start`, non-root user, no dev tools), create `docs/deploy.md`, `src/test/prod-image.test.ts`.

- [ ] **Step 1: Failing test:** the stage exists, runs as non-root, sets `NODE_ENV=production`, copies no `.env`; guide lists env vars from `.env.example` (test compares), deploy order (migrate, start, reverify), backups, OAuth redirect URIs, how to rotate secrets.
- [ ] **Step 2–4.**
- [ ] **Step 5: Commit** `build: production web image and deployment guide`

### Task 35: E2E completion, visual baselines, docs and delivery table

**Files:** `e2e/account*.spec.ts`, `e2e/__screenshots__/**` (account pages, tutor panel, both themes, per architecture), `README.md`, `docs/feature-parity.md`.

- [ ] **Step 1:** Fill gaps in the e2e list of spec §12 (delete account, sign out and clear, tutor disabled), update baselines on purpose, write the README section and the "Sub-project 6 delivery" table (every row of spec §14 with its task or deferral reason, plus the INT ids that complete it).
- [ ] **Step 2:** Full gate: `./dev pnpm test` and `./dev pnpm test:web`, gitleaks clean.
- [ ] **Step 3: Commit** `docs: sub-project 6 delivery map, README section; e2e and visual baselines complete`

## Integration tasks (not executed in this branch)

Superseded by the integration plan `docs/superpowers/plans/2026-12-23-integration.md` (INT-C-11 progress sync, INT-C-12 attempts, INT-C-13 real challenge rules and the leaderboard, INT-C-14 re-verification triggers, INT-C-15 profile, INT-C-16 Lab designs badge, INT-C-17 tutor content and learner state, INT-C-18 tutor in the Lab, INT-C-19 tutor in the challenge workspace and AI chaos, INT-C-20 explanations of 1b codes).

## Appendix: pinned server dependency versions

Checked from the dev container on 2026-12-23 (`pnpm view <pkg> time --json`): the newest release published before 2026-12-09.

| Package | Version | Published | Note |
|---|---|---|---|
| drizzle-orm | 0.45.4 | 2026-10-08 | |
| drizzle-kit | 0.31.11 | 2026-09-21 | dev |
| pg | 8.23.1 | 2026-09-30 | |
| @types/pg | 8.23.1 | 2026-08-17 | dev |
| arctic | 3.7.0 | 2025-05-21 | |
| @node-rs/argon2 | 2.2.2 | 2026-10-06 | prebuilt binaries, no install script |
| @anthropic-ai/sdk | 1.18.0 | 2026-12-07 | 1.25.0 is too new |
| server-only | 0.0.1 | 2022-09-03 | |
| fast-check | 4.11.0 | 2026-11-21 | dev; 5.x is too new |
| postgres image | 17.12-alpine | — | compose `db` |

Deviation from spec §10 (Task 2): compose sets `SD_TEST_DATABASE_ADMIN_URL` and `SD_DEV_DATABASE_URL` on `dev`, not `DATABASE_URL`, so every existing command and e2e keeps running with accounts off (R9); commands that need accounts set `DATABASE_URL` explicitly.
