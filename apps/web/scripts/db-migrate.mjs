// Applies the committed SQL migrations (src/server/db/migrations) to DATABASE_URL.
// Usage: DATABASE_URL=... pnpm --filter @sd/web db:migrate
// An advisory lock makes concurrent runs (several app instances, parallel tests) wait, not race.
import path from "node:path";
import { fileURLToPath } from "node:url";
import { drizzle } from "drizzle-orm/node-postgres";
import { migrate } from "drizzle-orm/node-postgres/migrator";
import pg from "pg";

export const MIGRATIONS_DIR = path.join(path.dirname(fileURLToPath(import.meta.url)), "../src/server/db/migrations");
const LOCK_KEY = 6_0001; // sub-project 6, migrations

export async function migrateDatabase(url, folder = MIGRATIONS_DIR) {
  const client = new pg.Client({ connectionString: url });
  await client.connect();
  try {
    await client.query("select pg_advisory_lock($1)", [LOCK_KEY]);
    await migrate(drizzle(client), { migrationsFolder: folder });
  } finally {
    await client.query("select pg_advisory_unlock($1)", [LOCK_KEY]).catch(() => undefined);
    await client.end();
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const url = process.env.DATABASE_URL;
  if (!url) {
    console.error("db:migrate: DATABASE_URL is not set");
    process.exit(1);
  }
  await migrateDatabase(url);
  console.log("db:migrate: up to date");
}
