import { describe, expect, it } from "vitest";
import { ConfigError, loadConfig } from "./config";

const ACC = { DATABASE_URL: "postgres://x/y", SD_PUBLIC_ORIGIN: "https://lab.example.test", SD_COOKIE_SECRET: "k".repeat(43) };

describe("loadConfig", () => {
  it("turns every feature off with an empty environment", () => {
    const c = loadConfig({});
    expect(c.features).toEqual({ accounts: false, google: false, github: false, local: false, tutor: false, testAuth: false, fakeTutor: false });
    expect(c.tutor.provider).toBeNull();
  });

  it("needs the public origin and cookie secret with a database", () => {
    expect(() => loadConfig({ DATABASE_URL: "postgres://x/y" })).toThrow(ConfigError);
    expect(() => loadConfig({ ...ACC, SD_COOKIE_SECRET: "short" })).toThrow(/SD_COOKIE_SECRET/);
    expect(() => loadConfig({ ...ACC, SD_PUBLIC_ORIGIN: "https://lab.example.test/path" })).toThrow(/SD_PUBLIC_ORIGIN/);
    expect(loadConfig(ACC).features.accounts).toBe(true);
  });

  it("enables a provider only when both its values are set", () => {
    expect(loadConfig({ ...ACC, SD_GOOGLE_CLIENT_ID: "id" }).features.google).toBe(false);
    expect(loadConfig({ ...ACC, SD_GOOGLE_CLIENT_ID: "id", SD_GOOGLE_CLIENT_SECRET: "s" }).features.google).toBe(true);
    expect(loadConfig({ SD_GITHUB_CLIENT_ID: "id", SD_GITHUB_CLIENT_SECRET: "s" }).features.github).toBe(false); // no accounts
  });

  it("keeps local accounts off unless the flag is exactly 1", () => {
    expect(loadConfig({ ...ACC, SD_LOCAL_ACCOUNTS: "" }).features.local).toBe(false);
    expect(loadConfig({ ...ACC, SD_LOCAL_ACCOUNTS: "true" }).features.local).toBe(false);
    expect(loadConfig({ ...ACC, SD_LOCAL_ACCOUNTS: "1" }).features.local).toBe(true);
  });

  it("refuses test-only switches in production", () => {
    expect(() => loadConfig({ ...ACC, NODE_ENV: "production", SD_AUTH_TEST_PROVIDER: "1" })).toThrow(/SD_AUTH_TEST_PROVIDER/);
    expect(() => loadConfig({ NODE_ENV: "production", SD_TUTOR_PROVIDER: "fake" })).toThrow(/SD_TUTOR_PROVIDER/);
    expect(loadConfig({ ...ACC, SD_AUTH_TEST_PROVIDER: "1" }).features.testAuth).toBe(true);
  });

  it("configures the tutor from the key or the fake provider, with the owner's limits as defaults", () => {
    const off = loadConfig({});
    expect(off.tutor).toMatchObject({ provider: null, model: "claude-sonnet-5-5", monthlyCapUsd: 50, perUserHourly: 20, perUserDaily: 100 });
    const real = loadConfig({ ...ACC, ANTHROPIC_API_KEY: "test-key" });
    expect(real.features.tutor).toBe(true);
    expect(real.tutor.provider).toBe("anthropic");
    const fake = loadConfig({ ...ACC, SD_TUTOR_PROVIDER: "fake" });
    expect(fake.tutor.provider).toBe("fake");
    expect(fake.features.fakeTutor).toBe(true);
    // The tutor is for signed-in users only (A3), so without accounts it stays off.
    expect(loadConfig({ ANTHROPIC_API_KEY: "test-key" }).features.tutor).toBe(false);
    expect(() => loadConfig({ ...ACC, SD_TUTOR_MONTHLY_CAP_USD: "-1" })).toThrow(/SD_TUTOR_MONTHLY_CAP_USD/);
  });

  it("never puts secrets in its printable form", () => {
    const c = loadConfig({ ...ACC, ANTHROPIC_API_KEY: "test-key-value", SD_GOOGLE_CLIENT_ID: "id", SD_GOOGLE_CLIENT_SECRET: "gsecret" });
    const printed = JSON.stringify(c);
    for (const s of ["test-key-value", "gsecret", ACC.SD_COOKIE_SECRET, ACC.DATABASE_URL]) expect(printed).not.toContain(s);
  });
});
