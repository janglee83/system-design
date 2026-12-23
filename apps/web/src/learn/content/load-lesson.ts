import type { Curriculum, EngineNeeds, LessonKind, Readiness, Status } from "@sd/content";
import fs from "node:fs/promises";
import path from "node:path";
import type { LevelId } from "@/contracts";
import { CONTENT_DIR } from "@/content/load";
import { parseLesson, type LessonData } from "./lesson-schema";
import { parseProse, type Prose } from "./prose";

/** Content spec §2. Checked before any file access (no path traversal). */
export const LESSON_ID = /^l[0-6]-[a-z0-9-]{2,60}$/;

export interface LoadedLesson {
  lesson: LessonData;
  prose: { vi: Prose; en: Prose };
}

// R7: lessons change only on deploy, so parsed results are kept per process; `next dev` re-reads.
const memo = new Map<string, Promise<LoadedLesson | null>>();
const memoEnabled = () => process.env.NODE_ENV !== "development";

async function read(id: string): Promise<LoadedLesson | null> {
  const dir = path.join(CONTENT_DIR, "lessons", id);
  try {
    const [json, vi, en] = await Promise.all([
      fs.readFile(path.join(dir, "lesson.json"), "utf8"),
      fs.readFile(path.join(dir, "vi.md"), "utf8"),
      fs.readFile(path.join(dir, "en.md"), "utf8"),
    ]);
    const lesson = parseLesson(JSON.parse(json));
    const pvi = parseProse(vi, "vi");
    const pen = parseProse(en, "en");
    if (!lesson || lesson.id !== id || pvi?.id !== id || pen?.id !== id) {
      console.error(`[learn] lesson ${id} does not parse; showing not found`);
      return null;
    }
    return { lesson, prose: { vi: pvi, en: pen } };
  } catch {
    return null;
  }
}

/** A written lesson with its prose in both languages, or null (bad id, no folder, unreadable). */
export function loadLesson(id: string): Promise<LoadedLesson | null> {
  if (!LESSON_ID.test(id)) return Promise.resolve(null);
  if (!memoEnabled()) return read(id);
  let p = memo.get(id);
  if (!p) {
    p = read(id);
    memo.set(id, p);
  }
  return p;
}

/** The slim per-lesson index the Learn pages hand to the client. */
export interface LearnIndexEntry {
  id: string;
  level: LevelId;
  titleVi: string;
  titleEn: string;
  kind: LessonKind;
  minutes: number;
  difficulty: number;
  concepts: string[];
  prerequisites: string[];
  research: string[];
  status: Status | null;
  hasFolder: boolean;
  /** Build-time readiness from curriculum.json; re-checked against the live engine on the client. */
  readiness: Readiness;
  needs: EngineNeeds;
}

export function learnIndex(c: Curriculum): LearnIndexEntry[] {
  return c.levels.flatMap((l) =>
    l.lessons.map((x) => ({
      id: x.id,
      level: l.id,
      titleVi: x.titleVi,
      titleEn: x.titleEn,
      kind: x.kind,
      minutes: x.minutes,
      difficulty: x.difficulty,
      concepts: [...x.concepts],
      prerequisites: [...x.prerequisites],
      research: [...x.research],
      status: x.status,
      hasFolder: x.path !== null,
      readiness: x.engine.readiness,
      needs: x.engine.needs,
    })),
  );
}
