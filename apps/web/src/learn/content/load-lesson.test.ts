import { describe, expect, it } from "vitest";
import { loadCurriculum } from "@/content/load";
import { readLessonJson, writtenLessonIds } from "../test-helpers";
import { learnIndex, loadLesson } from "./load-lesson";
import { parseLesson } from "./lesson-schema";
import { lessonSteps, stepFromQuery } from "./steps";

describe("lesson loader", () => {
  it.each(writtenLessonIds())("loads %s in both languages", async (id) => {
    const l = await loadLesson(id);
    expect(l?.lesson.id).toBe(id);
    expect(l?.prose.vi.lang).toBe("vi");
    expect(l?.prose.en.lang).toBe("en");
  });

  it("refuses bad ids and missing folders without touching other paths", async () => {
    for (const id of ["../x", "l9-x", "l0-../../package", "L0-x", "l0-nope-not-written"]) expect(await loadLesson(id)).toBeNull();
  });

  it("guards lesson.json with a schema", () => {
    const good = readLessonJson("l0-cache-basics");
    expect(parseLesson(good)).not.toBeNull();
    expect(parseLesson({ ...good, formatVersion: 2 })).toBeNull();
    expect(parseLesson({ ...good, check: undefined })).toBeNull();
    expect(parseLesson({ ...good, minutes: 999 })).toBeNull();
  });
});

describe("steps (R6)", () => {
  const ids = async (id: string, lang: "vi" | "en" = "en") => lessonSteps((await loadLesson(id))!.prose[lang]).map((s) => s.id);

  it("splits a reading lesson with free steps", async () => {
    expect(await ids("l0-cache-basics")).toEqual(["intro", "terms", "misconceptions", "free-1", "free-2", "free-3", "work", "takeaways"]);
  });

  it("splits an experiment lesson", async () => {
    expect(await ids("l0-throughput-and-capacity", "vi")).toEqual(["intro", "terms", "misconceptions", "work", "takeaways"]);
  });

  it("never shows feedback and folds later sections into takeaways", async () => {
    const steps = lessonSteps((await loadLesson("l0-cache-basics"))!.prose.en);
    expect(steps.flatMap((s) => s.sections.map((x) => x.role))).not.toContain("feedback");
    const last = steps.at(-1)!;
    expect(last.sections.map((s) => s.heading)).toEqual(["Takeaways", "Review questions", "Coming later: the experiment"]);
    expect(last.title).toBe("Takeaways");
    expect(steps.find((s) => s.id === "work")!.interactive).toBe(true);
  });

  it.each(writtenLessonIds())("%s has exactly one interactive step", async (id) => {
    const steps = lessonSteps((await loadLesson(id))!.prose.vi);
    expect(steps.filter((s) => s.interactive)).toHaveLength(1);
    expect(steps[0]!.id).toBe("intro");
    expect(steps.at(-1)!.id).toBe("takeaways");
  });

  it("clamps the step query", () => {
    expect(stepFromQuery(undefined, 5)).toBe(0);
    expect(stepFromQuery("3", 5)).toBe(2);
    expect(stepFromQuery("99", 5)).toBe(4);
    expect(stepFromQuery("-1", 5)).toBe(0);
    expect(stepFromQuery("abc", 5)).toBe(0);
    expect(stepFromQuery(["2", "4"], 5)).toBe(1);
  });
});

describe("learn index", () => {
  it("lists every curriculum lesson and marks the written ones", async () => {
    const idx = learnIndex(await loadCurriculum());
    expect(idx).toHaveLength(136);
    expect(idx.filter((x) => x.hasFolder).map((x) => x.id).sort()).toEqual(writtenLessonIds());
    expect(idx.find((x) => x.id === "l1-vertical-scaling")).toMatchObject({ hasFolder: false, readiness: "planned", level: "L1" });
  });
});
