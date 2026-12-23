import type { Lesson } from "@sd/content";
import { z } from "@/lib/zod";

/**
 * A runtime guard over `lesson.json` (content spec §3). The validator in CI already proves the
 * files; the app still never trusts one blindly. `base` stays a plain object: the engine checks it.
 */
const configValue = z.union([z.boolean(), z.number(), z.string()]);
const id = z.string().min(1).max(64);

const control = z.object({
  id,
  type: z.enum(["stepper", "select", "toggle"]),
  path: z.string().min(1).max(200),
  options: z.array(configValue).min(1).max(16),
  default: configValue,
});
const goal = z.object({ id, metric: z.string().min(1).max(64), op: z.enum(["<=", ">=", "=="]), value: z.number() });
const choice = z.object({
  id,
  correct: z.boolean().default(false),
  misconception: id.optional(),
  set: z.record(z.string(), configValue).default({}),
  failsGoals: z.array(id).default([]),
  expect: z.record(z.string(), z.record(z.string(), z.number())).default({}),
  expectEvents: z.array(z.string()).default([]),
});
const question = z.object({
  id,
  type: z.enum(["single", "numeric"]),
  options: z.array(id).max(8).default([]),
  answer: z.union([z.string(), z.number()]),
  tolerance: z.number().nonnegative().optional(),
  unit: z.string().max(32).optional(),
  misconception: id.optional(),
});

export const lessonSchema = z.object({
  formatVersion: z.literal(1),
  id: z.string().regex(/^l[0-6]-[a-z0-9-]{2,60}$/),
  level: z.enum(["L0", "L1", "L2", "L3", "L4", "L5", "L6"]),
  kind: z.enum(["experiment", "reading"]),
  minutes: z.number().int().min(1).max(60),
  difficulty: z.number().int().min(1).max(3),
  prerequisites: z.array(z.string()).default([]),
  concepts: z.array(z.string()).default([]),
  research: z.array(z.string()).default([]),
  status: z.enum(["draft", "review", "published"]),
  experiment: z
    .object({
      base: z.record(z.string(), z.unknown()),
      controls: z.array(control).max(8),
      goals: z.array(goal).min(1).max(8),
      choices: z.array(choice).min(2).max(6),
    })
    .optional(),
  check: z.object({ passMark: z.number().int().min(1), questions: z.array(question).min(1).max(20) }).optional(),
});

/** The parsed lesson in the generated `Lesson` shape (formatVersion is a number in JSON). */
export type LessonData = Omit<Lesson, "formatVersion"> & { formatVersion: 1 };

export function parseLesson(raw: unknown): LessonData | null {
  const r = lessonSchema.safeParse(raw);
  if (!r.success) return null;
  const l = r.data;
  if (l.kind === "experiment" ? !l.experiment : !l.check) return null;
  return l as unknown as LessonData;
}
