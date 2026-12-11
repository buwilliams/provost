// The six levels, Section by Section (items 262, 263): on each tab the sections that are there, the first open and
// the rest closed in a clean browser, and what he opens or closes kept for the next visit, per level and not per
// thing. The Products stop is one list and has no Section. Made-up data only.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PageDef } from "../src/frame/page";
import { CHECKS, atWorkFact, checksFact, page as featurePage, passesFact } from "../src/pages/Feature";
import { page as outcomePage } from "../src/pages/Outcome";
import { page as productPage } from "../src/pages/Product";
import { loudWords, page as productsPage } from "../src/pages/Products";
import { page as releasePage } from "../src/pages/Release";
import { page as taskPage } from "../src/pages/Task";
import { parse } from "../src/router";
import { Whole, expectOneFirst, fold, openSections, sections } from "./draw_support";
import { glance, productsRow } from "./frame_made_up";
import { doc, feature, featurePlace, kernel, outcomePlace, productPlace, releasePlace, taskPlace } from "./pages_made_up";
import { run, work } from "./runs_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  window.localStorage.clear();
  // A Runs tab and a document read by themselves: nothing has run, and no document is found.
  vi.stubGlobal("fetch", kernel((address) => (address.startsWith("/api/runs") ? { runs: [], more: false } : undefined)).fetch);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));
const nothing = () => {};

/** One screen: a level's page on one tab, and the Sections it is to draw, in order; `folds` are those with a control. */
interface Screen {
  name: string;
  def: PageDef<never>;
  data: () => unknown;
  path: string;
  search: string;
  sections: string[];
  folds: string[];
}
const screen = <T,>(s: Omit<Screen, "def" | "data"> & { def: PageDef<T>; data: () => T }) => s as unknown as Screen;
const passes = [{ id: "LOOP-4", launched_ms: 1, landed_ms: 2, tasks_made: 2, tasks_open: 0 }];
const SCREENS: Screen[] = [
  screen({ name: "Product, Product tab", def: productPage, data: () => productPlace({ doc: doc("vision.md") }), path: "/p/lantern", search: "", sections: ["budget", "vision", "other-documents"], folds: ["budget", "vision", "other-documents"] }),
  screen({ name: "Product, Outcomes tab", def: productPage, data: () => productPlace(), path: "/p/lantern", search: "?tab=outcomes", sections: ["outcomes"], folds: ["outcomes"] }),
  screen({ name: "Product, Releases tab", def: productPage, data: () => productPlace(), path: "/p/lantern", search: "?tab=releases", sections: ["releases"], folds: ["releases"] }),
  screen({ name: "Product, Features tab", def: productPage, data: () => productPlace(), path: "/p/lantern", search: "?tab=features", sections: ["features"], folds: ["features"] }),
  screen({ name: "Product, Runs tab", def: productPage, data: () => productPlace({ runs: [run(7)], terminals: [run(10, { kind: "terminal", task: null })] }), path: "/p/lantern", search: "?tab=runs", sections: ["runs", "sessions"], folds: ["runs", "sessions"] }),
  screen({ name: "Outcome, Outcome tab", def: outcomePage, data: () => outcomePlace({ doc: doc("outcomes/OUT-2.md") }), path: "/p/lantern/o/OUT-2", search: "", sections: ["document"], folds: ["document"] }),
  screen({ name: "Outcome, Features tab", def: outcomePage, data: () => outcomePlace(), path: "/p/lantern/o/OUT-2", search: "?tab=features", sections: ["features"], folds: ["features"] }),
  screen({ name: "Outcome, Runs tab", def: outcomePage, data: () => outcomePlace(), path: "/p/lantern/o/OUT-2", search: "?tab=runs", sections: ["runs"], folds: ["runs"] }),
  screen({ name: "Release, Release tab", def: releasePage, data: () => releasePlace({ doc: doc("releases/REL-2.md") }), path: "/p/lantern/r/REL-2", search: "", sections: ["budget", "velocity", "document"], folds: ["budget", "velocity", "document"] }),
  screen({ name: "Release, Features tab", def: releasePage, data: () => releasePlace(), path: "/p/lantern/r/REL-2", search: "?tab=features", sections: ["features"], folds: ["features"] }),
  screen({ name: "Release, Runs tab", def: releasePage, data: () => releasePlace(), path: "/p/lantern/r/REL-2", search: "?tab=runs", sections: ["runs"], folds: ["runs"] }),
  screen({ name: "Feature, Feature tab", def: featurePage, data: () => featurePlace({ doc: doc("features/FEA-8.md") }), path: "/p/lantern/f/FEA-8", search: "", sections: ["checks", "document"], folds: ["checks", "document"] }),
  screen({ name: "Feature, Tasks tab", def: featurePage, data: () => featurePlace(), path: "/p/lantern/f/FEA-8", search: "?tab=tasks", sections: ["tasks"], folds: ["tasks"] }),
  screen({ name: "Feature, Runs tab", def: featurePage, data: () => featurePlace({ passes }), path: "/p/lantern/f/FEA-8", search: "?tab=runs", sections: ["runs", "passes"], folds: ["runs", "passes"] }),
  screen({ name: "Task, Task tab", def: taskPage, data: () => taskPlace(), path: "/p/lantern/t/TSK-6", search: "?f=FEA-8", sections: ["owed"], folds: ["owed"] }),
  screen({ name: "Task, Runs tab", def: taskPage, data: () => taskPlace(), path: "/p/lantern/t/TSK-6", search: "?f=FEA-8&tab=runs", sections: ["runs"], folds: ["runs"] }),
];

