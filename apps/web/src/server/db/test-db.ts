// Test-only: an isolated, migrated Postgres database per test file (plan ruling R4).
// A template database named after a hash of the migrations is created once and cloned per file,
// so files run in parallel without sharing rows, and a changed migration gets a fresh template.
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import pg from "pg";
import { MIGRATIONS_DIR, migrateDatabase } from "../../../scripts/db-migrate.mjs";

export interface TestDb {
  url: string;
  pool: pg.Pool;
  drop(): Promise<void>;
}

const LOCK_KEY = 6_0002; // sub-project 6, test templates

function adminUrl(): string {
  const url = process.env.SD_TEST_DATABASE_ADMIN_URL;
  // In CI and the dev container compose sets it; a missing value is a setup error, never a skip.
  if (!url) throw new Error("SD_TEST_DATABASE_ADMIN_URL is not set: run the tests through ./dev so the compose `db` service is available");
  return url;
}

function withDb(url: string, name: string): string {
  const u = new URL(url);
  u.pathname = `/${name}`;
  return u.toString();
}

function migrationsHash(): string {
  const h = crypto.createHash("sha256");
  const walk = (dir: string) => {
    for (const f of fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
      const p = path.join(dir, f.name);
      if (f.isDirectory()) walk(p);
      else h.update(f.name).update(fs.readFileSync(p));
    }
  };
  walk(MIGRATIONS_DIR);
  return h.digest("hex").slice(0, 12);
}

async function ensureTemplate(admin: pg.Client, name: string): Promise<void> {
  const exists = await admin.query("select 1 from pg_database where datname = $1", [name]);
  if (exists.rowCount) return;
  await admin.query(`create database "${name}"`);
  try {
    await migrateDatabase(withDb(adminUrl(), name));
  } catch (e) {
    await admin.query(`drop database if exists "${name}"`);
    throw e;
  }
  await admin.query(`alter database "${name}" with is_template true allow_connections false`);
}

export async function createTestDb(): Promise<TestDb> {
  const base = adminUrl();
  const template = `sd_tpl_${migrationsHash()}`;
  const name = `sd_test_${crypto.randomBytes(6).toString("hex")}`;
  const admin = new pg.Client({ connectionString: base });
  await admin.connect();
  try {
    await admin.query("select pg_advisory_lock($1)", [LOCK_KEY]);
    await ensureTemplate(admin, template);
    await admin.query(`create database "${name}" template "${template}"`);
  } finally {
    await admin.query("select pg_advisory_unlock($1)", [LOCK_KEY]).catch(() => undefined);
    await admin.end();
  }
  const url = withDb(base, name);
  const pool = new pg.Pool({ connectionString: url, max: 20 });
  return {
    url,
    pool,
    async drop() {
      await pool.end();
      const c = new pg.Client({ connectionString: base });
      await c.connect();
      try {
        await c.query(`drop database if exists "${name}" with (force)`);
      } finally {
        await c.end();
      }
    },
  };
}
