import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { appRoot } from "@/test/paths";
import { ALLOWED_HOSTS, assertAllowed } from "./egress";

// Spec §9 (A10): the browser calls no external host; the server only the fixed allowlist.
const RESERVED = /(^|\.)example\.(org|com|net|test)$|^localhost$/; // documentation hosts

function* sources(dir: string): Generator<string> {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) {
      if (!["node_modules", ".next", "test", "contracts"].includes(e.name)) yield* sources(p);
    } else if (/\.(ts|tsx|mjs)$/.test(e.name) && !/\.test\.(ts|tsx)$/.test(e.name) && e.name !== "test-db.ts") {
      yield p;
    }
  }
}

const hostsIn = (file: string) => [...fs.readFileSync(file, "utf8").matchAll(/https?:\/\/([a-zA-Z0-9.-]+)/g)].map((m) => m[1]!.toLowerCase()).filter((h) => !RESERVED.test(h));

describe("egress", () => {
  it("browser and page code name no external host", () => {
    const files = [...sources(path.join(appRoot, "src")), ...sources(path.join(appRoot, "app"))].filter(
      (f) => !f.includes(`${path.sep}src${path.sep}server${path.sep}`) && !f.includes(`${path.sep}app${path.sep}api${path.sep}`),
    );
    expect(files.length).toBeGreaterThan(50);
    const offenders = files.flatMap((f) => hostsIn(f).map((h) => `${path.relative(appRoot, f)}: ${h}`));
    expect(offenders).toEqual([]);
  });

  it("server code names only allowlisted hosts", () => {
    const dirs = ["src/server", "app/api"].map((d) => path.join(appRoot, d)).filter((d) => fs.existsSync(d));
    const files = dirs.flatMap((d) => [...sources(d)]);
    expect(files.length).toBeGreaterThan(3);
    const offenders = files.flatMap((f) => hostsIn(f).filter((h) => !ALLOWED_HOSTS.includes(h)).map((h) => `${path.relative(appRoot, f)}: ${h}`));
    expect(offenders).toEqual([]);
  });

  it("assertAllowed accepts only https URLs on allowlisted hosts", () => {
    expect(() => assertAllowed("https://api.anthropic.com/v1/messages")).not.toThrow();
    expect(() => assertAllowed("http://api.anthropic.com/v1/messages")).toThrow();
    expect(() => assertAllowed("https://api.anthropic.com.evil.example/x")).toThrow();
    expect(() => assertAllowed("https://169.254.169.254/latest")).toThrow();
  });
});

describe("secrets workflow", () => {
  const wf = fs.readFileSync(path.join(appRoot, "../../.github/workflows/secrets.yml"), "utf8");
  it("runs gitleaks pinned to an exact version on pushes and pull requests with read-only access", () => {
    expect(wf).toMatch(/^on:\n {2}push:\n[\s\S]*\n {2}pull_request:/m);
    expect(wf).toMatch(/^permissions:\n {2}contents: read\n/m);
    expect(wf).toMatch(/zricethezav\/gitleaks:v\d+\.\d+\.\d+/);
    expect(wf).toMatch(/fetch-depth: 0/);
  });
});
