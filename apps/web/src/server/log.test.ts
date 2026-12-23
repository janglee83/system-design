import { describe, expect, it } from "vitest";
import { createLogger, redact } from "./log";

describe("redact", () => {
  it("masks secret and personal keys at any depth", () => {
    const out = redact({
      route: "/api/x",
      headers: { Cookie: "a=b", authorization: "Bearer t" },
      body: { password: "p", question: "q", nested: [{ sessionToken: "t", answer: "a", apiKey: "k" }] },
      count: 3,
    });
    expect(out).toEqual({
      route: "/api/x",
      headers: { Cookie: "[redacted]", authorization: "[redacted]" },
      body: { password: "[redacted]", question: "[redacted]", nested: [{ sessionToken: "[redacted]", answer: "[redacted]", apiKey: "[redacted]" }] },
      count: 3,
    });
  });
});

describe("createLogger", () => {
  it("writes one JSON line per entry with level and code", () => {
    const lines: string[] = [];
    const log = createLogger((l) => lines.push(l), () => "2026-12-23T00:00:00.000Z");
    log.info("request.done", { status: 200, token: "x" });
    log.warn("attempt.mismatch", {});
    expect(lines.map((l) => JSON.parse(l))).toEqual([
      { at: "2026-12-23T00:00:00.000Z", level: "info", code: "request.done", status: 200, token: "[redacted]" },
      { at: "2026-12-23T00:00:00.000Z", level: "warn", code: "attempt.mismatch" },
    ]);
  });
});
