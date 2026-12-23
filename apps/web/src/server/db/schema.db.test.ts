import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import pg from "pg";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { appRoot } from "@/test/paths";
import { migrateDatabase } from "../../../scripts/db-migrate.mjs";
import { createTestDb, type TestDb } from "./test-db";

let db: TestDb;
beforeAll(async () => {
  db = await createTestDb();
});
afterAll(async () => {
  await db.drop();
});

const q = async <T extends pg.QueryResultRow>(sql: string, params: unknown[] = []) => (await db.pool.query<T>(sql, params)).rows;

describe("schema", () => {
  const TABLES = [
    "users", "identities", "local_credentials", "sessions", "progress_events", "designs", "attempts",
    "leaderboard_best", "tutor_usage", "tutor_budget", "rate_limits",
  ];

  it("creates every table of spec §4", async () => {
    const rows = await q<{ table_name: string }>("select table_name from information_schema.tables where table_schema = 'public'");
    const names = rows.map((r) => r.table_name);
    for (const t of TABLES) expect(names, t).toContain(t);
  });

  it("stores the progress event cause, type, subject and payload (cross-contracts §3.5)", async () => {
    const cols = await q<{ column_name: string; is_nullable: string }>(
      "select column_name, is_nullable from information_schema.columns where table_name = 'progress_events'",
    );
    const byName = Object.fromEntries(cols.map((c) => [c.column_name, c.is_nullable]));
    for (const c of ["id", "user_id", "type", "subject_id", "cause", "payload", "occurred_at", "received_at", "seq"]) expect(byName[c], c).toBe("NO");
  });

  it("cascades user deletion to every user-owned table", async () => {
    const rows = await q<{ table_name: string; delete_rule: string }>(`
      select tc.table_name, rc.delete_rule from information_schema.table_constraints tc
      join information_schema.referential_constraints rc on rc.constraint_name = tc.constraint_name
      where tc.constraint_type = 'FOREIGN KEY'`);
    const owned = ["identities", "local_credentials", "sessions", "progress_events", "designs", "attempts", "leaderboard_best", "tutor_usage"];
    for (const t of owned) expect(rows.find((r) => r.table_name === t)?.delete_rule, t).toBe("CASCADE");
  });

  it("keeps handles unique without regard to case, and identities unique per provider subject", async () => {
    await q("insert into users (display_name, handle) values ('A', 'learner-aa')");
    await expect(q("insert into users (display_name, handle) values ('B', 'Learner-AA')")).rejects.toThrow(/duplicate|unique/i);
    const [u] = await q<{ id: string }>("select id from users where handle = 'learner-aa'");
    await q("insert into identities (user_id, provider, subject) values ($1, 'github', '42')", [u!.id]);
    await expect(q("insert into identities (user_id, provider, subject) values ($1, 'github', '42')", [u!.id])).rejects.toThrow(/duplicate|unique/i);
  });

  it("rejects values outside the allowed sets", async () => {
    await expect(q("insert into users (display_name, handle, role) values ('C', 'learner-cc', 'root')")).rejects.toThrow(/check/i);
  });
});

describe("migrations", () => {
  it("are a no-op the second time", async () => {
    const before = await q<{ n: string }>("select count(*)::text as n from drizzle.__drizzle_migrations");
    await migrateDatabase(db.url);
    const after = await q<{ n: string }>("select count(*)::text as n from drizzle.__drizzle_migrations");
    expect(after[0]!.n).toBe(before[0]!.n);
  });

  it("match the Drizzle schema (generating again produces nothing new)", () => {
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "drift-"));
    const src = path.join(appRoot, "src/server/db/migrations");
    fs.cpSync(src, tmp, { recursive: true });
    const before = fs.readdirSync(tmp).length;
    execFileSync("pnpm", ["exec", "drizzle-kit", "generate", "--dialect", "postgresql", "--schema", "./src/server/db/schema.ts", "--out", tmp, "--name", "drift"], {
      cwd: appRoot,
      stdio: "pipe",
    });
    expect(fs.readdirSync(tmp).length).toBe(before);
  }, 60_000);
});
