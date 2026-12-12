// The pages of figures and settings, drawn as Sections (item 262): Leaving, Limits, Cost, From outside, Variations,
// Machines, Tokens, Measures, Report and Configure. For each page and each of its tabs: its tabs are in the
// navigation bar and nothing stands between the bar and the first Section; its Sections are there in order; on a
// clean browser the first is open and the rest are closed; one he opens is still open on a second visit.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Configure, PlaceAt } from "../src/api";
import type { PageDef } from "../src/frame/page";
import { page as configurePage } from "../src/pages/Configure";
import { page as costPage } from "../src/pages/Cost";
import { page as leavingPage, recordFact } from "../src/pages/Leaving";
import { page as limitsPage } from "../src/pages/Limits";
import { page as machinesPage } from "../src/pages/Machines";
import { measuresPage } from "./draw_support";
import { page as outsidePage } from "../src/pages/Outside";
import { page as reportPage } from "../src/pages/Report";
import { page as tokensPage } from "../src/pages/Tokens";
import { page as variationsPage } from "../src/pages/Variations";
import { parse } from "../src/router";
import { Whole, expectOneFirst, fold, openSections, sections } from "./draw_support";
import { costRead, measuresRead, reportRead, token } from "./figures_made_up";
import { LANTERN, PRODUCTS, T0, banner, frame, glance, productsRow } from "./frame_made_up";
import { leavingRead, machine } from "./leaving_made_up";
import { factOf, titles } from "./open_support";
import { feature, outcome, release, task } from "./pages_made_up";
import { LANTERN_LINK, conversation, kernelOf, say } from "./speak_made_up";
import { FEA9_COMPARE, column, feaA, feaB, feaBase, featureCompare, featureStanding, outcomeCompare } from "./variations_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  window.localStorage.clear();
});
afterEach(() => {
  render(null, root);
  root.remove();
  window.localStorage.clear();
  window.history.replaceState(null, "", "/");
  vi.unstubAllGlobals();
});

const tick = () => new Promise((done) => setTimeout(done, 0));
const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const tabs = () => [...root.querySelectorAll('#navbar .tabs a[role="tab"]')].map((a) => clean(a.textContent) + (a.getAttribute("aria-selected") === "true" ? " (on)" : ""));

/** One screen drawn as the frame mounts it: the bar the page's `nav` gives, then its View. */
function visit<T>(def: PageDef<T>, data: T, address: string): void {
  const [path, query] = address.split("?");
  window.history.replaceState(null, "", address);
  render(null, root);
  render(<Whole def={def} data={data} route={parse(path!, query !== undefined ? "?" + query : "")} />, root);
}

/**
 * The rule every screen keeps: its Sections in order; on a clean browser the first is open and the others closed;
 * nothing floats between the bar (or the page's title) and the first Section; and a closed one, opened, is open on
 * a second visit, kept under the page's name and its own.
 */
async function keepsTheRule<T>(def: PageDef<T>, data: T, address: string, page: string, names: string[], bar: boolean): Promise<void> {
  visit(def, data, address);
  expect(sections(root), address).toEqual(names);
  expectOneFirst(root);
  const folding = [...root.querySelectorAll("section.sec")].map((section) => section.getAttribute("data-section")!);
  expect(openSections(root).filter((name) => folding.includes(name)), address).toEqual(folding.slice(0, names[0] === folding[0] ? 1 : 0));
  // The old floating heads and tab rows are gone from the content.
  expect(root.querySelector(".ph"), address).toBeNull();
  expect(root.querySelector(".seg"), address).toBeNull();
  expect(root.querySelector(".pbar"), address).toBeNull();
  expect(root.querySelector("#navbar") !== null, address).toBe(bar);
  // Every Section that folds has a real button that says whether it is open.
  for (const section of root.querySelectorAll("section.sec")) {
    const button = section.querySelector("h2.sech > button.secw");
    expect(button?.getAttribute("aria-expanded"), address).toBe(section.classList.contains("open") ? "true" : "false");
  }
  const closed = folding.find((name) => !openSections(root).includes(name));
  if (closed === undefined) return;
  fold(root, closed);
  await tick();
  expect(openSections(root), address).toContain(closed);
  expect(window.localStorage.getItem("provost.section." + page + "." + closed)).toBe("open");
  // A second visit: it is still open, and the first is as it was.
  visit(def, data, address);
  expect(openSections(root), address).toContain(closed);
  expect(openSections(root), address).toContain(names[0]);
  // Closed again, it stays closed.
  fold(root, closed);
  await tick();
  visit(def, data, address);
  expect(openSections(root), address).not.toContain(closed);
}

