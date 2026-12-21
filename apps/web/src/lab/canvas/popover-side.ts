export interface Rect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

const GAP = 12;
const MARGIN = 8;

/**
 * Whether the edge popover goes below or above the target tile (QA: it ran under the zoom bar and
 * out of the canvas). The free area is the canvas minus the controls bar where it lines up with the
 * popover. Below when it fits, else above when that fits, else the side with more room. Pure.
 */
export function popoverSide(tile: Rect, size: { width: number; height: number }, canvas: Rect, controls: Rect | null): "below" | "above" {
  const center = tile.left;
  const span = { left: center - size.width / 2, right: center + size.width / 2 };
  const blocked = controls && controls.left < span.right && span.left < controls.right ? controls.top : canvas.bottom;
  const freeBottom = Math.min(canvas.bottom, blocked) - MARGIN;
  const roomBelow = freeBottom - (tile.bottom + GAP);
  const roomAbove = tile.top - GAP - (canvas.top + MARGIN);
  if (roomBelow >= size.height) return "below";
  if (roomAbove >= size.height) return "above";
  return roomAbove > roomBelow ? "above" : "below";
}
