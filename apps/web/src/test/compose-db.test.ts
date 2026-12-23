import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { appRoot } from "./paths";

const repo = path.join(appRoot, "../..");
const read = (p: string) => fs.readFileSync(path.join(repo, p), "utf8");

/** The text of one top-level service block in compose.yaml (2-space indented key up to the next one). */
function service(name: string): string {
  const text = read("compose.yaml");
  const m = text.match(new RegExp(`^ {2}${name}:\\n((?: {4}.*\\n|\\n)*)`, "m"));
  if (!m) throw new Error(`service ${name} missing`);
  return m[1]!;
}

describe("Postgres in compose", () => {
  it("pins an exact Postgres 17 alpine image, checks health and publishes no port", () => {
    const db = service("db");
    expect(db).toMatch(/^ {4}image: postgres:17\.\d+-alpine$/m);
    expect(db).toMatch(/pg_isready/);
    expect(db).not.toMatch(/^ {4}ports:/m);
  });

  it.each(["dev", "web"])("%s waits for a healthy database", (name) => {
    expect(service(name)).toMatch(/depends_on:\n {6}db:\n {8}condition: service_healthy/);
  });

  it("gives the dev container the test admin URL, not DATABASE_URL (accounts stay off by default)", () => {
    const dev = service("dev");
    expect(dev).toMatch(/SD_TEST_DATABASE_ADMIN_URL: "postgres:\/\/sd:sd-dev-only@db:5432\/postgres"/);
    expect(dev).not.toMatch(/^ {6}DATABASE_URL:/m);
  });
});

describe("env files", () => {
  it("ignores local env files but keeps the example", () => {
    const gi = read(".gitignore").split("\n");
    for (const p of [".env", ".env.local", ".env.*.local"]) expect(gi).toContain(p);
    expect(gi).toContain("!apps/web/.env.example");
  });

  const VARS = [
    "DATABASE_URL", "SD_PUBLIC_ORIGIN", "SD_COOKIE_SECRET",
    "SD_GOOGLE_CLIENT_ID", "SD_GOOGLE_CLIENT_SECRET", "SD_GITHUB_CLIENT_ID", "SD_GITHUB_CLIENT_SECRET",
    "SD_LOCAL_ACCOUNTS", "SD_INVITE_CODES",
    "ANTHROPIC_API_KEY", "SD_TUTOR_MODEL", "SD_TUTOR_MONTHLY_CAP_USD", "SD_TUTOR_USER_HOURLY", "SD_TUTOR_USER_DAILY",
    "SD_AUTH_TEST_PROVIDER", "SD_TUTOR_PROVIDER",
  ];

  it("lists every variable with an empty value (nothing secret, local accounts unset)", () => {
    const lines = fs.readFileSync(path.join(appRoot, ".env.example"), "utf8").split("\n").filter((l) => l && !l.startsWith("#"));
    const entries = Object.fromEntries(lines.map((l) => l.split(/=(.*)/s).slice(0, 2) as [string, string]));
    expect(Object.keys(entries).sort()).toEqual([...VARS].sort());
    // Only non-secret defaults may carry a value.
    const allowed: Record<string, string> = { SD_TUTOR_MODEL: "claude-sonnet-5-5", SD_TUTOR_MONTHLY_CAP_USD: "50", SD_TUTOR_USER_HOURLY: "20", SD_TUTOR_USER_DAILY: "100" };
    for (const [k, v] of Object.entries(entries)) expect(v, k).toBe(allowed[k] ?? "");
  });
});