describe("Leaving", () => {
  it("is the verdict, then six Sections: what goes on is open, and where the work stands is figures inside it, with no sentence", async () => {
    await keepsTheRule(leavingPage, leavingRead(), "/p/lantern/leaving", "leaving", ["goes", "stops", "bill", "thrashing", "rather", "record"], true);
    window.localStorage.clear();
    visit(leavingPage, leavingRead(), "/p/lantern/leaving");
    expect(tabs()).toEqual(["Leaving (on)"]);
    // The verdict is the page's title: the first Section follows it at once.
    expect(root.children[1]?.matches("h1.verdict")).toBe(true);
    expect(root.children[2]?.matches('section.sec[data-section="goes"]')).toBe(true);
    // No sentence of the work is said on any page, this one included (item 262): its facts are small figures.
    expect(root.querySelector("p.lede")).toBeNull();
    expect(root.querySelector('section.sec[data-section="goes"] dl.workstrip')).not.toBeNull();
    expect(root.textContent).not.toMatch(/Nothing is running\. \d+ Feature|nothing starts (it|them) again by itself|the rest goes on/);
    expect(titles(root)).toEqual(["What goes on", "What would stop it", "The bill", "Thrashing", "If you would rather it worked while you are away", "The record"]);
  });

  it("says each Section's one short fact on its header line, closed or open, and trouble loud", () => {
    visit(leavingPage, leavingRead(), "/p/lantern/leaving");
    expect(factOf(root, "goes")).toBe("nothing is running");
    expect(factOf(root, "thrashing")).toBe("not thrashing");
    expect(factOf(root, "record")).toBe("up to change 142, 11:58");
    expect(root.querySelector("section.sec .f.loud")).toBeNull();
    // Nothing bounds the spend, and the record cannot be stored: both are loud while their Sections are closed.
    visit(leavingPage, leavingRead({ unbounded: true, record: { ...banner().record, state: "remote_moved" } }), "/p/lantern/leaving");
    expect(factOf(root, "bill")).toBe("no limit is set");
    expect(root.querySelector('section.sec[data-section="bill"] .f.loud')).not.toBeNull();
    expect(root.querySelector('section.sec.closed[data-section="record"] .f.loud')).not.toBeNull();
    // The fact is the figure alone: the full sentence is not repeated in a header.
    expect(recordFact("Record stored on the remote up to change 142, 11:58.")).toBe("up to change 142, 11:58");
    expect(recordFact("On this machine only: no remote is attached.")).toBe("On this machine only: no remote is attached");
  });

  it("keeps the record's own words and the way to History inside 'The record'", async () => {
    visit(leavingPage, leavingRead(), "/p/lantern/leaving");
    expect(root.querySelector("a.rec")).toBeNull();
    fold(root, "record");
    await tick();
    expect(clean(root.querySelector('section.sec[data-section="record"] a.rec')?.textContent)).toBe("Record stored on the remote up to change 142, 11:58. ›");
    expect(root.querySelector('section.sec[data-section="record"] a.rec')?.getAttribute("href")).toBe("/p/lantern/history");
  });
});

describe("Limits", () => {
  it("is four Sections, the stretch away open, each with its figure on its header line", async () => {
    await keepsTheRule(limitsPage, leavingRead(), "/p/lantern/limits", "limits", ["stretch", "each", "budgets", "fixed"], true);
    window.localStorage.clear();
    visit(limitsPage, leavingRead(), "/p/lantern/limits");
    expect(tabs()).toEqual(["Limits (on)"]);
    expect(factOf(root, "stretch")).toBe("no limit set");
    expect(factOf(root, "each")).toMatch(/^silent \d+ min before stalled$/);
    expect(factOf(root, "fixed")).toBe("sessions closed after 30 idle min");
  });

  it("says that nothing can be changed inside the first Section, and on its header line, where the record can only be read", () => {
    visit(limitsPage, leavingRead({ record: { ...banner().record, read_only: true } }), "/p/lantern/limits");
    expect(factOf(root, "stretch")).toBe("read only");
    expect(clean(root.querySelector('section.sec[data-section="stretch"] p.err')?.textContent)).toBe("This Product's record can only be read now, so no limit can be changed here.");
  });
});

