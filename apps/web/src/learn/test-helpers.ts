// Test helpers for sub-project 4 (no runtime use). Paths come from __dirname, not import.meta.url,
// so they also work under jsdom.
import fs from "node:fs";
import path from "node:path";

export const REPO_ROOT = path.resolve(__dirname, "../../../..");
export const CONTENT = path.join(REPO_ROOT, "content");

/** Ids of the lessons that have a folder under content/lessons, sorted. */
export function writtenLessonIds(): string[] {
  return fs
    .readdirSync(path.join(CONTENT, "lessons"), { withFileTypes: true })
    .filter((e) => e.isDirectory())
    .map((e) => e.name)
    .sort();
}

export function readProse(id: string, lang: "vi" | "en"): string {
  return fs.readFileSync(path.join(CONTENT, "lessons", id, `${lang}.md`), "utf8");
}

export function readLessonJson(id: string): Record<string, unknown> {
  return JSON.parse(fs.readFileSync(path.join(CONTENT, "lessons", id, "lesson.json"), "utf8")) as Record<string, unknown>;
}
