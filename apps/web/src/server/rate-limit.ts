import "server-only";
import { lt, sql } from "drizzle-orm";
import type { Db } from "./db/client";
import { rateLimits } from "./db/schema";
import { ApiError } from "./http";

/**
 * Fixed-window rate limits in Postgres (plan R2: no Redis). One upsert per hit, so concurrent
 * requests on several app instances never let more than `limit` through in a window.
 */

export interface Hit {
  allowed: boolean;
  remaining: number;
  /** Seconds until the window resets. */
  retryAfter: number;
}

export async function hit(db: Db, key: string, limit: number, windowSec: number, now: Date = new Date()): Promise<Hit> {
  const windowMs = windowSec * 1000;
  const start = new Date(Math.floor(now.getTime() / windowMs) * windowMs);
  const res = await db.execute<{ count: number; window_start: Date }>(sql`
    insert into ${rateLimits} (key, window_start, count) values (${key}, ${start}, 1)
    on conflict (key) do update set
      count = case when ${rateLimits.windowStart} >= excluded.window_start then ${rateLimits.count} + 1 else 1 end,
      window_start = greatest(${rateLimits.windowStart}, excluded.window_start)
    returning count, window_start`);
  const row = res.rows[0]!;
  const count = Number(row.count);
  const resetAt = new Date(row.window_start).getTime() + windowMs;
  return { allowed: count <= limit, remaining: Math.max(0, limit - count), retryAfter: Math.max(0, Math.ceil((resetAt - now.getTime()) / 1000)) };
}

/** Throws 429 `rate.limited` with `retryAfter` when the key is over its limit. */
export async function enforce(db: Db, key: string, limit: number, windowSec: number, now: Date = new Date()): Promise<void> {
  const h = await hit(db, key, limit, windowSec, now);
  if (!h.allowed) throw new ApiError(429, "rate.limited", { retryAfter: h.retryAfter });
}

/** Deletes windows that ended more than a day ago. */
export async function purgeExpired(db: Db, now: Date = new Date()): Promise<void> {
  await db.delete(rateLimits).where(lt(rateLimits.windowStart, new Date(now.getTime() - 86_400_000)));
}