describe("the cost figure", () => {
  it("has its tabs in the bar; giving a figure is the first Section of the first tab, his last figure the second", async () => {
    await keepsTheRule(costPage, costRead(), "/p/lantern/cost", "cost", ["give", "last"], true);
    expect(tabs()).toEqual(["Last figure (on)", "What it comes to", "Budgets"]);
    expect(factOf(root, "last")).toBe("$596.00, as of 03-18 12:00");
  });

  it("draws one Section on each other tab, open; the old address of the machines leads to the Deploy tab", async () => {
    await keepsTheRule(costPage, costRead(), "/p/lantern/cost?tab=comes", "cost", ["comes"], true);
    await keepsTheRule(costPage, costRead(), "/p/lantern/cost?tab=budgets", "cost", ["budgets"], true);
    // The machines are no tab of the cost figure now: they are a Section of the Product's Deploy tab, and the
    // address they had goes straight there with no page of its own.
    visit(costPage, costRead({ machines: [] }), "/p/lantern/cost?tab=machines");
    await vi.waitFor(() => expect(window.location.pathname + window.location.search + window.location.hash).toBe("/p/lantern?tab=deploy#machines"));
    expect(sections(root)).toEqual([]);
  });
});

describe("from outside", () => {
  it("is the box first, open; what he gave and the bill are closed until he opens them", async () => {
    const data = { talk: conversation([say(5, { text: "A date.", level: LANTERN_LINK, outside: true })]), cost: costRead() };
    await keepsTheRule(outsidePage, data, "/p/lantern/outside", "outside", ["give", "gave", "bill"], true);
    expect(tabs()).toEqual(["From outside (on)"]);
    expect(titles(root)).toEqual(["Give something from outside", "What you gave", "The bill"]);
  });
});

describe("variations, side by side", () => {
  it("is 'Side by side' open, with '+ New variation' on its header line; what is kept and what is lower down are closed", async () => {
    const kept = featureCompare([column(feaBase(), featureStanding()), column(feaA(), featureStanding()), column(feaB({ state: "set_aside", set_aside_ms: T0 }), featureStanding())]);
    await keepsTheRule(variationsPage, kept, FEA9_COMPARE, "variations", ["side-by-side", "kept"], true);
    expect(tabs()).toEqual(["Variations (on)"]);
    expect(clean(root.querySelector('section.sec[data-section="side-by-side"] .secr button.newvar')?.textContent)).toBe("+ New variation");
    window.localStorage.clear();
    await keepsTheRule(variationsPage, outcomeCompare(), "/p/lantern/variations?of=OUT-3", "variations", ["side-by-side", "below"], true);
  });
});

describe("machines and tokens, which stand apart from any Product", () => {
  const GLANCE: PlaceAt<"products"> = glance([productsRow()], 0);

  it("Machines is one list: a header line with its count and '+ Add a machine', and no control, bar or head", async () => {
    await keepsTheRule(machinesPage, { machines: [machine(0), machine(2, { name: "the loft" })], glance: GLANCE }, "/machines", "machines", ["machines"], false);
    expect(root.firstElementChild?.matches("section.sec.open")).toBe(true);
    expect(root.querySelector("section.sec button.secw")!.getAttribute("aria-expanded")).toBe("true");
    expect(clean(root.querySelector(".secr button.addmach")?.textContent)).toBe("+ Add a machine");
    expect(factOf(root, "machines")).toBe("2 · where runs work · 1 other machine beside this one");
  });

  it("Tokens is the list, open, then the setup links, closed, loud on their header line when one was used", async () => {
    const setup_links = [{ made_ms: T0, used_ms: T0 + 60000, good_until_ms: null }];
    await keepsTheRule(tokensPage, { tokens: [token(1)], glance: GLANCE, setup_links }, "/tokens", "tokens", ["tokens", "setup-links"], false);
    expect(factOf(root, "setup-links")).toBe("1 · 1 used");
    expect(root.querySelector('section.sec[data-section="setup-links"] .f.loud')).not.toBeNull();
    window.localStorage.clear();
    await keepsTheRule(tokensPage, { tokens: [token(1)], glance: GLANCE }, "/tokens", "tokens", ["tokens"], false);
  });
});

describe("the measures", () => {
  it("has one Section on each tab, open, with the figure on its header line", async () => {
    // Each is a tab of the Product (item 273): the bar is the Product's, and the tab's body has none of its own.
    await keepsTheRule(measuresPage, measuresRead(), "/p/lantern?tab=velocity", "measures", ["velocity"], false);
    expect(factOf(root, "velocity")).toBe("+0.116 ~ · behind");
    // "~" says what it means on itself.
    expect(root.querySelector('section.sec[data-section="velocity"] .sech abbr.approx')?.getAttribute("title")).toMatch(/^about: /);
    await keepsTheRule(measuresPage, measuresRead(), "/p/lantern?tab=pace", "measures", ["pace"], false);
    await keepsTheRule(measuresPage, measuresRead(), "/p/lantern?tab=estimate", "measures", ["estimate"], false);
    expect(titles(root)).toEqual(["Estimate for completion"]);
  });

  it("can be closed, and stays closed on a second visit", async () => {
    visit(measuresPage, measuresRead(), "/p/lantern?tab=velocity");
    fold(root, "velocity");
    await tick();
    expect(openSections(root)).toEqual([]);
    visit(measuresPage, measuresRead(), "/p/lantern?tab=velocity");
    expect(openSections(root)).toEqual([]);
    expect(root.querySelector(".card.velocity")).toBeNull();
  });
});