const draw = (s: Screen) => render(<Whole def={s.def} data={s.data() as never} route={parse(s.path, s.search)} again={nothing} />, root);

describe("every tab of every level is Sections, the first open on arriving", () => {
  for (const s of SCREENS) {
    it(s.name + ": its Sections, the first open and the rest closed in a clean browser; what he opens or closes is kept for the next visit", async () => {
      draw(s);
      expect(sections(root)).toEqual(s.sections);
      // Each is one header line with its name and one short fact; one that folds has a real button that says whether it is open.
      for (const name of s.sections) {
        const head = root.querySelector('section.sec[data-section="' + name + '"] .sech')!;
        expect(clean(head.querySelector(".t")?.textContent)).not.toBe("");
        expect(clean(head.querySelector(".f")?.textContent)).not.toBe("");
        expect(head.querySelector("button[aria-expanded]") !== null).toBe(s.folds.includes(name));
      }
      expectOneFirst(root);
      expect(openSections(root).filter((name) => s.folds.includes(name))).toEqual(s.folds.slice(0, 1));
      // Nothing floats between the bar and the first Section but the thing's own title, and nothing is a card of the old kind.
      expect([...root.children].map((e) => (e.tagName === "SECTION" ? "section." + e.className.split(" ")[0] : e.id || e.className))).toEqual(["navbar", "hd", ...s.sections.map(() => "section.sec")]);
      expect(root.querySelector(".h2r, .pbar, .seg, p.atwork:not(.parked), .state.work, .rec")).toBeNull();
      if (s.folds.length === 0) return;

      // He opens the last that is closed (or, where there is only one, closes it): it changes at once.
      const one = s.folds[s.folds.length - 1]!;
      const wasOpen = openSections(root).includes(one);
      fold(root, one);
      await vi.waitFor(() => expect(openSections(root).includes(one)).toBe(!wasOpen));
      const after = openSections(root);
      // A second visit: the page drawn again from nothing stands as he left it.
      render(null, root);
      draw(s);
      expect(openSections(root)).toEqual(after);
    });
  }

  it("what he chose is kept per level and section name, not per thing: another Feature's document is open too", async () => {
    const first = SCREENS.find((s) => s.name === "Feature, Feature tab")!;
    draw(first);
    fold(root, "document");
    await vi.waitFor(() => expect(openSections(root)).toEqual(["checks", "document"]));
    render(null, root);
    render(<Whole def={featurePage} data={featurePlace({ thing: feature(9), doc: doc("features/FEA-9.md") })} route={parse("/p/lantern/f/FEA-9", "")} again={nothing} />, root);
    expect(openSections(root)).toEqual(["checks", "document"]);
    // And an Outcome's document, a section of the same name at another level, is as it was: open, being its first.
    expect(window.localStorage.getItem("provost.section.feature.document")).toBe("open");
    expect(window.localStorage.getItem("provost.section.outcome.document")).toBeNull();
  });

  it("the Products stop is Sections too: 'Your Products' open on arriving and 'Needs you' closed under it; no bar, and no sentence or record line in a row", () => {
    render(<Whole def={productsPage} data={glance([productsRow({ running: 2 })], 0, 2)} route={parse("/", "")} again={nothing} />, root);
    expect(root.querySelector("#navbar")).toBeNull();
    expect(sections(root)).toEqual(["products", "needs"]);
    expect(openSections(root)).toEqual(["products"]);
    expectOneFirst(root);
    expect(root.querySelector(".h2r")).toBeNull();
    expect(root.querySelectorAll("section.sec button.secw[aria-expanded]").length).toBe(2);
    expect(root.querySelector(".strip .state.work, .strip .rec, .strip .bringline, .strip .onemachine")).toBeNull();
    expect(text(".strip .ql a")).toEqual(["2 running", "Changed: " + productsRow().changed.total + ", " + productsRow().changed.not_seen + " not seen"]);
  });
});

