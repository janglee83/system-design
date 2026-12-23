// Database schema (spec §4, amended by cross-contracts §3.5). Migrations are generated from this
// file by drizzle-kit and committed as SQL (src/server/db/migrations).
import { sql } from "drizzle-orm";
import {
  bigint,
  bigserial,
  boolean,
  check,
  date,
  doublePrecision,
  index,
  integer,
  jsonb,
  pgTable,
  primaryKey,
  smallint,
  text,
  timestamp,
  uniqueIndex,
  uuid,
} from "drizzle-orm/pg-core";

const now = (name: string) => timestamp(name, { withTimezone: true }).notNull().defaultNow();
/** Client clock in ms since epoch (merging never depends on it; it is a display and tie-break hint). */
const clientMs = (name: string) => bigint(name, { mode: "number" }).notNull();

export const users = pgTable(
  "users",
  {
    id: uuid().primaryKey().defaultRandom(),
    displayName: text("display_name").notNull(),
    handle: text().notNull(),
    locale: text().notNull().default("vi"),
    role: text().notNull().default("member"),
    leaderboardOptIn: boolean("leaderboard_opt_in").notNull().default(false),
    createdAt: now("created_at"),
  },
  (t) => [
    uniqueIndex("users_handle_lower").on(sql`lower(${t.handle})`),
    check("users_role", sql`${t.role} in ('member', 'admin')`),
    check("users_locale", sql`${t.locale} in ('vi', 'en')`),
    check("users_handle_shape", sql`${t.handle} ~ '^[A-Za-z0-9-]{3,24}$'`),
    check("users_display_name_len", sql`char_length(${t.displayName}) between 1 and 60`),
  ],
);

const owner = () =>
  uuid("user_id")
    .notNull()
    .references(() => users.id, { onDelete: "cascade" });

export const identities = pgTable(
  "identities",
  {
    userId: owner(),
    provider: text().notNull(),
    subject: text().notNull(),
    createdAt: now("created_at"),
  },
  (t) => [primaryKey({ columns: [t.provider, t.subject] }), index("identities_user").on(t.userId), check("identities_provider", sql`${t.provider} in ('google', 'github', 'test')`)],
);

export const localCredentials = pgTable(
  "local_credentials",
  {
    userId: owner().primaryKey(),
    username: text().notNull(),
    passwordHash: text("password_hash").notNull(),
    updatedAt: now("updated_at"),
  },
  (t) => [uniqueIndex("local_credentials_username_lower").on(sql`lower(${t.username})`)],
);

export const sessions = pgTable(
  "sessions",
  {
    /** SHA-256 of the cookie token, hex. The token itself is never stored. */
    tokenHash: text("token_hash").primaryKey(),
    userId: owner(),
    createdAt: now("created_at"),
    expiresAt: timestamp("expires_at", { withTimezone: true }).notNull(),
    absoluteExpiresAt: timestamp("absolute_expires_at", { withTimezone: true }).notNull(),
    lastSeenAt: now("last_seen_at"),
  },
  (t) => [index("sessions_user").on(t.userId), index("sessions_expires").on(t.expiresAt)],
);

export const progressEvents = pgTable(
  "progress_events",
  {
    id: uuid().notNull(),
    userId: owner(),
    /** `change.type` */
    type: text().notNull(),
    /** The record id: lessonId, challengeId, levelId, or the lesson id of a lastLesson change. */
    subjectId: text("subject_id").notNull(),
    cause: text().notNull(),
    /** The whole ProgressEvent, at most 4096 bytes of UTF-8 JSON (checked before insert). */
    payload: jsonb().notNull(),
    occurredAt: clientMs("occurred_at"),
    receivedAt: now("received_at"),
    seq: bigserial({ mode: "number" }).notNull(),
  },
  (t) => [
    primaryKey({ columns: [t.userId, t.id] }),
    uniqueIndex("progress_events_user_seq").on(t.userId, t.seq),
    check("progress_events_type", sql`${t.type} in ('lesson', 'challenge', 'levelReview', 'lastLesson')`),
  ],
);

