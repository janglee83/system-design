import { ESLint } from "eslint";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { appRoot } from "@/test/paths";

const eslint = new ESLint({ cwd: appRoot });
const rules = async (code: string, file: string) => {
  const [r] = await eslint.lintText(code, { filePath: path.join(appRoot, file) });
  // A parse or project error has no rule id and would make "not.toContain" pass vacuously.
  expect(r!.messages.filter((m) => m.fatal || m.ruleId === null)).toEqual([]);
  return r!.messages.map((m) => m.ruleId);
};

describe("server boundaries", () => {
  it("keeps server modules out of browser code under src/", async () => {
    expect(await rules(`import { loadConfig } from "@/server/config";\nexport const c = loadConfig;\n`, "src/features/account/x.ts")).toContain("no-restricted-imports");
  });

  it("lets server code use the Node engine build", async () => {
    expect(await rules(`import { sim } from "@sd/sim/node";\nexport const s = sim;\n`, "src/server/x.ts")).not.toContain("no-restricted-imports");
  });

  it("bans raw SQL strings in server code", async () => {
    const code = `import { sql } from "drizzle-orm";\nexport const q = sql.raw("select 1");\n`;
    expect(await rules(code, "src/server/x.ts")).toContain("no-restricted-syntax");
  });
}, 60_000);
