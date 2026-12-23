import { describe, expect, it } from "vitest";
import type { LessonSectionRole } from "@/contracts";
import { readLessonJson, readProse, writtenLessonIds } from "../test-helpers";
import { HEADINGS, parseProse, proseText } from "./prose";

const ORDER: LessonSectionRole[] = ["outcome", "picture", "terms", "misconceptions", "experiment", "questions", "feedback", "takeaways"];

describe.each(writtenLessonIds().flatMap((id) => (["vi", "en"] as const).map((lang) => [id, lang] as const)))("%s (%s)", (id, lang) => {
  const prose = parseProse(readProse(id, lang), lang)!;

  it("parses with its id and a title", () => {
    expect(prose).not.toBeNull();
    expect(prose.id).toBe(id);
    expect(prose.title.length).toBeGreaterThan(3);
    expect(prose.duplicates).toEqual([]);
  });

  it("has the required sections in content-spec order", () => {
    const roles = prose.sections.map((s) => s.role).filter((r): r is LessonSectionRole => r !== "free");
    const kind = readLessonJson(id).kind;
    const expected = ORDER.filter((r) => (kind === "experiment" ? r !== "questions" : r !== "experiment"));
    expect(roles).toEqual(expected);
  });

  it("has unique slugs", () => {
    const slugs = prose.sections.map((s) => s.slug);
    expect(new Set(slugs).size).toBe(slugs.length);
  });

  it("has every key the lesson JSON refers to", () => {
    const json = readLessonJson(id) as { experiment?: { choices: { id: string; correct?: boolean; misconception?: string }[] }; check?: { questions: { id: string; type: string; options: string[]; misconception?: string }[] } };
    for (const c of json.experiment?.choices ?? []) {
      if (c.misconception) {
        expect(prose.keyed.has(c.misconception as never), c.misconception).toBe(true);
        expect(prose.keyed.has(`feedback:${c.id}` as never), `feedback:${c.id}`).toBe(true);
      }
    }
    for (const q of json.check?.questions ?? []) {
      expect(prose.keyed.has(q.id as never), q.id).toBe(true);
      if (q.type === "single") for (const o of q.options) expect(prose.keyed.has(`${q.id}.${o}` as never), `${q.id}.${o}`).toBe(true);
      if (q.misconception) expect(prose.keyed.has(q.misconception as never)).toBe(true);
    }
  });

  it("projects to plain text without markup or URLs", () => {
    const text = proseText(prose, { status: "draft" });
    expect(text.kind).toBe("lesson");
    expect(text.lang).toBe(lang);
    expect(text.sections.length).toBe(prose.sections.length);
    const all = JSON.stringify(text);
    expect(all).not.toMatch(/\*\*|https?:\/\//);
    expect(text.sections.every((s) => s.text.length > 0)).toBe(true);
  });
});

describe("prose parser details", () => {
  it("reads the keyed items of l0-cache-basics", () => {
    const p = parseProse(readProse("l0-cache-basics", "vi"), "vi")!;
    for (const k of ["M1", "M2", "M3", "q1", "q2", "q2.a", "q2.b", "q2.c", "q5.b", "feedback:q2", "feedback:q3", "feedback:q5"]) expect(p.keyed.has(k as never), k).toBe(true);
    expect(p.keyed.get("q2" as never)!.section).toBe("questions");
    expect(p.keyed.get("feedback:q2" as never)!.section).toBe("feedback");
    const steps = p.sections.filter((s) => s.role === "free").map((s) => s.slug);
    expect(steps).toEqual(["buoc-1-quan-sat", "buoc-2-phan-tich", "buoc-3-ap-dung", "cau-hoi-on-tap", "sap-co-thi-nghiem"]);
  });

  it("strips the key prefix from the item text", () => {
    const p = parseProse(readProse("l0-throughput-and-capacity", "en"), "en")!;
    const text = proseText(p, { status: null });
    expect(text.keyed.M1).toMatch(/^"More RAM lets a server/);
    expect(text.keyed["feedback:B"]).toMatch(/^Four times the memory/);
  });

  it("reads quoted titles with escapes and rejects files without an id", () => {
    const md = (fm: string) => `---\n${fm}\n---\n\n## Outcome\nx\n`;
    expect(parseProse(md('id: l0-x\ntitle: "A \\"quoted\\" title"'), "en")!.title).toBe('A "quoted" title');
    expect(parseProse(md("title: No id"), "en")).toBeNull();
    expect(parseProse("## Outcome\nno front matter", "en")).toBeNull();
  });

  it("numbers repeated slugs and treats unknown headings as free", () => {
    const p = parseProse("---\nid: l0-x\ntitle: T\n---\n## Step 1: observe\na\n## Step 1: observe\nb\n## Outcome\nc\n", "en")!;
    expect(p.sections.map((s) => [s.slug, s.role])).toEqual([
      ["step-1-observe", "free"],
      ["step-1-observe-2", "free"],
      ["outcome", "outcome"],
    ]);
  });

  it("reports duplicate keys and keeps the first", () => {
    const p = parseProse("---\nid: l0-x\ntitle: T\n---\n## Common misconceptions\n- **M1**: first\n- **M1**: second\n", "en")!;
    expect(p.duplicates).toEqual(["M1"]);
    expect(proseText(p, { status: null }).keyed.M1).toBe("first");
  });

  it("does not take glossary entries in Terms for keyed items", () => {
    const p = parseProse("---\nid: l0-x\ntitle: T\n---\n## Terms\n- **A**: a term named A\n## Questions\n- **q1**: Q?\n", "en")!;
    expect([...p.keyed.keys()]).toEqual(["q1"]);
  });

  it("parses challenge and concept files with their own roles", () => {
    const ch = parseProse("---\nid: c-l0-x\ntitle: T\n---\n## Bối cảnh\ns\n## Mục tiêu\no\n## Gợi ý\n- **h1**: one\n- **h2**: two\n- **h3**: three\n", "vi", "challenge")!;
    expect(ch.sections.map((s) => s.role)).toEqual(["scenario", "outcome", "hints"]);
    const text = proseText(ch, { status: "draft", allowHints: ["h1"] });
    expect(text.keyed).toEqual({ h1: "one" });
    const hints = text.sections.find((s) => s.role === "hints")!.text;
    expect(hints).toContain("one");
    expect(hints).not.toContain("two");
    expect(hints).not.toContain("three");
    const co = parseProse("---\nid: cache\ntitle: Cache\n---\n## How it works\na\n## Key points\nb\n## Trade-offs\nc\n", "en", "concept")!;
    expect(co.sections.map((s) => s.role)).toEqual(["how-it-works", "key-points", "tradeoffs"]);
  });

  it("drops URLs from the projection", () => {
    const p = parseProse("---\nid: l0-x\ntitle: T\n---\n## Outcome\nSee <https://example.com/x> and [MDN](https://developer.mozilla.org/).\n", "en")!;
    expect(proseText(p, { status: null }).sections[0]!.text).toBe("See and MDN.");
  });

  it("keeps the heading table in step with the content spec", () => {
    expect(HEADINGS.lesson.vi.questions).toBe("Câu hỏi");
    expect(HEADINGS.lesson.en.picture).toBe("Picture it first");
    expect(HEADINGS.challenge.en).toEqual({ scenario: "Scenario", outcome: "Outcome", hints: "Hints" });
  });
});
