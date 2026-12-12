// Figures and settings show their sections in order on each tab.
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
import { Whole, expectSectionsVisible, sections } from "./draw_support";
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

async function keepsTheRule<T>(def: PageDef<T>, data: T, address: string, page: string, names: string[], bar: boolean): Promise<void> {
  visit(def, data, address);
  expect(sections(root), address).toEqual(names);
  expectSectionsVisible(root);
  // The old floating heads and tab rows are gone from the content.
  expect(root.querySelector(".ph"), address).toBeNull();
  expect(root.querySelector(".seg"), address).toBeNull();
  expect(root.querySelector(".pbar"), address).toBeNull();
  expect(root.querySelector("#navbar") !== null, address).toBe(bar);
  for (const name of names) window.localStorage.setItem("provost.section." + page + "." + name, "closed");
  visit(def, data, address);
  expectSectionsVisible(root);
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

  it("shows each section's fact and highlights problems in the heading", () => {
    visit(leavingPage, leavingRead(), "/p/lantern/leaving");
    expect(factOf(root, "goes")).toBe("nothing is running");
    expect(factOf(root, "thrashing")).toBe("not thrashing");
    expect(factOf(root, "record")).toBe("up to change 142, 11:58");
    expect(root.querySelector("section.sec .f.loud")).toBeNull();
    // Nothing bounds the spend, and the record cannot be stored: both are highlighted.
    visit(leavingPage, leavingRead({ unbounded: true, record: { ...banner().record, state: "remote_moved" } }), "/p/lantern/leaving");
    expect(factOf(root, "bill")).toBe("no limit is set");
    expect(root.querySelector('section.sec[data-section="bill"] .f.loud')).not.toBeNull();
    expect(root.querySelector('section.sec[data-section="record"] .f.loud')).not.toBeNull();
    // The fact is the figure alone: the full sentence is not repeated in a header.
    expect(recordFact("Record stored on the remote up to change 142, 11:58.")).toBe("up to change 142, 11:58");
    expect(recordFact("On this machine only: no remote is attached.")).toBe("On this machine only: no remote is attached");
  });

  it("keeps the record's own words and the way to History inside 'The record'", async () => {
    visit(leavingPage, leavingRead(), "/p/lantern/leaving");
    expect(root.querySelector("a.rec")).not.toBeNull();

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
  it("shows the form first, followed by the amount and bill", async () => {
    const data = { talk: conversation([say(5, { text: "A date.", level: LANTERN_LINK, outside: true })]), cost: costRead() };
    await keepsTheRule(outsidePage, data, "/p/lantern/outside", "outside", ["give", "gave", "bill"], true);
    expect(tabs()).toEqual(["From outside (on)"]);
    expect(titles(root)).toEqual(["Give something from outside", "What you gave", "The bill"]);
  });
});

describe("variations, side by side", () => {
  it("shows Side by side, the New variation action and the retained variations", async () => {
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
    expect(root.firstElementChild?.matches("section.sec")).toBe(true);
    expect(root.querySelector("section.sec button.secw")).toBeNull();
    expect(clean(root.querySelector(".secr button.addmach")?.textContent)).toBe("+ Add a machine");
    expect(factOf(root, "machines")).toBe("2 · where runs work · 1 other machine beside this one");
  });

  it("shows Tokens and setup links and flags a used link in the heading", async () => {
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

  it("shows the rows behind Velocity without a second control", () => {
    visit(measuresPage, measuresRead(), "/p/lantern?tab=velocity");
    expect(root.querySelector(".card.velocity .rw")).not.toBeNull();
    expect(root.querySelector(".card.velocity details")).toBeNull();
  });
});

describe("the report", () => {
  it("shows the report and the evidence it rests on", async () => {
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

  it("shows each table as one list and explains how to change a row", async () => {
    for (const tab of ["outcomes", "releases", "features", "tasks"]) {
      await keepsTheRule(configurePage, configure(), "/p/lantern/configure?tab=" + tab, "configure", [tab], true);
      expect(root.querySelector("section.sec button.secw"), tab).toBeNull();
      expect(factOf(root, tab), tab).toBe("1");
      expect(clean(root.querySelector("section.sec p.hint")?.textContent), tab).toBe("Change a row here, or say it to the Provost Agent: both change the same rows.");
    }
  });

  it("shows standing and lifted instructions, the standard, DEV and secrets", async () => {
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
