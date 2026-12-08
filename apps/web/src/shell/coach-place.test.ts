import { describe, expect, it } from "vitest";
import { placeCoach, type Box } from "./coach-place";

const card = { width: 320, height: 200 };
const inside = (p: { left: number; top: number }, view: { width: number; height: number }) =>
  p.left >= 16 && p.top >= 16 && p.left + card.width <= view.width - 16 && p.top + card.height <= view.height - 16;
const box = (left: number, top: number, w: number, h: number): Box => ({ left, top, right: left + w, bottom: top + h });

describe("coach card placement", () => {
  it("goes to the right of a target when there is room", () => {
    expect(placeCoach(box(0, 50, 330, 800), card, { width: 1440, height: 900 })).toEqual({ left: 346, top: 66 });
  });

  it("stays inside the viewport for a target at the top right, like Run (QA: step 4 clipped)", () => {
    for (const view of [
      { width: 1280, height: 800 },
      { width: 1440, height: 900 },
      { width: 1920, height: 1080 },
    ]) {
      const run = box(view.width - 274, 8, 264, 32);
      const p = placeCoach(run, card, view);
      expect(inside(p, view), JSON.stringify({ view, p })).toBe(true);
      expect(p.top).toBeGreaterThanOrEqual(run.bottom); // below it, not over it
    }
  });

  it("is clamped even when no side has room", () => {
    const view = { width: 400, height: 300 };
    expect(inside(placeCoach(box(0, 0, 400, 300), card, view), view)).toBe(true);
    expect(inside(placeCoach(null, card, view), view)).toBe(true);
  });
});
