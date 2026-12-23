import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { CONTENT_DIR } from "@/content/load";
import { CHALLENGE_HEADINGS, parseChallengeProse } from "./prose";

const read = (id: string, lang: string) => fs.readFileSync(path.join(CONTENT_DIR, "challenges", id, `${lang}.md`), "utf8");

describe("challenge prose", () => {
  it("reads the title, scenario, outcome and keyed hints (en)", () => {
    const p = parseChallengeProse(read("c-l0-first-launch", "en"), "en");
    expect(p.id).toBe("c-l0-first-launch");
    expect(p.title).toBe("Opening a small online shop");
    expect(p.scenario.map((b) => b.type)).toEqual(["p", "p", "ul"]);
    const list = p.scenario[2]!;
    expect(list.type === "ul" && list.items.length).toBe(3);
    expect(list.type === "ul" && list.items[0]![0]).toEqual({ type: "strong", value: "standard" });
    expect(p.outcome.length).toBeGreaterThan(0);
    expect(p.hints.map((h) => h.id)).toEqual(["h1", "h2", "h3"]);
    expect(p.hints[0]!.text[0]).toEqual({ type: "text", value: expect.stringMatching(/^Work out what one web server/) });
  });

  it("reads the Vietnamese headings too", () => {
    const p = parseChallengeProse(read("c-l0-first-launch", "vi"), "vi");
    expect(p.title).toBe("Mở bán cửa hàng nhỏ");
    expect(p.hints.map((h) => h.id)).toEqual(["h1", "h2", "h3"]);
    expect(p.scenario.length).toBeGreaterThan(0);
  });

  it("keeps HTML as text, ignores unknown headings and tolerates missing sections", () => {
    const md = "---\nid: c-x\ntitle: X\n---\n\n## Scenario\n<script>alert(1)</script> and `code` **bold**\n\n## Other\nignored\n";
    const p = parseChallengeProse(md, "en");
    expect(p.scenario).toEqual([
      { type: "p", children: [{ type: "text", value: "<script>alert(1)</script> and " }, { type: "code", value: "code" }, { type: "text", value: " " }, { type: "strong", value: "bold" }] },
    ]);
    expect(p.outcome).toEqual([]);
    expect(p.hints).toEqual([]);
  });

  it("uses the shared heading table shape", () => {
    expect(CHALLENGE_HEADINGS.vi).toEqual({ scenario: "Bối cảnh", outcome: "Mục tiêu", hints: "Gợi ý" });
    expect(CHALLENGE_HEADINGS.en).toEqual({ scenario: "Scenario", outcome: "Outcome", hints: "Hints" });
  });
});
