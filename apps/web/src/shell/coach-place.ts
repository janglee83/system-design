/** A box in viewport pixels. */
export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

const GAP = 16;
const MARGIN = 16;

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(v, Math.max(lo, hi)));

/**
 * Where the coach card goes beside its target: to the right, else below, else above, else to the
 * left, and always clamped inside the viewport so its text and buttons are never cut off (QA).
 */
export function placeCoach(target: Box | null, card: { width: number; height: number }, view: { width: number; height: number }): { left: number; top: number } {
  const maxLeft = view.width - card.width - MARGIN;
  const maxTop = view.height - card.height - MARGIN;
  if (!target) return { left: MARGIN, top: clamp(80, MARGIN, maxTop) };
  let left: number;
  let top: number;
  if (target.right + GAP + card.width + MARGIN <= view.width) {
    left = target.right + GAP;
    top = target.top + GAP;
  } else if (target.bottom + GAP + card.height + MARGIN <= view.height) {
    left = target.left;
    top = target.bottom + GAP;
  } else if (target.top - GAP - card.height >= MARGIN) {
    left = target.left;
    top = target.top - GAP - card.height;
  } else {
    left = target.left - GAP - card.width;
    top = target.top + GAP;
  }
  return { left: clamp(left, MARGIN, maxLeft), top: clamp(top, MARGIN, maxTop) };
}
