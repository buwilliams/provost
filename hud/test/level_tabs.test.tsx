// One focus per screen (items 247 to 249): the tabs of each of the six levels, in the frame's navigation bar and not
// in the content (item 262), what each tab holds and what it does not, no summary sentence at any level (item 262),
// each page's entries of the one Menu under the condition they stood under on the page, and Zoom in following the
// tab on view. Made-up data only.

import { AgentInView } from "../src/parts/OpenClaude";
import type { AgentShown } from "../src/api";
import { render } from "preact";
import type { ComponentChildren } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Dev, Frame } from "../src/api";
import type { PageDef } from "../src/frame/page";
import { page as featurePage } from "../src/pages/Feature";
import { page as outcomePage } from "../src/pages/Outcome";
import { page as productPage } from "../src/pages/Product";
import { page as productsPage } from "../src/pages/Products";
import { page as releasePage } from "../src/pages/Release";
import { page as taskPage } from "../src/pages/Task";
import { parse } from "../src/router";
import { Whole, expectOneFirst, openSections, sections } from "./draw_support";
import { measuresRead, taking } from "./figures_made_up";
import { banner, glance, productsRow } from "./frame_made_up";
import { FEA9_THING, mainLine, variation } from "./lines_made_up";
import { ask, doc, feature, featurePlace, kernel, needsRead, outcomePlace, productPlace, releasePlace, taskPlace } from "./pages_made_up";
import { ended, run, work } from "./runs_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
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
const hrefs = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.getAttribute("href"));
const nothing = () => {};
const DEV: Dev = { state: "on_dev", address: "https://lantern-dev.example", commit: "9".repeat(40), short: "9999999", asked_ms: null, said: null };
const CHANGED: Frame["changed"] = { total: 6, not_seen: 2, href: "/p/lantern/changed" } as Frame["changed"];

/** One level: its page, a place of it, its address, and its tabs as the plan names them (key, label). */
interface Level<T> {
  name: string;
  def: PageDef<T>;
  data: () => T;
  path: string;
  /** What the address already carries beside the tab (the Feature a Task was come by). */
  query?: string;
  tabs: [string, string][];
}
const level = <T,>(l: Level<T>) => l as unknown as Level<unknown>;
const LEVELS = [
  // The Product's last four tabs are what the banner's cells open (item 273): each is drawn from a read of its own, carried beside the place.
  level({
    name: "Product",
    def: productPage,
    data: () => ({ ...productPlace(), measures: measuresRead(), needs: needsRead([ask(1, { holds: true }), ask(2)]) }),
    path: "/p/lantern",
    tabs: [["product", "Product"], ["outcomes", "Outcomes"], ["releases", "Releases"], ["features", "Features"], ["runs", "Runs"], ["deploy", "Deploy"], ["velocity", "Velocity"], ["pace", "Pace"], ["estimate", "Estimate"], ["needs", "Needs you"]],
  }),
  level({ name: "Outcome", def: outcomePage, data: () => outcomePlace(), path: "/p/lantern/o/OUT-2", tabs: [["outcome", "Outcome"], ["features", "Features"], ["runs", "Runs"]] }),
  level({ name: "Release", def: releasePage, data: () => releasePlace(), path: "/p/lantern/r/REL-2", tabs: [["release", "Release"], ["features", "Features"], ["runs", "Runs"]] }),
  level({ name: "Feature", def: featurePage, data: () => featurePlace(), path: "/p/lantern/f/FEA-8", tabs: [["feature", "Feature"], ["tasks", "Tasks"], ["runs", "Runs"]] }),
  level({ name: "Task", def: taskPage, data: () => taskPlace(), path: "/p/lantern/t/TSK-6", query: "f=FEA-8", tabs: [["task", "Task"], ["runs", "Runs"]] }),
];

