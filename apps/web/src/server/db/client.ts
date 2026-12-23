import "server-only";
import { drizzle, type NodePgDatabase } from "drizzle-orm/node-postgres";
import pg from "pg";
import { getConfig } from "../config";
import * as schema from "./schema";

export type Db = NodePgDatabase<typeof schema>;

export function createDb(pool: pg.Pool): Db {
  return drizzle(pool, { schema });
}

let shared: Db | null = null;
/** The process-wide database (accounts must be on; callers are behind the route feature gate). */
export function getDb(): Db {
  shared ??= createDb(new pg.Pool({ connectionString: getConfig().databaseUrl(), max: 10, idleTimeoutMillis: 30_000 }));
  return shared;
}
