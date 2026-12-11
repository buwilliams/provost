import { describe, expect, it } from "vitest";
import { clamp, FOLDED_KEY, keyWidth, LEAST, most, MOST, PAGE_LEAST, PAGE_ROOMY, pageTight, readFolded, readWidth, usual, WIDTH_KEY, writeFolded, writeWidth } from "../src/frame/railsize";
import type { Kept } from "../src/frame/railsize";

function store(first: Record<string, string> = {}): Kept & { held: Map<string, string> } {
  const held = new Map(Object.entries(first));
  return { held, getItem: (key) => held.get(key) ?? null, setItem: (key, value) => void held.set(key, value), removeItem: (key) => void held.delete(key) };
}

const REFUSES: Kept = {
  getItem() {
    throw new Error("storage is refused");
  },
  setItem() {
    throw new Error("storage is refused");
  },
  removeItem() {
    throw new Error("storage is refused");
  },
};

describe("the page beside a widened rail", () => {
  it("takes the narrower window's rules where the rail leaves it under 985 in a wide window", () => {
    // 1440 wide: 1440 - 156 - 300 = 984 is under it by one, and so is every wider rail to the greatest.
    expect(PAGE_ROOMY).toBe(985);
    expect([pageTight(299, 1440), pageTight(300, 1440), pageTight(340, 1440), pageTight(504, 1440)]).toEqual([false, true, true, true]);
    expect([pageTight(240, 1341), pageTight(640, 1920), pageTight(640, 1780), pageTight(300, 1600)]).toEqual([true, false, true, false]);
    // In a window 1340 wide or under the stylesheet's own rules are the narrower ones already.
    expect([pageTight(372, 1340), pageTight(272, 1200), pageTight(272, 390)]).toEqual([false, false, false]);
  });
});

describe("the width of You and Provost", () => {
  it("is the stylesheet's own where he set none: 300, and 272 in a window 1340 wide or under", () => {
    expect(usual(1440)).toBe(300);
    expect(usual(1341)).toBe(300);
    expect(usual(1340)).toBe(272);
    expect(usual(390)).toBe(272);
  });

  it("is never under 240, never over 640, and never leaves the page under 780, its width in the narrowest frame", () => {
    expect(clamp(10, 1440)).toBe(LEAST);
    expect(clamp(-500, 1440)).toBe(LEAST);
    expect(PAGE_LEAST).toBe(1200 - 148 - 272);
    expect(clamp(5000, 1920)).toBe(MOST);
    expect(clamp(5000, 2560)).toBe(MOST);
    // 1440 wide: 1440 - 156 (the left rail) - 780 (the page) = 504.
    expect(most(1440)).toBe(504);
    expect(clamp(5000, 1440)).toBe(504);
    expect(1440 - 156 - clamp(5000, 1440)).toBe(PAGE_LEAST);
    // 1300 wide: 1300 - 148 - 780 = 372.
    expect(most(1300)).toBe(372);
    // The frame is never drawn under 1200 wide, so a phone's width has the bounds of 1200: no wider than it is today.
    expect(most(390)).toBe(272);
    expect(most(1200)).toBe(272);
    expect(clamp(333.6, 1440)).toBe(334);
    expect(clamp(Number.NaN, 1440)).toBe(300);
    expect(clamp(Number.POSITIVE_INFINITY, 1440)).toBe(300);
  });

  it("is read from what this browser keeps, and junk, a negative or nothing is no width", () => {
    expect(readWidth(store())).toBeNull();
    expect(readWidth(store({ [WIDTH_KEY]: "412" }))).toBe(412);
    for (const junk of ["", "wide", "-300", "0", "3e2", "300px", "412.5", " 412", "NaN", "999999", "<script>"]) expect(readWidth(store({ [WIDTH_KEY]: junk })), junk).toBeNull();
    // A huge figure that is a number is kept as he set it and held to the bounds when it is drawn.
    expect(readWidth(store({ [WIDTH_KEY]: "99999" }))).toBe(99999);
    expect(clamp(readWidth(store({ [WIDTH_KEY]: "99999" }))!, 1920)).toBe(MOST);
    expect(readWidth(null)).toBeNull();
  });

  it("is kept in whole pixels, and putting it back keeps nothing", () => {
    const kept = store();
    writeWidth(kept, 411.7);
    expect(kept.held.get(WIDTH_KEY)).toBe("412");
    writeWidth(kept, null);
    expect(kept.held.has(WIDTH_KEY)).toBe(false);
  });

  it("is folded until he opens it, and his choice is kept either way: an opened rail is open after a reload", () => {
    const kept = store();
    // A browser that never chose: folded.
    expect(readFolded(kept)).toBe(true);
    writeFolded(kept, false);
    expect(kept.held.get(FOLDED_KEY)).toBe("0");
    expect(readFolded(kept)).toBe(false);
    writeFolded(kept, true);
    expect(kept.held.get(FOLDED_KEY)).toBe("1");
    expect(readFolded(kept)).toBe(true);
    // Only "0" says open: junk is no choice of his.
    expect(readFolded(store({ [FOLDED_KEY]: "yes" }))).toBe(true);
    expect(readFolded(store({ [FOLDED_KEY]: "" }))).toBe(true);
    expect(readFolded(null)).toBe(true);
  });

  it("a browser that refuses storage breaks nothing", () => {
    expect(readWidth(REFUSES)).toBeNull();
    expect(readFolded(REFUSES)).toBe(true);
    expect(() => writeWidth(REFUSES, 300)).not.toThrow();
    expect(() => writeWidth(REFUSES, null)).not.toThrow();
    expect(() => writeFolded(REFUSES, true)).not.toThrow();
    expect(() => writeFolded(REFUSES, false)).not.toThrow();
    expect(() => writeFolded(null, true)).not.toThrow();
  });

  it("the keys on the handle: Left widens, Right narrows, Shift steps further, Home and End are the bounds, Enter puts it back", () => {
    expect(keyWidth("ArrowLeft", false, 300, 1440)).toBe(316);
    expect(keyWidth("ArrowRight", false, 300, 1440)).toBe(284);
    expect(keyWidth("ArrowLeft", true, 300, 1440)).toBe(364);
    expect(keyWidth("ArrowRight", true, 300, 1440)).toBe(LEAST);
    expect(keyWidth("ArrowLeft", false, 636, 1920)).toBe(MOST);
    expect(keyWidth("ArrowLeft", false, 500, 1440)).toBe(504);
    expect(keyWidth("ArrowRight", false, 244, 1440)).toBe(LEAST);
    expect(keyWidth("Home", false, 300, 1920)).toBe(MOST);
    expect(keyWidth("Home", false, 300, 1440)).toBe(504);
    expect(keyWidth("Home", false, 272, 1200)).toBe(272);
    expect(keyWidth("End", false, 300, 1440)).toBe(LEAST);
    expect(keyWidth("Enter", false, 500, 1440)).toBe("usual");
    for (const other of ["a", "Tab", " ", "ArrowUp", "ArrowDown", "Escape"]) expect(keyWidth(other, false, 300, 1440), other).toBeNull();
  });
});
