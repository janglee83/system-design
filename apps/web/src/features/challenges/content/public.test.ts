import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { CONTENT_DIR } from "@/content/load";
import { contentHash, loadPlayableChallenges, loadPublicChallenge } from "./public";

const raw = (id: string) => fs.readFileSync(path.join(CONTENT_DIR, "challenges", id, "challenge.json"));

function keysDeep(v: unknown, out = new Set<string>()): Set<string> {
  if (Array.isArray(v)) v.forEach((x) => keysDeep(x, out));
  else if (v && typeof v === "object")
    for (const [k, x] of Object.entries(v)) {
      out.add(k);
      keysDeep(x, out);
    }
  return out;
}

describe("public challenge data", () => {
  it("has the modes, budgets, locks, prose and a content hash", async () => {
    const pub = await loadPublicChallenge("c-l0-first-launch", "vi");
    if (pub?.kind !== "challenge") throw new Error("expected an authored challenge");
    expect(pub.modes.map((m) => [m.id, m.budgetPerMonth])).toEqual([["standard", 300], ["tight-budget", 210], ["chaos", 500]]);
    expect(pub.lockedNodes).toEqual(["users"]);
    expect(pub.exit).toBeNull();
    expect(pub.title).toBe("Mở bán cửa hàng nhỏ");
    expect(pub.hints.map((h) => h.id)).toEqual(["h1", "h2", "h3"]);
    expect(pub.contentHash).toMatch(/^[0-9a-f]{12}$/);
    expect(pub.contentHash).toBe(contentHash(raw("c-l0-first-launch")));
    expect(pub.start.seed).toBe(1);
    expect(pub.start.durationMs).toBe(10_000);
    expect(pub.start.graph.nodes).toEqual([{ id: "users", kind: "client", label: "", replicas: 1, config: {} }]);
    expect(pub.start.workload).toMatchObject({ baseRps: 3000, clients: 1000, clientTimeoutMs: 1000, surge: null });
    expect(pub.goals.map((g) => g.id)).toEqual(["fast", "no-drops", "up"]);
  });

  it("names the exit mode of a level's exit challenge", async () => {
    const pub = await loadPublicChallenge("c-l0-exit-coffee-shop", "en");
    expect(pub?.exit).toEqual({ mode: "standard" });
  });

  it("never carries the reference or naive designs", async () => {
    for (const id of ["c-l0-first-launch", "c-l0-size-from-estimate", "c-l0-exit-coffee-shop"]) {
      const pub = await loadPublicChallenge(id, "vi");
      const keys = keysDeep(pub);
      expect(keys.has("reference")).toBe(false);
      expect(keys.has("naive")).toBe(false);
    }
    // Only the size-from-estimate reference has two read replicas.
    expect(JSON.stringify(await loadPublicChallenge("c-l0-size-from-estimate", "vi"))).not.toContain('"readReplicas":2');
    expect(raw("c-l0-size-from-estimate").toString()).toMatch(/"readReplicas":\s*2/);
  });

  it("gives a read-only stub for a roadmap entry and null for unknown or unsafe ids", async () => {
    const stub = await loadPublicChallenge("c-l0-far-and-busy", "en");
    expect(stub?.kind).toBe("stub");
    expect(stub?.title).toBe("Far-away customers at rush hour");
    expect(await loadPublicChallenge("../../package", "en")).toBeNull();
    expect(await loadPublicChallenge("c-does-not-exist", "en")).toBeNull();
  });

  it("lists the playable challenges in curriculum order, small enough for the Lab page", async () => {
    const all = await loadPlayableChallenges("vi");
    expect(all.map((c) => c.id)).toEqual(["c-l0-first-launch", "c-l0-exit-coffee-shop", "c-l0-size-from-estimate"]);
    expect(JSON.stringify(all).length).toBeLessThan(50_000);
  });
});
