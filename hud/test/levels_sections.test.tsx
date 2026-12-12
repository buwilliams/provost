// Every tab presents its sections and facts together.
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
import { Whole, expectSectionsVisible, sections } from "./draw_support";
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

/** One screen: a level's page on one tab, and the Sections it is to draw, in order. */
interface Screen {
  name: string;
  def: PageDef<never>;
  data: () => unknown;
  path: string;
  search: string;
  sections: string[];
}
const screen = <T,>(s: Omit<Screen, "def" | "data"> & { def: PageDef<T>; data: () => T }) => s as unknown as Screen;
const passes = [{ id: "LOOP-4", launched_ms: 1, landed_ms: 2, tasks_made: 2, tasks_open: 0 }];
const SCREENS: Screen[] = [

  screen({ name: "Product, Runs tab", def: productPage, data: () => productPlace({ runs: [run(7)], terminals: [run(10, { kind: "terminal", task: null })] }), path: "/p/lantern", search: "?tab=runs", sections: ["work", "sessions"] }),
  screen({ name: "Outcome, Outcome tab", def: outcomePage, data: () => outcomePlace({ doc: doc("outcomes/OUT-2.md") }), path: "/p/lantern/o/OUT-2", search: "", sections: ["document"] }),
  screen({ name: "Outcome, Features tab", def: outcomePage, data: () => outcomePlace(), path: "/p/lantern/o/OUT-2", search: "?tab=features", sections: ["features"] }),
  screen({ name: "Outcome, Runs tab", def: outcomePage, data: () => outcomePlace(), path: "/p/lantern/o/OUT-2", search: "?tab=runs", sections: ["runs"] }),
  screen({ name: "Release, Release tab", def: releasePage, data: () => releasePlace({ doc: doc("releases/REL-2.md") }), path: "/p/lantern/r/REL-2", search: "", sections: ["budget", "velocity", "document"] }),
  screen({ name: "Release, Features tab", def: releasePage, data: () => releasePlace(), path: "/p/lantern/r/REL-2", search: "?tab=features", sections: ["features"] }),
  screen({ name: "Release, Runs tab", def: releasePage, data: () => releasePlace(), path: "/p/lantern/r/REL-2", search: "?tab=runs", sections: ["runs"] }),
  screen({ name: "Feature, Feature tab", def: featurePage, data: () => featurePlace({ doc: doc("features/FEA-8.md") }), path: "/p/lantern/f/FEA-8", search: "", sections: ["checks", "document"] }),
  screen({ name: "Feature, Tasks tab", def: featurePage, data: () => featurePlace(), path: "/p/lantern/f/FEA-8", search: "?tab=tasks", sections: ["tasks"] }),
  screen({ name: "Feature, Runs tab", def: featurePage, data: () => featurePlace({ passes }), path: "/p/lantern/f/FEA-8", search: "?tab=runs", sections: ["runs", "passes"] }),
  screen({ name: "Task, Task tab", def: taskPage, data: () => taskPlace(), path: "/p/lantern/t/TSK-6", search: "?f=FEA-8", sections: ["owed"] }),
  screen({ name: "Task, Runs tab", def: taskPage, data: () => taskPlace(), path: "/p/lantern/t/TSK-6", search: "?f=FEA-8&tab=runs", sections: ["runs"] }),
];

const draw = (s: Screen) => render(<Whole def={s.def} data={s.data() as never} route={parse(s.path, s.search)} again={nothing} />, root);

describe("every tab of every level shows all its sections", () => {
  for (const s of SCREENS) {
    it(s.name, () => {
      draw(s);
      expect(sections(root)).toEqual(s.sections);
      expectSectionsVisible(root);
      for (const name of s.sections) {
        const head = root.querySelector('section.sec[data-section="' + name + '"] .sech')!;
        expect(clean(head.querySelector(".f")?.textContent)).not.toBe("");
      }
      // Nothing floats between the bar and the first Section but the thing's own title, and nothing is a card of the old kind.
      if(s.def!==productPage) expect([...root.children].filter(e=>!e.matches(".evidence,.related")).map((e) => (e.tagName === "SECTION" ? "section." + e.className.split(" ")[0] : e.id || e.className))).toEqual(["navbar", "hd", ...s.sections.map(() => "section.sec")]);
      else expect(root.firstElementChild?.className).toBe("productnav");
      expect(root.querySelector(".h2r, .pbar, .seg, p.atwork:not(.parked), .state.work, .rec")).toBeNull();
    });
  }

  it("shows Products directly without a section heading", () => {
    render(<Whole def={productsPage} data={glance([productsRow({ running: 2 })], 0, 2)} route={parse("/", "")} again={nothing} />, root);
    expect(root.querySelector("#navbar")).toBeNull();
    expect(sections(root)).toEqual([]);
    expect(text(".portfolio h1")).toEqual(["Your Products"]);
    expect(root.querySelectorAll(".project a")).toHaveLength(5);
    expect(root.textContent).not.toContain("2 running");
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

  it("the header highlights a failed check", () => {
    const failed = featurePlace({ checks: [{ id: "CHK-5", name: "The full check", kind: "full", passed: false, at_ms: 0, by: "checker", minutes: 3 }] });
    render(<Whole def={featurePage} data={failed} route={parse("/p/lantern/f/FEA-8", "")} again={nothing} />, root);
    expect(text("section.sec#checks .f.loud")).toEqual(["· 1 failed"]);
  });

  it("a parked Feature shows its checks under Parked", () => {
    render(<Whole def={featurePage} data={featurePlace({ thing: feature(8, { status: "parked" }) })} route={parse("/p/lantern/f/FEA-8", "")} again={nothing} />, root);
    expect(sections(root)).toEqual(["parked", "checks", "document"]);
    expect(text('section.sec[data-section="document"] .f')).toEqual(["· none written yet"]);
    expectSectionsVisible(root);
  });

  it("a Products row: only the three loud things of its work are words, each in a few", () => {
    expect(loudWords(productsRow())).toEqual([]);
    expect(loudWords(productsRow({ work: work() }))).toEqual([]);
    expect(loudWords(productsRow({ work: work({ owed: { ready: 1, his: 0, stopped: 0, idle_sessions: 2, last_end_ms: null } }) }))).toEqual(["the last 2 sessions settled nothing"]);
  });
});