/** The address of a tab of a level, with what else the query holds. */
function searchOf(l: Level<unknown>, key: string, more = ""): string {
  const parts = [l.query ?? "", more, key === l.tabs[0]![0] ? "" : "tab=" + key].filter((part) => part !== "");
  return parts.length > 0 ? "?" + parts.join("&") : "";
}
/** The page as the frame draws it: its navigation bar, then its content. */
const draw = (l: Level<unknown>, search: string, data = l.data()) => render(<Whole def={l.def} data={data} route={parse(l.path, search)} again={nothing} />, root);
beforeEach(() => window.localStorage.clear());
/** A page's own entries of the one Menu, drawn alone, as the frame draws them under "Here". */
const menu = <T,>(def: PageDef<T>, data: T, path: string, search = "", at = { again: nothing, close: nothing }) =>
  render(<AgentInView.Provider value={(data as { frame?: { agent?: AgentShown | null } }).frame?.agent ?? null}><div id="menu">{def.menu?.(data, parse(path, search), at) as ComponentChildren}</div></AgentInView.Provider>, root);

describe("the tabs of each level", () => {
  for (const l of LEVELS) {
    it("the " + l.name + ": its tabs as links, the first with no parameter, one on at a time", () => {
      draw(l, searchOf(l, l.tabs[0]![0]));
      expect(text("#navbar .tabs a")).toEqual(l.tabs.map(([, label]) => label));
      expect(hrefs("#navbar .tabs a")).toEqual(l.tabs.map(([key]) => l.path + searchOf(l, key)));
      expect(root.querySelectorAll("[role=tablist]").length).toBe(1);
      for (const [key, label] of l.tabs) {
        draw(l, searchOf(l, key));
        expect(text("#navbar .tabs a.on")).toEqual([label]);
        expect(text("#navbar .tabs a[aria-selected=true]")).toEqual([label]);
      }
      // An unknown tab opens the first; the line in view is kept beside the tab.
      draw(l, "?tab=nothing");
      expect(text("#navbar .tabs a.on")).toEqual([l.tabs[0]![1]]);
      draw(l, searchOf(l, l.tabs[1]![0], "v=4"));
      expect(text("#navbar .tabs a.on")).toEqual([l.tabs[1]![1]]);
      expect(hrefs("#navbar .tabs a").every((href) => href!.includes("v=4"))).toBe(true);
    });

    it("the " + l.name + ": the tabs are in the bar, the title stands on every tab, and no summary sentence or tab row is in the content", () => {
      draw(l, "");
      const head = text(".hd");
      for (const [key] of l.tabs) {
        draw(l, searchOf(l, key));
        expect(text(".hd")).toEqual(head);
        // The summary sentence under the title is gone at every level, and the tabs are not in the content.
        expect(root.querySelector(".pbar, .seg, p.vline, p.looking, .bringline")).toBeNull();
        expect(root.querySelector(".hd-r, a.needs-here, a.changed-here, a.history, a.configure, button.seedev, button.openclaude, button.pause, button.haltall, button.haltmany")).toBeNull();
        // The bar comes first, as the frame mounts it above the page; the title is the content's first part.
        const order = [...root.children].map((e) => e.id || e.className);
        expect(order[0]).toBe("navbar");
        expect(order[1]).toBe("hd");
        // Nothing but tabs at the bar's left; a level with variations of its own has them at its right, the others nothing.
        expect(root.querySelectorAll("#navbar > *").length).toBeLessThanOrEqual(2);
        expect(root.querySelector("#navbar .lines") !== null).toBe(["Product", "Outcome", "Feature"].includes(l.name));
      }
    });

    it("the " + l.name + ": on arriving, with nothing remembered, the first Section of each tab is open and the rest that fold are closed", () => {
      for (const [key] of l.tabs) {
        draw(l, searchOf(l, key));
        expectOneFirst(root);
        render(null, root);
      }
    });
  }

  it("the Product's ten tabs stand in their order, the four the banner's cells open last; each of those draws its own Sections under the Product's title (item 273)", () => {
    const product = LEVELS[0]!;
    draw(product, "");
    expect(text("#navbar .tabs a")).toEqual(["Product", "Outcomes", "Releases", "Features", "Runs", "Deploy", "Velocity", "Pace", "Estimate", "Needs you"]);
    expect(hrefs("#navbar .tabs a").slice(6)).toEqual(["/p/lantern?tab=velocity", "/p/lantern?tab=pace", "/p/lantern?tab=estimate", "/p/lantern?tab=needs"]);
    const head = text(".hd");
    const held: [string, string, string[], string][] = [
      ["velocity", "Velocity", ["velocity"], ".card.velocity"],
      ["pace", "Pace", ["pace"], ".card.pace"],
      ["estimate", "Estimate", ["estimate"], ".card.est"],
      ["needs", "Needs you", ["pauses-work", "pauses-nothing", "yours-to-confirm"], ".needs a.nr"],
    ];
    for (const [key, label, names, part] of held) {
      draw(product, "?tab=" + key);
      expect(text("#navbar .tabs a.on"), key).toEqual([label]);
      expect(text(".hd"), key).toEqual(head);
      expect(sections(root), key).toEqual(names);
      expect(openSections(root), key).toEqual([names[0]]);
      expect(root.querySelector(part), key).not.toBeNull();
      // One focus: nothing of the Product's own first tab is drawn beside it.
      expect(root.querySelector('section.sec[data-section="budget"], section.sec[data-section="vision"]'), key).toBeNull();
      // The variation switch stands in the bar on these tabs too, and the line in view is kept by every tab.
      expect(root.querySelector("#navbar .lines"), key).not.toBeNull();
      render(null, root);
    }
    draw(product, "?v=4&tab=pace");
    expect(hrefs("#navbar .tabs a").slice(6)).toEqual(["/p/lantern?v=4&tab=velocity", "/p/lantern?v=4&tab=pace", "/p/lantern?v=4&tab=estimate", "/p/lantern?v=4&tab=needs"]);
  });

  it("the Product's read asks for the measures only on Velocity, Pace and Estimate, and for what needs him only on Needs you, each beside the place", async () => {
    const asked = async (search: string) => {
      const k = kernel((address) => (address.startsWith("/api/place") ? productPlace() : address.startsWith("/api/measures") ? measuresRead() : address.startsWith("/api/needs") ? needsRead([ask(1)]) : undefined));
      vi.stubGlobal("fetch", k.fetch);
      const data = (await productPage.read(parse("/p/lantern", search))) as { measures?: unknown; needs?: unknown };
      return [[...k.asked].sort(), data.measures !== undefined, data.needs !== undefined];
    };
    expect(await asked("")).toEqual([["/api/place?product=lantern"], false, false]);
    expect(await asked("?tab=runs")).toEqual([["/api/place?product=lantern"], false, false]);
    expect(await asked("?tab=velocity")).toEqual([["/api/measures?product=lantern", "/api/place?product=lantern"], true, false]);
    expect(await asked("?tab=pace")).toEqual([["/api/measures?product=lantern", "/api/place?product=lantern"], true, false]);
    expect(await asked("?tab=estimate")).toEqual([["/api/measures?product=lantern", "/api/place?product=lantern"], true, false]);
    expect(await asked("?tab=needs")).toEqual([["/api/needs?product=lantern", "/api/place?product=lantern"], false, true]);
    // The line in view is asked of both reads.
    expect(await asked("?v=2&tab=pace")).toEqual([["/api/measures?product=lantern&line=2", "/api/place?product=lantern&line=2"], true, false]);
    expect(await asked("?v=2&tab=needs")).toEqual([["/api/needs?product=lantern&line=2", "/api/place?product=lantern&line=2"], false, true]);
  });

  it("the Products stop has no tabs: its list is a Section, with no Configure, no Variations and no halt on the page", () => {
    render(<Whole def={productsPage} data={glance([productsRow({ running: 2, variations_live: 2 })], 0, 2)} route={parse("/", "")} again={nothing} />, root);
    expect(root.querySelector(".seg, [role=tablist], #navbar")).toBeNull();
    expect(text("section.sec .sech .t")).toEqual(["Your Products", "Needs you"]);
    expect(text('section.sec[data-section="products"] .secr .add')).toEqual(["+ New Product", "Bring in an existing Product"]);
    // What stays on the row: its name, how many agents run (to its Runs tab), what changed, and "Open the list".
    expect(text(".strip .name a")).toEqual(["Lantern›"]);
    expect(hrefs(".strip .ql a")).toEqual(["/p/lantern?tab=runs#work", "/p/lantern/changed"]);
    // No sentence of its work, no record line and no link that repeats Needs you (items 262, 263).
    expect(root.querySelector(".strip .rec, .strip .bringline, .strip .onemachine, .strip .state.work")).toBeNull();
    expect(root.querySelector(".strip a[href$='/configure'], .strip a.variations, button.haltmany")).toBeNull();
    expect(text("h1.verdict").length).toBe(1);
    // No lead line over the list: what needs him across the Products is the second Section's fact.
    expect(root.querySelector("p.lede.needsline")).toBeNull();
  });
});