export const designs = pgTable(
  "designs",
  {
    id: uuid().notNull(),
    userId: owner(),
    name: text().notNull(),
    /** Null for a tombstone. */
    design: jsonb(),
    formatVersion: integer("format_version").notNull(),
    createdAt: clientMs("created_at"),
    updatedAt: clientMs("updated_at"),
    revision: integer().notNull().default(1),
    deleted: boolean().notNull().default(false),
    deletedAt: timestamp("deleted_at", { withTimezone: true }),
    seq: bigserial({ mode: "number" }).notNull(),
  },
  (t) => [
    primaryKey({ columns: [t.userId, t.id] }),
    uniqueIndex("designs_user_seq").on(t.userId, t.seq),
    check("designs_tombstone", sql`(${t.deleted} and ${t.design} is null) or (not ${t.deleted} and ${t.design} is not null)`),
  ],
);

export const attempts = pgTable(
  "attempts",
  {
    /** The sub-project 5 attempt id (`<createdAt base36>-<8 hex>`). */
    id: text().notNull(),
    userId: owner(),
    challengeId: text("challenge_id").notNull(),
    modeId: text("mode_id").notNull(),
    graph: jsonb().notNull(),
    contentHash: text("content_hash").notNull(),
    engineVersion: text("engine_version").notNull(),
    hintsUsed: integer("hints_used").notNull(),
    claimed: jsonb().notNull(),
    /** The server's verdict, grade, cost and p95; null when rejected before running. */
    verified: jsonb(),
    status: text().notNull(),
    rejectCode: text("reject_code"),
    claimMatched: boolean("claim_matched"),
    passed: boolean().notNull().default(false),
    score: integer(),
    stars: smallint(),
    costPerMonth: doublePrecision("cost_per_month"),
    p95: doublePrecision(),
    createdAt: clientMs("created_at"),
    receivedAt: now("received_at"),
    seq: bigserial({ mode: "number" }).notNull(),
  },
  (t) => [
    primaryKey({ columns: [t.userId, t.id] }),
    index("attempts_user_challenge").on(t.userId, t.challengeId, t.modeId, t.receivedAt),
    check("attempts_status", sql`${t.status} in ('verified', 'rejected', 'stale')`),
  ],
);

export const leaderboardBest = pgTable(
  "leaderboard_best",
  {
    userId: owner(),
    challengeId: text("challenge_id").notNull(),
    modeId: text("mode_id").notNull(),
    attemptId: text("attempt_id").notNull(),
    costPerMonth: doublePrecision("cost_per_month").notNull(),
    p95: doublePrecision().notNull(),
    stars: smallint().notNull(),
    achievedAt: timestamp("achieved_at", { withTimezone: true }).notNull(),
    engineVersion: text("engine_version").notNull(),
    contentHash: text("content_hash").notNull(),
    stale: boolean().notNull().default(false),
  },
  (t) => [
    primaryKey({ columns: [t.userId, t.challengeId, t.modeId] }),
    index("leaderboard_best_rank").on(t.challengeId, t.modeId, t.costPerMonth, t.p95, t.achievedAt),
  ],
);

export const tutorUsage = pgTable(
  "tutor_usage",
  {
    userId: owner(),
    day: date({ mode: "string" }).notNull(),
    requests: integer().notNull().default(0),
    inputTokens: bigint("input_tokens", { mode: "number" }).notNull().default(0),
    cachedInputTokens: bigint("cached_input_tokens", { mode: "number" }).notNull().default(0),
    outputTokens: bigint("output_tokens", { mode: "number" }).notNull().default(0),
    costMicroUsd: bigint("cost_micro_usd", { mode: "number" }).notNull().default(0),
  },
  (t) => [primaryKey({ columns: [t.userId, t.day] })],
);

export const tutorBudget = pgTable(
  "tutor_budget",
  {
    /** `YYYY-MM`, UTC. */
    month: text().primaryKey(),
    capMicroUsd: bigint("cap_micro_usd", { mode: "number" }).notNull(),
    spentMicroUsd: bigint("spent_micro_usd", { mode: "number" }).notNull().default(0),
    reservedMicroUsd: bigint("reserved_micro_usd", { mode: "number" }).notNull().default(0),
  },
  (t) => [check("tutor_budget_nonneg", sql`${t.spentMicroUsd} >= 0 and ${t.reservedMicroUsd} >= 0`)],
);

export const rateLimits = pgTable(
  "rate_limits",
  {
    key: text().primaryKey(),
    windowStart: timestamp("window_start", { withTimezone: true }).notNull(),
    count: integer().notNull(),
  },
  (t) => [index("rate_limits_window").on(t.windowStart)],
);