describe("the report", () => {
  it("is the report, open, and what it rests on, closed", async () => {
    await keepsTheRule(reportPage, reportRead(), "/p/lantern/report", "report", ["report", "rests"], true);
    expect(tabs()).toEqual(["Report (on)"]);
    expect(factOf(root, "rests")).toBe("your figure of 03-18 12:00");
  });
});

describe("Configure", () => {
  function configure(over: Partial<Configure> = {}): Configure {
    return {
      frame: frame([PRODUCTS, LANTERN]),
      product: { id: "lantern", name: "Lantern", text: "A made-up reading-list app.", remote: null, main_branch: "main", rev: 4 },
      budget: { cap_cents: 100000, capped: ["REL-2"], spent: banner().spent, starts: "2026-03-01", due: "2026-03-30" },
      releases: [{ ...release(2, { name: "Shelves", current: true }), rev: 5 }],
      outcomes: [{ ...outcome(2, { name: "Sharing", features_done: 4, features_total: 6 }), rev: 1 }],
      features: [{ ...feature(9, { name: "Invite a reader by name", status: "building" }), rev: 7 }],
      tasks: [{ ...task(6, { name: "Comments under a shared book" }), features: ["FEA-9"], rev: 3 }],
      stands: [{ id: "STD-1", kind: "how", text: "Never ship a red button.", state: "stands", thing: LANTERN_LINK, ask_kind: null, words: null, made_ms: T0, changed_ms: null, doc: null }],
      lifted: [{ id: "STD-2", kind: "how", text: "Use blue for links.", state: "lifted", thing: LANTERN_LINK, ask_kind: null, words: null, made_ms: T0, changed_ms: T0, doc: null }],
      standard: { loop_minutes: 60 },
      secrets: [],
      dev: { address: null, commit_at: null },
      ...over,
    };
  }

  it("has its seven tabs in the bar, each list with its count; Budget and dates is three Sections, the Product open", async () => {
    await keepsTheRule(configurePage, configure(), "/p/lantern/configure", "configure", ["product", "by-release", "delete"], true);
    expect(tabs()).toEqual(["Budget and dates (on)", "Outcomes1", "Releases1", "Features1", "Tasks1", "Standing instructions1", "Documents"]);
    expect(factOf(root, "product")).toBe("$699.50 ~ spent");
    expect(factOf(root, "delete")).toBe("cannot be taken back");
  });

  it("draws each table as one list that folds like any Section, and says how a row is changed inside it", async () => {
    for (const tab of ["outcomes", "releases", "features", "tasks"]) {
      await keepsTheRule(configurePage, configure(), "/p/lantern/configure?tab=" + tab, "configure", [tab], true);
      expect(root.querySelector("section.sec.open button.secw")?.getAttribute("aria-expanded"), tab).toBe("true");
      expect(factOf(root, tab), tab).toBe("1");
      expect(clean(root.querySelector("section.sec p.hint")?.textContent), tab).toBe("Change a row here, or say it to the Provost Agent: both change the same rows.");
    }
  });

  it("Standing instructions: what stands is open; what was lifted, and the standard, DEV and secrets, are closed", async () => {
    await keepsTheRule(configurePage, configure(), "/p/lantern/configure?tab=stands", "configure", ["stands", "lifted", "ones"], true);
    expect(titles(root)).toEqual(["Standing instructions", "Lifted", "The standard, DEV and secrets"]);
    window.localStorage.clear();
    await keepsTheRule(configurePage, configure({ lifted: [] }), "/p/lantern/configure?tab=stands", "configure", ["stands", "ones"], true);
  });

  it("Documents is one Section, open, that lists the documents once it is drawn", async () => {
    kernelOf({ "GET /api/docs": () => ({ docs: [] }) });
    await keepsTheRule(configurePage, configure(), "/p/lantern/configure?tab=documents", "configure", ["documents"], true);
    expect(titles(root)).toEqual(["Documents"]);
  });
});