describe("the short facts of the levels' Sections", () => {
  it("a Feature: its latest checks, who is at work on it, and which way its passes go", () => {
    const check = (passed: boolean) => ({ id: "CHK-1", name: "x", kind: "full" as const, passed, at_ms: 0, by: "checker", minutes: null });
    expect(checksFact([])).toBe("none has run");
    expect(checksFact([check(true), check(true)])).toBe("2 passed");
    expect(checksFact([check(false)])).toBe("1 failed");
    expect(checksFact([check(true), check(true), check(true), check(false)])).toBe("3 passed, 1 failed");
    expect(passesFact([])).toBe("none yet");
    expect(passesFact([{ id: "LOOP-1", launched_ms: 1, landed_ms: 2, tasks_made: 0, tasks_open: 0 }])).toBe("converged: 0");
    expect(atWorkFact(featurePlace().page, "loop", "UTC")).toBe("none at work");
    expect(atWorkFact(featurePlace({ thing: feature(8, { status: "planned" }) }).page, "loop", "UTC")).toBe("no agent at work now");
    expect(CHECKS).toBe("checks");
  });

  it("a failed check is loud in the header, open or closed", () => {
    const failed = featurePlace({ checks: [{ id: "CHK-5", name: "The full check", kind: "full", passed: false, at_ms: 0, by: "checker", minutes: 3 }] });
    render(<Whole def={featurePage} data={failed} route={parse("/p/lantern/f/FEA-8", "")} again={nothing} />, root);
    expect(text("section.sec#checks .f.loud")).toEqual(["· 1 failed"]);
  });

  it("a parked Feature: 'Parked' is the first Section and the one open; its checks are closed under it", () => {
    render(<Whole def={featurePage} data={featurePlace({ thing: feature(8, { status: "parked" }) })} route={parse("/p/lantern/f/FEA-8", "")} again={nothing} />, root);
    // It has no document: that is said by a Section of its own, closed, not by leaving the screen short.
    expect(sections(root)).toEqual(["parked", "checks", "document"]);
    expect(text('section.sec[data-section="document"] .f')).toEqual(["· none written yet"]);
    expect(openSections(root)).toEqual(["parked"]);
    expectOneFirst(root);
  });

  it("a Products row: only the three loud things of its work are words, each in a few", () => {
    expect(loudWords(productsRow())).toEqual([]);
    expect(loudWords(productsRow({ work: work() }))).toEqual([]);
    expect(loudWords(productsRow({ work: work({ owed: { ready: 1, his: 0, stopped: 0, idle_sessions: 2, last_end_ms: null } }) }))).toEqual(["the last 2 sessions settled nothing"]);
  });
});