const VELOCITY = "▸Velocity · +0.121 ~ · behind";

describe("what each tab holds, and only that", () => {
  /** The Sections drawn, by name; the headings of the cards not yet Sections; and which of the other parts are on the page. */
  const drawn = () => ({
    sections: sections(root),
    cards: text(".h2r h2"),
    parts: ["#outs", "a.rel", "table.feas", ".card.runs", ".runs.bare", "dl.workstrip", "table.tasks", "table.passes", ".facts", ".budact", "p.asked"].filter((s) => root.querySelector(s) !== null),
  });
  const at = (l: Level<unknown>, key: string, data?: unknown) => {
    draw(l, searchOf(l, key), data ?? l.data());
    return drawn();
  };
  const [product, outcome, release, feat, tsk] = LEVELS as [Level<unknown>, Level<unknown>, Level<unknown>, Level<unknown>, Level<unknown>];

  it("the Product: itself, its Outcomes, its Releases, all its Features, what runs", () => {
    const data = productPlace({ doc: doc("vision.md"), runs: [run(7)], terminals: [run(10, { kind: "terminal", task: null })] });
    expect(at(product, "product", data)).toEqual({ sections: ["budget", "vision", "other-documents"], cards: [], parts: [] });
    // Budget is the first, and so the one open; the documents are closed until he opens them.
    expect(openSections(root)).toEqual(["budget"]);
    expect(text("section.sec .sech .t")).toEqual(["Budget", "Vision", "Other documents"]);
    expect(at(product, "outcomes", data)).toEqual({ sections: ["outcomes"], cards: [], parts: ["#outs"] });
    expect(at(product, "releases", data)).toEqual({ sections: ["releases"], cards: [], parts: ["a.rel"] });
    expect(at(product, "features", data)).toEqual({ sections: ["features"], cards: [], parts: ["table.feas"] });
    // A tab that is one list folds like any other Section (his words: all content sections expand and collapse).
    expect(root.querySelector("section.sec button[aria-expanded]")!.getAttribute("aria-expanded")).toBe("true");
    const runs = at(product, "runs", data);
    expect(runs).toEqual({ sections: ["runs", "sessions"], cards: [], parts: [".runs.bare", "dl.workstrip"] });
    expect(openSections(root)).toEqual(["runs"]);
    expect(root.querySelector("button.allruns")).not.toBeNull();
  });

  it("the Outcome: itself with its variations (item 249), its Features, what ran for them", () => {
    expect(at(outcome, "outcome", outcomePlace({ doc: doc("outcomes/OUT-2.md") }))).toEqual({ sections: ["document"], cards: [], parts: [] });
    expect(root.querySelector("#navbar .lines")).not.toBeNull();
    expect(at(outcome, "features")).toEqual({ sections: ["features"], cards: [], parts: ["table.feas"] });
    expect(text("section.sec .secw")).toEqual(["▾Features · 4 of 6 done · by Release"]);
    expect(at(outcome, "runs")).toEqual({ sections: ["runs"], cards: [], parts: [".runs.bare"] });
    expect(text("section.sec .secw")).toEqual(["▾Runs · of OUT-2, newest first"]);
  });

  it("the Release: Budget and dates as its one act, its Velocity and its document; its Features; what ran for them", () => {
    expect(at(release, "release", releasePlace({ doc: doc("releases/REL-2.md") }))).toEqual({ sections: ["budget", "velocity", "document"], cards: [], parts: [".budact"] });
    expect(text("button")).toEqual(["▾Budget and dates · $699.50 spent of $1,000.00 · 2026-03-11 to 03-30", "Change", VELOCITY, "▸Its document · releases/REL-2.md · changed 03-19"]);
    // Its Velocity, term by term, is a Section like the rest: closed on arriving (levels_sections opens it).
    expect(openSections(root)).toEqual(["budget"]);
    expect(at(release, "features")).toEqual({ sections: ["features"], cards: [], parts: ["table.feas"] });
    expect(at(release, "runs")).toEqual({ sections: ["runs"], cards: [], parts: [".runs.bare"] });
  });

  it("the Feature: itself (parked, variations, latest checks, document); its Tasks; its runs, then its passes", () => {
    expect(at(feat, "feature", featurePlace({ doc: doc("features/FEA-8.md") }))).toEqual({ sections: ["checks", "document"], cards: [], parts: [] });
    expect(openSections(root)).toEqual(["checks"]);
    expect(root.querySelector("#navbar .lines")).not.toBeNull();
    // No line of who is at work floats between the title and the first Section.
    expect(root.querySelector("p.atwork")).toBeNull();
    expect(at(feat, "tasks")).toEqual({ sections: ["tasks"], cards: [], parts: ["table.tasks"] });
    const passes = [{ id: "LOOP-4", launched_ms: 1, landed_ms: 2, tasks_made: 2, tasks_open: 0 }];
    expect(at(feat, "runs", featurePlace({ passes }))).toEqual({ sections: ["runs", "passes"], cards: [], parts: [".runs.bare"] });
    expect(openSections(root)).toEqual(["runs"]);
    expect(text("section.sec[data-section=passes] .f")).toEqual(["· one landed: 2"]);
  });

  it("the Feature, parked: 'Set it building again' is on the Feature tab, and posts as it did", async () => {
    const k = taking(() => ({ status: 200, body: { change: 143 } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    const parked = featurePlace({ thing: feature(8, { status: "parked" }) });
    render(<featurePage.View data={parked} route={parse("/p/lantern/f/FEA-8", "?tab=tasks")} again={again} />, root);
    expect(root.querySelector("p.atwork")).toBeNull();
    render(<featurePage.View data={parked} route={parse("/p/lantern/f/FEA-8", "")} again={again} />, root);
    expect(text("p.atwork.parked b")).toEqual(["Parked"]);
    // It is the first Section of the tab, loud, and the banner's mark "parked" lands on it (#parked).
    expect(root.querySelector("section.sec#parked[data-first=true].open p.atwork.parked")).not.toBeNull();
    expect(text("section.sec#parked .f.loud")).toEqual(["· nothing starts it again by itself"]);
    root.querySelector<HTMLButtonElement>("button.ready")!.click();
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(1));
    expect([k.calls[0]!.url, k.calls[0]!.body]).toEqual(["/api/change", { product: "lantern", thing: "FEA-8", state: "building" }]);
  });

  it("the Task: what is owed, alone (the Tasks beside it are the Feature's Tasks tab); the runs that worked it", () => {
    expect(at(tsk, "task")).toEqual({ sections: ["owed"], cards: [], parts: ["p.asked"] });
    expect(openSections(root)).toEqual(["owed"]);
    expect(at(tsk, "runs")).toEqual({ sections: ["runs"], cards: [], parts: [".runs.bare"] });
  });

  it("a Runs tab of a thing reads the runs of that thing on the line in view, and again when the page is read again", async () => {
    const k = kernel(() => ({ runs: [run(7), ended(5, "finished")], more: false }));
    vi.stubGlobal("fetch", k.fetch);
    render(<releasePage.View data={releasePlace()} route={parse("/p/lantern/r/REL-2", "?v=4&tab=runs")} again={nothing} />, root);
    await vi.waitFor(() => expect(text(".runs.bare td.id")).toEqual(["RUN-7", "RUN-5"]));
    expect(k.asked).toEqual(["/api/runs?product=lantern&line=4&thing=REL-2"]);
    render(<releasePage.View data={releasePlace()} route={parse("/p/lantern/r/REL-2", "?v=4&tab=runs")} again={nothing} />, root);
    await vi.waitFor(() => expect(k.asked.length).toBe(2));
  });
});

describe("the Menu's entries about the place, under the condition each stood under on the page", () => {
  const needing = <T extends { frame: Frame }>(data: T): T => ({ ...data, frame: { ...data.frame, changed: CHANGED, dev: DEV } });

  it("the Product: needs, changed, history, See it on DEV, Open Claude Code here, Pause and the halt", () => {
    menu(productPage, needing(productPlace({ work: work({ running: 1 }) })), "/p/lantern", "?v=2&tab=runs");
    expect(text("#menu [role=menuitem]")).toEqual(["Needs you here · 2", "Changed here · 6, 2 not seen", "History of Lantern"]);
    expect(text("#menu button")).toEqual(["See it on DEV", "Open Claude Code here", "Pause", "Halt everything here"]);
    // With nothing to say, nothing is said: no dim lines.
    const quiet = productPlace();
    quiet.frame.banner = banner({ needs: { ...banner().needs, open: 0 } });
    menu(productPage, quiet, "/p/lantern");
    expect(text("#menu [role=menuitem]")).toEqual(["History of Lantern"]);
    expect(text("#menu button")).toEqual(["Open Claude Code here", "Pause"]);
  });

  it("the Outcome and the Release: needs, changed, history, and the halt while anything runs; no See it on DEV, no Open Claude Code", () => {
    const running = banner({ product: { ...banner().product, running: 1 } });
    const out = needing(outcomePlace());
    out.frame.banner = running;
    menu(outcomePage, out, "/p/lantern/o/OUT-2");
    expect(text("#menu [role=menuitem]")).toEqual(["Needs you here · 1", "Changed here · 6, 2 not seen", "History of OUT-2"]);
    expect(text("#menu button")).toEqual(["Halt what runs here"]);
    const rel = needing(releasePlace({ thing: { ...releasePlace().page.thing, needs: 3 } }));
    rel.frame.banner = running;
    menu(releasePage, rel, "/p/lantern/r/REL-2");
    expect(text("#menu [role=menuitem]")).toEqual(["Needs you here · 3", "Changed here · 6, 2 not seen", "History of REL-2", "Budget and dates"]);
    expect(text("#menu button")).toEqual(["Halt what runs here"]);
  });

  it("the Feature: needs, changed, history, See it on DEV, Open Claude Code here, and the halt while a pass over it is open", () => {
    const passes = [{ id: "LOOP-9", launched_ms: 1, landed_ms: null, tasks_made: 0, tasks_open: 0 }];
    const data = needing(featurePlace({ thing: feature(8, { status: "building", needs: 1 }), runs: [run(7, { kind: "coordinating", task: null })], passes }));
    menu(featurePage, data, "/p/lantern/f/FEA-8", "?tab=tasks");
    expect(text("#menu [role=menuitem]")).toEqual(["Needs you here · 1", "Changed here · 6, 2 not seen", "History of FEA-8"]);
    expect(text("#menu button")).toEqual(["See it on DEV", "Open Claude Code here", "Halt what runs here"]);
  });

  it("the Task: changed and history, See it on DEV and Open Claude Code here; never 'Needs you here'", () => {
    menu(taskPage, needing(taskPlace()), "/p/lantern/t/TSK-6", "?f=FEA-8");
    expect(text("#menu [role=menuitem]")).toEqual(["Changed here · 6, 2 not seen", "History of TSK-6"]);
    expect(text("#menu button")).toEqual(["See it on DEV", "Open Claude Code here"]);
  });

  it("See it on DEV: nothing with no DEV address; a variation not on DEV says so and offers to put it there", () => {
    menu(featurePage, featurePlace(), "/p/lantern/f/FEA-8");
    expect(root.querySelector("#menu button.seedev, #menu .seedev-off")).toBeNull();
    const a = variation(4, "A", FEA9_THING, "Fold each list to one line.", { in_view: true });
    const inLine = featurePlace({ thing: feature(9), lines: [mainLine("/p/lantern/f/FEA-9", { in_view: false }), a] });
    inLine.frame = { ...inLine.frame, line: 4, in_view: a, dev: DEV };
    menu(featurePage, inLine, "/p/lantern/f/FEA-9", "?v=4");
    expect(root.querySelector("#menu button.seedev")).toBeNull();
    expect(text("#menu .seedev-off")).toEqual(["not on DEV · Put it on DEV…"]);
    expect(hrefs("#menu .seedev-off a")).toEqual(["/p/lantern/f/FEA-9?v=4&put=4"]);
  });

  it("an entry that is a link closes the Menu when it is followed", () => {
    const close = vi.fn();
    menu(releasePage, releasePlace(), "/p/lantern/r/REL-2", "", { again: nothing, close });
    for (const link of root.querySelectorAll<HTMLAnchorElement>("#menu a[role=menuitem]")) {
      link.addEventListener("click", (event) => event.preventDefault());
      link.click();
    }
    expect(close).toHaveBeenCalledTimes(root.querySelectorAll("#menu a[role=menuitem]").length);
    expect(close.mock.calls.length).toBe(2);
  });
});

describe("Zoom in follows the tab on view", () => {
  it("at each level: the first row of the tab on view; with no address, of the first tab, as it was", () => {
    const down = <T,>(def: PageDef<T>, data: T, path: string, search: string) => def.first?.(data, parse(path, search)) ?? null;
    const product = productPlace({ runs: [run(7)] });
    expect(["", "?tab=outcomes", "?tab=releases", "?tab=features", "?tab=runs", "?v=2&tab=releases"].map((s) => down(productPage, product, "/p/lantern", s))).toEqual(["/p/lantern/o/OUT-1", "/p/lantern/o/OUT-1", "/p/lantern/r/REL-1", "/p/lantern/f/FEA-7", "/p/lantern/run/RUN-7", "/p/lantern/r/REL-1"]);
    expect(["", "?tab=features", "?tab=runs"].map((s) => down(outcomePage, outcomePlace(), "/p/lantern/o/OUT-2", s))).toEqual(["/p/lantern/f/FEA-3", "/p/lantern/f/FEA-3", null]);
    expect(["", "?tab=features", "?tab=runs"].map((s) => down(releasePage, releasePlace(), "/p/lantern/r/REL-2", s))).toEqual(["/p/lantern/f/FEA-7", "/p/lantern/f/FEA-7", null]);
    const fea = featurePlace({ runs: [run(7)] });
    expect(["", "?tab=tasks", "?tab=runs"].map((s) => down(featurePage, fea, "/p/lantern/f/FEA-8", s))).toEqual(["/p/lantern/t/TSK-6?f=FEA-8", "/p/lantern/t/TSK-6?f=FEA-8", "/p/lantern/run/RUN-7"]);
    expect([productPage.first?.(product), outcomePage.first?.(outcomePlace()), releasePage.first?.(releasePlace()), featurePage.first?.(fea)]).toEqual(["/p/lantern/o/OUT-1", "/p/lantern/f/FEA-3", "/p/lantern/f/FEA-7", "/p/lantern/t/TSK-6?f=FEA-8"]);
    expect(taskPage.first).toBeUndefined();
  });
});
