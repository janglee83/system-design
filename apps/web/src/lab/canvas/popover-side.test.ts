import { describe, expect, it } from "vitest";
import { popoverSide } from "./popover-side";

const canvas = { left: 0, top: 50, right: 900, bottom: 450 };
const controls = { left: 500, top: 402, right: 830, bottom: 438 };
const size = { width: 240, height: 110 };
const tile = (top: number, left = 600) => ({ left, top, right: left + 172, bottom: top + 148 });

describe("popoverSide (QA: the edge popover was clipped near the bottom)", () => {
  it("goes below when there is room", () => {
    expect(popoverSide(tile(60), size, canvas, controls)).toBe("below");
  });
  it("flips above when the controls bar or the canvas edge is in the way below", () => {
    expect(popoverSide(tile(200), size, canvas, controls)).toBe("above");
    expect(popoverSide(tile(200, 100), size, canvas, controls)).toBe("above"); // canvas bottom, bar not in line
  });
  it("uses the full canvas height when the bar is not in line", () => {
    expect(popoverSide(tile(160, 100), size, canvas, controls)).toBe("below");
    expect(popoverSide(tile(160, 600), size, canvas, controls)).toBe("above");
  });
  it("picks the side with more room when neither fits", () => {
    const short = { ...canvas, top: 0, bottom: 300 };
    expect(popoverSide(tile(130), size, short, null)).toBe("above");
    expect(popoverSide(tile(10), size, short, null)).toBe("below");
  });
});
