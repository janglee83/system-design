import { describe, expect, it } from "vitest";
import { z } from "@/lib/zod";
import { loadConfig } from "./config";
import { ApiError, makeRoute, type SessionUser } from "./http";
import { createLogger } from "./log";

const ORIGIN = "https://lab.example.test";
const config = loadConfig({ DATABASE_URL: "postgres://x/y", SD_PUBLIC_ORIGIN: ORIGIN, SD_COOKIE_SECRET: "k".repeat(43) });
const off = loadConfig({});
const user: SessionUser = { userId: "00000000-0000-4000-8000-000000000001", handle: "learner-aa", role: "member" };

function setup(opts: { cfg?: typeof config; who?: SessionUser | null } = {}) {
  const lines: string[] = [];
  const route = makeRoute(() => ({ config: () => opts.cfg ?? config, session: async () => opts.who ?? null, log: createLogger((l) => lines.push(l)) }));
  return { route, lines };
}

const post = (body: string, headers: Record<string, string> = {}) =>
  new Request(`${ORIGIN}/api/x`, { method: "POST", body, headers: { origin: ORIGIN, "content-type": "application/json", ...headers } });

const Body = z.strictObject({ name: z.string().max(10) });

describe("route", () => {
  it("returns JSON with no-store and a request id", async () => {
    const { route } = setup();
    const h = route({ method: "POST", body: Body, maxBytes: 1000, auth: "none" }, async ({ body }) => ({ hello: body.name }));
    const res = await h(post(JSON.stringify({ name: "a" })));
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ hello: "a" });
    expect(res.headers.get("cache-control")).toBe("no-store");
    expect(res.headers.get("x-request-id")).toMatch(/^[0-9a-f-]{36}$/);
  });

  it("refuses state changes without the exact origin", async () => {
    const { route } = setup();
    const h = route({ method: "POST", body: Body, maxBytes: 1000, auth: "none" }, async () => ({}));
    const noOrigin = new Request(`${ORIGIN}/api/x`, { method: "POST", body: "{}", headers: { "content-type": "application/json" } });
    expect((await h(noOrigin)).status).toBe(403);
    const res = await h(post(JSON.stringify({ name: "a" }), { origin: "https://evil.example.test" }));
    expect(res.status).toBe(403);
    expect(await res.json()).toEqual({ error: { code: "csrf.origin" } });
  });

  it("needs a JSON body on state changes", async () => {
    const { route } = setup();
    const h = route({ method: "POST", body: Body, maxBytes: 1000, auth: "none" }, async () => ({}));
    expect((await h(post(JSON.stringify({ name: "a" }), { "content-type": "text/plain" }))).status).toBe(415);
  });

  it("measures the body on the stream, not on Content-Length", async () => {
    const { route } = setup();
    const h = route({ method: "POST", body: Body, maxBytes: 20, auth: "none" }, async () => ({}));
    const res = await h(post(JSON.stringify({ name: "x".repeat(50) }), { "content-length": "5" }));
    expect(res.status).toBe(413);
    expect(await res.json()).toEqual({ error: { code: "request.too-large" } });
  });

  it("rejects bad JSON and unknown keys", async () => {
    const { route } = setup();
    const h = route({ method: "POST", body: Body, maxBytes: 1000, auth: "none" }, async () => ({}));
    expect((await h(post("{nope"))).status).toBe(400);
    const res = await h(post(JSON.stringify({ name: "a", extra: 1 })));
    expect(res.status).toBe(400);
    expect(await res.json()).toEqual({ error: { code: "request.invalid" } });
  });

  it("answers 404 feature.off when accounts are off", async () => {
    const { route } = setup({ cfg: off });
    const h = route({ method: "GET", auth: "none" }, async () => ({}));
    const res = await h(new Request(`${ORIGIN}/api/x`));
    expect(res.status).toBe(404);
    expect(await res.json()).toEqual({ error: { code: "feature.off" } });
  });

  it("lets a route opt out of the accounts gate", async () => {
    const { route } = setup({ cfg: off });
    const h = route({ method: "GET", auth: "none", feature: "none" }, async () => ({ ok: true }));
    expect((await h(new Request(`${ORIGIN}/api/x`))).status).toBe(200);
  });

  it("requires a session when asked, and passes the user on", async () => {
    const anon = setup();
    const h1 = anon.route({ method: "GET", auth: "required" }, async ({ user: u }) => ({ id: u.userId }));
    const r1 = await h1(new Request(`${ORIGIN}/api/x`));
    expect(r1.status).toBe(401);
    expect(await r1.json()).toEqual({ error: { code: "auth.required" } });
    const signed = setup({ who: user });
    const h2 = signed.route({ method: "GET", auth: "required" }, async ({ user: u }) => ({ id: u.userId }));
    expect(await (await h2(new Request(`${ORIGIN}/api/x`))).json()).toEqual({ id: user.userId });
  });

  it("maps ApiError to its status and hides other errors", async () => {
    const { route, lines } = setup();
    const h1 = route({ method: "GET", auth: "none" }, async () => {
      throw new ApiError(429, "rate.limited", { retryAfter: 5 });
    });
    const r1 = await h1(new Request(`${ORIGIN}/api/x`));
    expect(r1.status).toBe(429);
    expect(r1.headers.get("retry-after")).toBe("5");
    expect(await r1.json()).toEqual({ error: { code: "rate.limited", retryAfter: 5 } });
    const h2 = route({ method: "GET", auth: "none" }, async () => {
      throw new Error("db password=hunter2");
    });
    const r2 = await h2(new Request(`${ORIGIN}/api/x`));
    expect(r2.status).toBe(500);
    expect(await r2.json()).toEqual({ error: { code: "server.error" } });
    expect(lines.join("\n")).not.toContain("hunter2");
  });

  it("lets a handler return its own Response (redirects, streams)", async () => {
    const { route } = setup();
    const h = route({ method: "GET", auth: "none" }, async () => Response.redirect(`${ORIGIN}/vi`, 302));
    const res = await h(new Request(`${ORIGIN}/api/x`));
    expect(res.status).toBe(302);
    expect(res.headers.get("cache-control")).toBe("no-store");
  });
});
