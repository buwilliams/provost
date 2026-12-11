// For a test that is about what a page's Sections hold, not about which is open: every Section is open, as if he
// had opened each one before (what a Section remembers is read from localStorage, parts/Section.tsx). The first-open
// rule itself is tested with a clean browser, in sections_figures.test.tsx and section_part.test.tsx.

import { expect, onTestFinished, vi } from "vitest";
import { fold, openSections, sections } from "./draw_support";

/** Every Section draws open until `vi.restoreAllMocks()`; anything else kept in the browser reads as it is. */
export function everySectionOpen(): void {
  const real = Storage.prototype.getItem;
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(function (this: Storage, key: string) {
    return key.startsWith("provost.section.") ? "open" : real.call(this, key);
  });
}

/**
 * The same for one test, in a file other pages' tests share: called inside the test, and undone when it ends. The
 * browser's store is stood in for by one that answers "open" for every Section and is otherwise the real one.
 */
export function sectionsOpenHere(): void {
  const real = window.localStorage;
  const open = {
    getItem: (key: string) => (key.startsWith("provost.section.") ? "open" : real.getItem(key)),
    setItem: (key: string, value: string) => real.setItem(key, value),
    removeItem: (key: string) => real.removeItem(key),
    clear: () => real.clear(),
  };
  Object.defineProperty(window, "localStorage", { value: open, configurable: true, writable: true });
  onTestFinished(() => {
    Object.defineProperty(window, "localStorage", { value: real, configurable: true, writable: true });
  });
}

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();

/** A Section's one short fact, by the Section's name, as he reads it (without the dot that parts it from the title). */
export function factOf(root: ParentNode, name: string): string | null {
  const fact = root.querySelector('section.sec[data-section="' + name + '"] .sech .f');
  return fact === null ? null : clean(fact.textContent).replace(/^·\s*/, "");
}

/** The titles of the Sections drawn, in order. */
export function titles(root: ParentNode): string[] {
  return [...root.querySelectorAll("section.sec .sech .t")].map((title) => clean(title.textContent));
}

/** Open every Section that is closed, as he would, one press at a time, and wait for each to be drawn. */
export async function openAll(root: ParentNode): Promise<void> {
  for (const name of sections(root)) {
    if (openSections(root).includes(name)) continue;
    fold(root, name);
    await vi.waitFor(() => expect(openSections(root)).toContain(name));
  }
}

/** Press one Section's header and wait until it is open (or closed). */
export async function foldTo(root: ParentNode, name: string, open: boolean): Promise<void> {
  fold(root, name);
  await vi.waitFor(() => expect(openSections(root).includes(name)).toBe(open));
}
