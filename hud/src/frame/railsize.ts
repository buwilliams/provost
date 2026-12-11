// The width and the fold of "You and Provost", as this browser remembers them.
// Nothing here touches the page: the figures, their bounds, and the two keys of localStorage.
// It is folded away until he opens it (item 247); his choice is then kept.

/** The part of localStorage this file uses. */
export interface Kept {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export const WIDTH_KEY = "provost.talk.width";
export const FOLDED_KEY = "provost.talk.folded";

/** The narrowest he can drag it. */
export const LEAST = 240;
/** The widest, where the window has the room. */
export const MOST = 640;
/** What the page between the two rails always keeps: its width in the narrowest frame the stylesheet draws (1200 - 148 - 272), so it is never narrower than it can be today. */
export const PAGE_LEAST = 780;
/** Under this the page is drawn as the stylesheet draws it in a window 1340 wide or under, where it is at most 920: the top strip's labels need it. */
export const PAGE_ROOMY = 985;
/** One press of Left or Right on the handle; with Shift, the larger. */
export const STEP = 16;
export const STEP_LARGE = 64;

/** With the rail open the frame is never drawn narrower than this (style.css), so the bounds are not either. Folded, the frame's least is the left rail and PAGE_LEAST (rail.css). */
const FRAME_LEAST = 1200;
/** At this width and under, the frame's own columns are the narrower pair (style.css). */
const NARROWER_AT = 1340;

function frameWidth(windowWidth: number): number {
  return Math.max(FRAME_LEAST, Number.isFinite(windowWidth) ? windowWidth : FRAME_LEAST);
}

/** The width it has when he has set none: the stylesheet's own. */
export function usual(windowWidth: number): number {
  return frameWidth(windowWidth) <= NARROWER_AT ? 272 : 300;
}

/** The left rail's width, as the stylesheet has it. */
function leftRail(windowWidth: number): number {
  return frameWidth(windowWidth) <= NARROWER_AT ? 148 : 156;
}

/** The widest it may be in a window this wide: the page keeps PAGE_LEAST. */
export function most(windowWidth: number): number {
  return Math.max(LEAST, Math.min(MOST, frameWidth(windowWidth) - leftRail(windowWidth) - PAGE_LEAST));
}

/**
 * Whether a rail this wide leaves the page too narrow for the wide window's own rules, so that it takes the
 * narrower window's (rail.css). In a window 1340 wide or under the stylesheet has done so already.
 */
export function pageTight(width: number, windowWidth: number): boolean {
  return frameWidth(windowWidth) > NARROWER_AT && frameWidth(windowWidth) - leftRail(windowWidth) - width < PAGE_ROOMY;
}

/** A width held inside the bounds of a window this wide, in whole pixels. */
export function clamp(width: number, windowWidth: number): number {
  if (!Number.isFinite(width)) return usual(windowWidth);
  return Math.max(LEAST, Math.min(most(windowWidth), Math.round(width)));
}

/** The width he set, or null where he set none or what is kept is not a width. It is clamped when it is applied, not here. */
export function readWidth(kept: Kept | null): number | null {
  try {
    const found = kept?.getItem(WIDTH_KEY) ?? null;
    if (found === null || !/^\d{1,5}$/.test(found)) return null;
    const width = Number(found);
    return width > 0 ? width : null;
  } catch {
    return null;
  }
}

/**
 * Whether the rail is folded away. It is, until he opens it: only "0", which is kept when he opens it, says open.
 * A browser that never chose, one that keeps nothing and one that holds junk all draw it folded.
 */
export function readFolded(kept: Kept | null): boolean {
  try {
    return kept?.getItem(FOLDED_KEY) !== "0";
  } catch {
    return true;
  }
}

/** Keep the width he set; null puts it back to the usual width by keeping nothing. A browser that refuses is left alone. */
export function writeWidth(kept: Kept | null, width: number | null): void {
  try {
    if (width === null) kept?.removeItem(WIDTH_KEY);
    else kept?.setItem(WIDTH_KEY, String(Math.round(width)));
  } catch {
    // It holds for this page only.
  }
}

/** Keep his choice either way: "0" when he opens it, "1" when he folds it, so an opened rail is open after a reload. */
export function writeFolded(kept: Kept | null, folded: boolean): void {
  try {
    kept?.setItem(FOLDED_KEY, folded ? "1" : "0");
  } catch {
    // It holds for this page only.
  }
}

/** This browser's localStorage, or null where it has none or refuses. */
export function browserKept(): Kept | null {
  try {
    return typeof window !== "undefined" && window.localStorage ? window.localStorage : null;
  } catch {
    return null;
  }
}

/** Where a key on the handle takes the width, or null for a key that is not the handle's. "usual" puts it back. */
export function keyWidth(key: string, shift: boolean, width: number, windowWidth: number): number | "usual" | null {
  const step = shift ? STEP_LARGE : STEP;
  // The handle is the rail's left edge: Left moves the edge left, which widens it.
  if (key === "ArrowLeft") return clamp(width + step, windowWidth);
  if (key === "ArrowRight") return clamp(width - step, windowWidth);
  if (key === "Home") return most(windowWidth);
  if (key === "End") return LEAST;
  if (key === "Enter") return "usual";
  return null;
}
