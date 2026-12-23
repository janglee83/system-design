import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { createDb, type Db } from "./db/client";
import { createTestDb, type TestDb } from "./db/test-db";
import { enforce, hit, purgeExpired } from "./rate-limit";

let t: TestDb;
let db: Db;
beforeAll(async () => {
  t = await createTestDb();
  db = createDb(t.pool);
});
afterAll(async () => {
  await t.drop();
});

const at = (s: number) => new Date(Date.UTC(2026, 11, 23, 0, 0, s));

describe("hit", () => {
  it("allows the limit, then denies with the time to the next window", async () => {
    for (let i = 1; i <= 3; i++) expect((await hit(db, "k1", 3, 60, at(10))).allowed).toBe(true);
    const denied = await hit(db, "k1", 3, 60, at(15));
    expect(denied).toEqual({ allowed: false, remaining: 0, retryAfter: 45 });
  });

  it("starts again in a new window", async () => {
    await hit(db, "k2", 1, 60, at(10));
    expect((await hit(db, "k2", 1, 60, at(20))).allowed).toBe(false);
    expect((await hit(db, "k2", 1, 60, at(61))).allowed).toBe(true);
  });

  it("is atomic under concurrency", async () => {
    const results = await Promise.all(Array.from({ length: 50 }, () => hit(db, "k3", 7, 60, at(5))));
    expect(results.filter((r) => r.allowed)).toHaveLength(7);
  });

  it("enforce throws 429 rate.limited with retryAfter", async () => {
    await enforce(db, "k4", 1, 60, at(0));
    await expect(enforce(db, "k4", 1, 60, at(1))).rejects.toMatchObject({ status: 429, code: "rate.limited", extra: { retryAfter: 59 } });
  });
});

describe("purgeExpired", () => {
  it("removes windows older than a day", async () => {
    await hit(db, "old", 5, 60, new Date(Date.UTC(2026, 11, 20)));
    await hit(db, "new", 5, 60, at(0));
    await purgeExpired(db, at(30));
    const keys = (await t.pool.query<{ key: string }>("select key from rate_limits where key in ('old','new')")).rows.map((r) => r.key);
    expect(keys).toEqual(["new"]);
  });
});
