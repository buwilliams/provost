// Configure: each tab drawn from made-up rows, and each plain edit of his sent as the contract's change.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Whole, sections } from "./draw_support";
import { titles } from "./open_support";
import type { Configure, StandingRow } from "../src/api";
import { page as configurePage, releaseNote, releaseSpent, tabOf } from "../src/pages/Configure";
import { parse } from "../src/router";
import { useOpenRow } from "../src/frame/about";
import { page as productPage } from "../src/pages/Product";
import { LANTERN, PRODUCTS, T0, banner, frame } from "./frame_made_up";
import { feature, outcome, productPlace, release, task } from "./pages_made_up";
import { LANTERN_LINK, kernelOf, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {

  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.replaceState(null, "", "/p/lantern/configure");
});
afterEach(() => {
  vi.restoreAllMocks();
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string, within: ParentNode = root) => [...within.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const tick = () => new Promise((done) => setTimeout(done, 0));
const sent = (calls: Called[]) => calls.map((call) => [call.path, call.body]);
const OK = { change: 150 };
const STALE = { status: 409, body: { error: { code: "stale", message: "FEA-9 has changed since it was read.", detail: { current: {} } } } };

function stand(n: number, over: Partial<StandingRow> = {}): StandingRow {
  return { id: "STD-" + n, kind: "how", text: "Never ship a red button.", state: "stands", thing: LANTERN_LINK, ask_kind: null, words: { say: "SAY-2", text: "From now on, never ship a red button.", said_ms: T0 - 3600000 }, made_ms: T0 - 3540000, changed_ms: null, doc: null, ...over };
}

function configure(over: Partial<Configure> = {}): Configure {
  return {
    frame: frame([PRODUCTS, LANTERN]),
    product: { id: "lantern", name: "Lantern", text: "A made-up reading-list app.", remote: null, main_branch: "main", rev: 4 },
    budget: { cap_cents: 100000, capped: ["REL-2"], spent: banner().spent, starts: "2026-03-01", due: "2026-03-30" },
    releases: [
      { ...release(1, { name: "First light", state: "met", starts: "2026-03-01", due: "2026-03-10", cap_cents: 40000, spent_cents: 32000, spent_whole_cents: 32000 }), rev: 3 },
      { ...release(2, { name: "Shelves", current: true }), rev: 5 },
      { ...release(3, { name: "Later", starts: null, due: null, cap_cents: null, spent_cents: null, spent_whole_cents: null }), rev: 1 },
    ],
    outcomes: [
      { ...outcome(1, { name: "Reading list", achieved: true, features_done: 5, features_total: 5 }), rev: 2 },
      { ...outcome(2, { name: "Sharing", features_done: 4, features_total: 6 }), rev: 1 },
    ],
    features: [
      { ...feature(8, { name: "Comments on a shared book" }), rev: 2 },
      { ...feature(9, { name: "Invite a reader by name", status: "building" }), rev: 7 },
      { ...feature(11, { name: "Read with no connection", outcome: null, release: "REL-3", status: "planned" }), rev: 1 },
      { ...feature(12, { name: "An old idea", status: "dropped" }), rev: 2 },
    ],
    tasks: [
      { ...task(6, { name: "Comments under a shared book" }), features: ["FEA-8"], rev: 3 },
      { ...task(10, { name: "Invite a reader by e-mail", state: "parked", open: true, result: "it waits on your answer", loop: null }), features: ["FEA-9"], rev: 2 },
    ],
    stands: [stand(1)],
    lifted: [stand(2, { text: "Use blue for links.", state: "lifted", changed_ms: T0 - 60000, words: null })],
    standard: { loop_minutes: 60 },
    secrets: [{ name: "MAIL_KEY", given_ms: T0 - 7200000 }],
    dev: { address: null, commit_at: null },
    ...over,
  };
}

function draw(tab: string | null, data: Configure = configure(), again: () => void = () => {}): void {
  const query = tab !== null ? "?tab=" + tab : "";
  // The page as the frame mounts it: its tabs in the navigation bar, then its Sections.
  render(<Whole def={configurePage} data={data} route={parse("/p/lantern/configure", query)} again={again} />, root);
}

const rowOf = (id: string) => [...root.querySelectorAll<HTMLTableRowElement>("tbody tr")].find((tr) => tr.querySelector("td.id")?.textContent === id)!;
function press(label: string, within: ParentNode = root): void {
  const found = [...within.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label);
  if (!found) throw new Error("no button says " + label);
  found.click();
}
function put(selector: string, value: string, event = "input"): void {
  const box = root.querySelector<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>(selector);
  if (!box) throw new Error("no box at " + selector);
  box.value = value;
  box.dispatchEvent(new Event(event, { bubbles: true }));
}
/** Open a row, and wait for its boxes. */
async function open(id: string, label = "Change"): Promise<void> {
  press(label, rowOf(id));
  await tick();
}

describe("Configure", () => {
  it("is read for the Product and the line in view, and the tab is the address's", async () => {
    const calls = kernelOf({ "GET /api/configure": () => configure() });
    await configurePage.read(parse("/p/lantern/configure", "?tab=features&v=2"));
    expect(calls[0]!.query.toString()).toBe("product=lantern&line=2");
    expect(tabOf("/p/lantern/configure")).toBe("budget");
    expect(tabOf("/p/lantern/configure?tab=stands")).toBe("stands");
    expect(tabOf("/p/lantern/configure?v=2&tab=tasks")).toBe("tasks");
    expect(tabOf("/p/lantern/configure?tab=nothing")).toBe("budget");
  });

  it("shows the Budget page under Settings with no second tab bar", () => {
    draw("budget");
    expect(root.querySelector("#navbar")).toBeNull();
    expect(text(".overviewHead h1")).toEqual(["Budget and dates"]);
    expect(sections(root)).toEqual(["product", "by-release"]);
    expect(titles(root)).toEqual(["Product", "Releases"]);
    expect(root.querySelector(".overviewHead a")?.getAttribute("href")).toBe("/p/lantern?tab=settings");
  });

  it("shows the Product budget separately, with spending and dates for each Release", () => {
    draw("budget");
    expect(text(".budgetOverview dd:first-of-type")).toEqual(["Not set", "$699.50 ~", "2026-03-01 to 2026-03-30"]);
    expect(text(".budgetOverview > div:first-child dd")).toEqual(["Not set", "REL-2 budget · $1,000.00"]);
    expect(root.querySelector("#budget .secr a")?.getAttribute("href")).toBe("/p/lantern/cost");
    expect(text("#budget .secr button")).toEqual(["Set budget"]);
    expect(text("td:not(:last-child), .badge, button", rowOf("REL-2"))).toEqual(["REL-2", "Shelves", "2026-03-11", "2026-03-30", "$1,000.00", "$699.50", "Current", "Change"]);
    expect(rowOf("REL-2").querySelector("td[data-name=Spent]")?.getAttribute("title")).toBe("Total against budget · $379.50 during this Release");
    const uncapped = release(4, { cap_cents: null, spent_cents: 28423, spent_whole_cents: null });
    expect(releaseSpent(uncapped)).toBe("$284.23");
    expect(releaseNote(uncapped)).toBe("Spent during this Release");
    expect(text("td:not(:last-child), .badge, button", rowOf("REL-3"))).toEqual(["REL-3", "Later", "—", "—", "—", "—", "Open", "Change"]);
    expect(text(".secr .add")).toEqual(["+ Add Release"]);
  });

  it("shows which budget will pause the work first and handles missing or reached budgets", () => {
    const own = (cap: { cap_cents: number; room_cents: number; nearest: boolean }) => frame([PRODUCTS, LANTERN], { banner: banner({ product_cap: cap }) });
    const releases = { cap_cents: 150000, capped: ["REL-3"], spent: { ...banner().spent, nearest_cap: { release: "REL-2", cap_cents: 100000, room_cents: 35998 } }, starts: "2026-03-01", due: "2026-03-30" };
    draw("budget", configure({ frame: own({ cap_cents: 70000, room_cents: 5998, nearest: true }), budget: releases }));
    expect(text(".budgetRoom")).toEqual(["$59.98 left before work pauses · Product · $700.00"]);
    draw("budget", configure({ frame: own({ cap_cents: 60000, room_cents: -373, nearest: true }), budget: releases }));
    expect(text(".budgetRoom.loud")).toEqual(["Budget reached · Product · $600.00"]);
    draw("budget", configure({ frame: own({ cap_cents: 300000, room_cents: 235998, nearest: false }), budget: releases }));
    expect(text(".budgetRoom")).toEqual(["$359.98 left before work pauses · REL-2 · $1,000.00"]);
    expect(text(".budgetOverview > div:first-child dd")).toEqual(["$3,000.00", "REL-3 budget · $1,500.00"]);
    draw("budget", configure({ budget: { ...releases, spent: { ...banner().spent, nearest_cap: { release: "REL-2", cap_cents: 100000, room_cents: -4275 } } } }));
    expect(text(".budgetRoom.loud")).toEqual(["Budget reached · REL-2 · $1,000.00"]);

    const none = { cap_cents: null, capped: [], spent: { ...banner().spent, nearest_cap: null }, starts: null, due: null };
    draw("budget", configure({ frame: own({ cap_cents: 3000, room_cents: 2000, nearest: true }), budget: none }));
    expect(text(".budgetOverview > div:first-child dd")).toEqual(["$30.00"]);
    expect(text(".budgetRoom")).toEqual(["$20.00 left before work pauses · Product · $30.00"]);
    draw("budget", configure({ budget: none }));
    expect(text(".budgetOverview dd:first-of-type")).toEqual(["Not set", "$699.50 ~", "Not set"]);
    expect(root.querySelector(".budgetRoom")).toBeNull();
  });

  it("opens the Product budget from #budget and switches between editors without submitting either", async () => {
    const calls = kernelOf({});
    window.history.replaceState(null, "", "/p/lantern/configure?tab=budget#budget");
    draw("budget");
    await until("the Product budget opens", () => root.querySelector("#budget form.given.own") !== null);
    expect(location.hash).toBe("");
    expect(document.activeElement).toBe(root.querySelector("#budget input"));
    await open("REL-2");
    expect(root.querySelector("#budget form")).toBeNull();
    expect(root.querySelector("form.releaseEdit")).not.toBeNull();
    press("Set budget");
    await tick();
    expect(root.querySelector("form.releaseEdit")).toBeNull();
    expect(root.querySelector("#budget form")).not.toBeNull();
    press("Cancel");
    await tick();
    expect(root.querySelector("form")).toBeNull();
    expect(calls).toEqual([]);
  });

  it("consumes #budget on a read-only Product without offering any budget edits", async () => {
    const data = configure();
    data.frame.banner = banner({ record: { ...banner().record, read_only: true } });
    window.history.replaceState(null, "", "/p/lantern/configure?tab=budget#budget");
    draw("budget", data);
    await until("the fragment is consumed", () => location.hash === "");
    expect(root.querySelector("#budget .secr, form, tbody button")).toBeNull();
    expect(root.querySelector("#budget .locked")).not.toBeNull();
  });

  it("keeps the Product budget on the selected variation", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    draw("budget&v=3");
    press("Set budget");
    await tick();
    put('#budget input[aria-label="Product budget in dollars"]', "2,123.45");
    await tick();
    press("Save");
    await until("the Product editor closes", () => root.querySelector("#budget form") === null);
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", line: 3, thing: "lantern", cap_cents: 212345 }]]);
  });

  it("paginates Release budgets in groups of 25 and sorts by key", async () => {
    draw("budget", configure({ releases: Array.from({ length: 28 }, (_, i) => ({ ...release(i + 1), rev: 1 })) }));
    expect(root.querySelectorAll("tbody tr")).toHaveLength(25);
    press("Next");
    await tick();
    expect(text("td.id")).toEqual(["REL-26", "REL-27", "REL-28"]);
    root.querySelector<HTMLButtonElement>("thead button")!.click();
    await tick();
    expect(text("td.id")[0]).toBe("REL-28");
  });

  it("keeps Release budget links and edits on the selected variation", async () => {
    const calls = kernelOf({ "POST /api/give": () => OK, "POST /api/change": () => OK });
    draw("budget&v=3");
    expect(root.querySelector("#budget .secr a")?.getAttribute("href")).toBe("/p/lantern/cost?v=3");
    expect(rowOf("REL-2").querySelector("a")?.getAttribute("href")).toBe("/p/lantern/r/REL-2?v=3");
    await open("REL-2");
    put('input[aria-label="Budget of REL-2, in dollars"]', "2000");
    put('input[aria-label="Due date of REL-2"]', "2026-04-03");
    await tick();
    press("Save");
    await until("the row closes", () => root.querySelector("tr.ed") === null);
    expect(sent(calls)).toEqual([
      ["/api/change", { product: "lantern", line: 3, thing: "REL-2", cap_cents: 200000, rev: 5, due: "2026-04-03" }],
    ]);
  });

  it("saves a date by give and a cap by change, the cap first with the revision it read", async () => {
    const calls = kernelOf({ "POST /api/give": () => OK, "POST /api/change": () => OK });
    const again = vi.fn();
    draw("budget", configure(), again);
    await open("REL-3");
    expect(root.querySelectorAll("tr.ed input").length).toBe(3);
    put('input[aria-label="Due date of REL-3"]', "2026-03-20");
    put('input[aria-label="Budget of REL-3, in dollars"]', "1,500");
    await tick();
    press("Save");
    await until("the row closes", () => root.querySelector("tr.ed") === null);
    expect(sent(calls)).toEqual([
      ["/api/change", { product: "lantern", thing: "REL-3", cap_cents: 150000, rev: 1 }],
      ["/api/give", { product: "lantern", what: "date", release: "REL-3", due: "2026-03-20" }],
    ]);
    expect(again).toHaveBeenCalledTimes(1);
  });

  it("sends only what he changed: a date alone is one give, an emptied one is cleared, an emptied cap is cleared", async () => {
    const calls = kernelOf({ "POST /api/give": () => OK, "POST /api/change": () => OK });
    draw("budget");
    await open("REL-2");
    put('input[aria-label="Start of REL-2"]', "2026-03-12");
    put('input[aria-label="Due date of REL-2"]', "");
    await tick();
    press("Save");
    await until("the row closes", () => root.querySelector("tr.ed") === null);
    expect(sent(calls)).toEqual([["/api/give", { product: "lantern", what: "date", release: "REL-2", starts: "2026-03-12", clear: ["due"] }]]);

    calls.length = 0;
    await open("REL-2");
    put('input[aria-label="Budget of REL-2, in dollars"]', "");
    await tick();
    press("Save");
    await until("the row closes", () => root.querySelector("tr.ed") === null);
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "REL-2", clear: ["cap_cents"], rev: 5 }]]);

    calls.length = 0;
    await open("REL-2");
    put('input[aria-label="Budget of REL-2, in dollars"]', "a lot");
    await tick();
    press("Save");
    await tick();
    expect(text(".err")).toEqual(["The budget is an amount in dollars, such as 1,000 or 1000.50."]);
    expect(calls).toEqual([]);
  });

  it("reads again and says the row moved when the kernel answers stale, and sends nothing after it", async () => {
    const calls = kernelOf({ "POST /api/change": () => STALE, "POST /api/give": () => OK });
    const again = vi.fn();
    draw("budget", configure(), again);
    await open("REL-2");
    put('input[aria-label="Budget of REL-2, in dollars"]', "2000");
    put('input[aria-label="Due date of REL-2"]', "2026-04-02");
    await tick();
    press("Save");
    await until("it says so", () => root.querySelector(".err") !== null);
    expect(text(".err")[0]).toContain("That row moved since this page read it, so nothing was changed. It is read again here");
    expect(calls.map((call) => call.path)).toEqual(["/api/change"]);
    expect(again).toHaveBeenCalledTimes(1);
    expect(root.querySelector("tr.ed")).toBeNull();
  });

  function edit(tab: string, id: string, data = configure(), again = () => {}, line: number | null = null) {
    const query = tab + "&record=" + id + (line === null ? "" : "&v=" + line);
    window.history.replaceState(null, "", "/p/lantern/configure?tab=" + query);
    draw(query, data, again);
  }

  it.each([
    ["outcomes", "OUT-2", "Sharing", "/p/lantern/o/OUT-2"],
    ["releases", "REL-2", "Shelves", "/p/lantern/r/REL-2"],
    ["features", "FEA-9", "Invite a reader by name", "/p/lantern/f/FEA-9"],
    ["tasks", "TSK-10", "Invite a reader by e-mail", "/p/lantern/t/TSK-10"],
  ])("edits only the selected record under %s and returns to its detail on Cancel", (tab, id, name, detail) => {
    edit(tab, id);
    expect(text("h1")).toEqual(["Change " + id]);
    expect(root.querySelector("table, #navbar, .add")).toBeNull();
    expect(root.querySelector<HTMLInputElement>("form input")?.value).toBe(name);
    expect(document.activeElement).toBe(root.querySelector("form input"));
    press("Cancel");
    expect(window.location.pathname).toBe(detail);
  });

  it("keeps the Provost Agent on the record being edited", async () => {
    function About() {
      const row = useOpenRow();
      return <span>{row ? row.id + " " + row.name : "Product"}</span>;
    }
    const context = document.createElement("div");
    render(<About />, context);
    try {
      edit("features", "FEA-9");
      await until("the agent follows the Feature", () => context.textContent === "FEA-9 Invite a reader by name");
      edit("tasks", "TSK-10");
      await until("the agent follows the Task", () => context.textContent === "TSK-10 Invite a reader by e-mail");
      render(null, root);
      await until("the agent leaves the editor", () => context.textContent === "Product");
    } finally {
      render(null, context);
    }
  });

  it("shows no editor for missing, mismatched, set aside or read-only records", () => {
    edit("features", "FEA-123");
    expect(root.querySelector("form, button")).toBeNull();
    expect(root.querySelector("a")?.getAttribute("href")).toBe("/p/lantern?tab=features");
    edit("releases", "FEA-9");
    expect(root.querySelector("form, button")).toBeNull();
    edit("features", "FEA-12");
    expect(text("p")).toEqual(["This record was set aside."]);
    expect(root.querySelector("form, button")).toBeNull();
    const data = configure();
    data.frame.banner = banner({ record: { ...banner().record, read_only: true } });
    edit("features", "FEA-9", data);
    expect(root.querySelector(".locked")).not.toBeNull();
    expect(root.querySelector("form, button")).toBeNull();
  });

  it("creates a Task from the Product’s Tasks tab", async () => {
    const calls = kernelOf({ "POST /api/make": () => ({ kind: "task", id: "TSK-11", thing: {}, say: "SAY-9", change: 150 }) });
    const again = vi.fn();
    const config = configure();
    const data = { ...productPlace({ features: config.features }), tasks: config.tasks };
    render(<productPage.View data={data} route={parse("/p/lantern", "?tab=tasks")} again={again} />, root);
    press("+ Add Task");
    await tick();
    expect(text("form.nf h3")).toEqual(["A new Task in Lantern"]);
    put("form.nf textarea", "Put the newest page first in the list, not second.");
    await tick();
    // Choose a link before sending. Every Feature that is not dropped is offered: a Task on a done one sets it building again.
    press("Start it");
    await tick();
    expect(text("form.nf .err")).toEqual(["Choose what to link this Task to."]);
    expect(sent(calls)).toEqual([]);
    expect([...root.querySelectorAll<HTMLOptionElement>("form.nf select option")].map((option) => option.value)).toEqual(["", "product", ...data.page.outcomes.map(o => o.id), ...data.page.releases.filter(r => r.state !== "dropped").map(r => r.id), "FEA-8", "FEA-9", "FEA-11"]);
    put("form.nf select", "FEA-9", "change");
    await tick();
    press("Start it");
    await until("the form closes", () => root.querySelector("form.nf") === null);
    expect(sent(calls)).toEqual([["/api/make", { kind: "task", product: "lantern", words: "Put the newest page first in the list, not second.", features: ["FEA-9"] }]]);
    expect(again).toHaveBeenCalledTimes(1);
  });

  it("renames a row and changes its words by change, with the revision it read", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    const again = vi.fn();
    edit("outcomes", "OUT-2", configure(), again);
    expect(root.querySelector<HTMLInputElement>('input[aria-label="Name of OUT-2"]')!.value).toBe("Sharing");
    put('input[aria-label="Name of OUT-2"]', "Sharing with a friend");
    put('textarea[aria-label="New description of OUT-2"]', "A reader can share a list.\nThe friend needs no account.");
    await tick();
    press("Save");
    await until("returns to the Outcome", () => window.location.pathname === "/p/lantern/o/OUT-2");
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "OUT-2", rev: 1, name: "Sharing with a friend", text: "A reader can share a list.\nThe friend needs no account." }]]);
    expect(again).toHaveBeenCalledTimes(1);

    calls.length = 0;
    render(null, root);
    edit("outcomes", "OUT-2");
    press("Save");
    await tick();
    expect(calls).toEqual([]);
    expect(window.location.pathname).toBe("/p/lantern/o/OUT-2");
  });

  it("moves a Feature to another Outcome or Release by move; a rename with it goes first", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK, "POST /api/move": () => OK });
    edit("features", "FEA-9");
    expect(text("select#cf-o-FEA-9 option")).toEqual(["No Outcome", "OUT-1 · Reading list", "OUT-2 · Sharing"]);
    expect(text("select#cf-r-FEA-9 option")).toEqual(["No Release", "REL-2 · Shelves", "REL-3 · Later"]);
    put("#cf-r-FEA-9", "REL-3", "change");
    put("#cf-o-FEA-9", "", "change");
    await tick();
    press("Save");
    await until("returns to the Feature", () => window.location.pathname === "/p/lantern/f/FEA-9");
    expect(sent(calls)).toEqual([["/api/move", { product: "lantern", thing: "FEA-9", release: "REL-3", clear: ["outcome"], rev: 7 }]]);

    calls.length = 0;
    render(null, root);
    edit("features", "FEA-9", configure(), undefined, 3);
    put('input[aria-label="Name of FEA-9"]', "Invite a reader");
    put("#cf-o-FEA-9", "OUT-1", "change");
    await tick();
    press("Save");
    await until("returns to the Feature", () => window.location.pathname === "/p/lantern/f/FEA-9");
    expect(window.location.search).toBe("?v=3");
    expect(sent(calls)).toEqual([
      ["/api/change", { product: "lantern", thing: "FEA-9", line: 3, rev: 7, name: "Invite a reader" }],
      ["/api/move", { product: "lantern", thing: "FEA-9", line: 3, outcome: "OUT-1" }],
    ]);
  });

  it("shows partial Release dates without claiming undated work is excluded from every figure", () => {
    const data = configure();
    const releases = data.releases.map((row) => (row.id === "REL-3" ? { ...row, starts: null, due: "2026-10-31" } : row));
    draw("budget", { ...data, releases });
    expect(text("td", rowOf("REL-3")).slice(2, 4)).toEqual(["—", "2026-10-31"]);
    expect(root.textContent).not.toContain("outside every figure");
  });

  it("resumes only a parked Feature, with the revision it read", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    const again = vi.fn();
    const data = configure();
    data.features = data.features.map((row) => (row.id === "FEA-11" ? { ...row, status: "parked" as const } : row));
    edit("features", "FEA-11", data, again);
    press("Resume Feature");
    await until("returns to the Feature", () => window.location.pathname === "/p/lantern/f/FEA-11");
    expect(again).toHaveBeenCalledTimes(1);
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "FEA-11", state: "building", rev: 1 }]]);
    edit("tasks", "TSK-10");
    expect(text("button")).not.toContain("Resume Feature");
  });

  it("sets an open record aside only after confirmation and leaves finished work in place", async () => {
    const calls = kernelOf({ "POST /api/drop": () => OK });
    const again = vi.fn();
    edit("features", "FEA-8");
    expect(text("button")).not.toContain("Set aside");
    expect(root.querySelector("select")).toBeNull();
    edit("features", "FEA-9", configure(), again);
    press("Set aside");
    await tick();
    expect(calls).toEqual([]);
    expect(text("p[role=status]")[0]).toContain("Set FEA-9 aside?");
    expect(document.activeElement?.textContent).toBe("No");
    press("No");
    await tick();
    expect(document.activeElement).toBe(root.querySelector("form input"));
    expect(calls).toEqual([]);
    press("Set aside");
    await tick();
    press("Yes, set it aside");
    await until("returns to Features", () => window.location.pathname === "/p/lantern" && window.location.search === "?tab=features");
    expect(sent(calls)).toEqual([["/api/drop", { product: "lantern", thing: "FEA-9" }]]);
    expect(again).toHaveBeenCalledTimes(1);
  });

  it("preserves a draft across a live update and blocks edits until the record is reloaded", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    edit("features", "FEA-9");
    put("form input", "My draft");
    await tick();
    const latest = configure();
    latest.features = [{ ...feature(9, { name: "A new name", status: "building" }), rev: 8 }];
    edit("features", "FEA-9", latest);
    expect(root.querySelector<HTMLInputElement>("form input")?.value).toBe("My draft");
    expect(text("[role=alert]")[0]).toContain("FEA-9 changed");
    press("Save");
    await tick();
    expect(calls).toEqual([]);
    press("Reload record");
    await tick();
    expect(root.querySelector<HTMLInputElement>("form input")?.value).toBe("A new name");
    put("form input", "A newer name");
    await tick();
    press("Save");
    await until("saves with the latest revision", () => calls.length === 1);
    expect(calls[0]?.body).toMatchObject({ rev: 8, name: "A newer name" });
  });

  it("rereads stale records and keeps refused edits in the form", async () => {
    const calls = kernelOf({ "POST /api/change": () => STALE });
    const again = vi.fn();
    edit("features", "FEA-9", configure(), again);
    put('input[aria-label="Name of FEA-9"]', "Invite a reader");
    await tick();
    press("Save");
    await until("it says so", () => root.querySelector(".err") !== null);
    expect(text(".err")[0]).toBe("That row moved since this page read it, so nothing was changed. It is read again here: look, then change it. (FEA-9 has changed since it was read.)");
    expect(again).toHaveBeenCalledTimes(1);
    expect(window.location.pathname).toBe("/p/lantern/configure");
    expect(calls.length).toBe(1);

    vi.unstubAllGlobals();
    kernelOf({ "POST /api/change": () => ({ status: 400, body: { error: { code: "invalid", message: "A name cannot be empty.", detail: { field: "name" } } } }) });
    render(null, root);
    edit("features", "FEA-9", configure(), again);
    expect(root.querySelector(".err")).toBeNull();
    put('input[aria-label="Name of FEA-9"]', "x");
    await tick();
    press("Save");
    await until("it says so", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["Provost did not take it: A name cannot be empty."]);
    expect(root.querySelector<HTMLInputElement>("form input")?.value).toBe("x");
    expect(again).toHaveBeenCalledTimes(1);
  });

  it("lists what stands with the words of his that made it, when, and where it stands; lifted ones below, quiet", () => {
    draw("stands");
    const first = root.querySelector(".stds .std")!;
    expect(text(".sh b", first)).toEqual(["STD-1"]);
    expect(text(".sh .tag", first)).toEqual(["how the work is done"]);
    expect(text(".said", first)).toEqual(["Never ship a red button."]);
    expect(text(".from", first)).toEqual(["You said, 03-21 11:00: From now on, never ship a red button.", "Stands at Lantern, and below it."]);
    expect(first.querySelector(".from a")?.getAttribute("href")).toBe("/p/lantern");
    expect(text(".sh button", first)).toEqual(["Change", "Lift"]);
    const lifted = root.querySelector(".std.lifted")!;
    expect(text(".said", lifted)).toEqual(["Use blue for links."]);
    expect(text(".sh .tag", lifted)).toEqual(["how the work is done", "lifted 03-21 11:59"]);
    expect(lifted.querySelectorAll("button").length).toBe(0);
  });

  it("changes the words of what stands, and lifts it after one confirm, by standing", async () => {
    const calls = kernelOf({ "POST /api/standing": () => ({ kind: "standing", id: "STD-1", thing: stand(1), change: 150 }) });
    const again = vi.fn();
    draw("stands", configure(), again);
    press("Change", root.querySelector(".std")!);
    await tick();
    put('textarea[aria-label="Words of STD-1"]', "Never ship a red button or a red link.");
    await tick();
    press("Save");
    await until("it is read again", () => again.mock.calls.length === 1);
    expect(sent(calls)).toEqual([["/api/standing", { product: "lantern", id: "STD-1", text: "Never ship a red button or a red link." }]]);

    calls.length = 0;
    await until("the words are drawn again", () => root.querySelector(".std textarea") === null);
    press("Lift", root.querySelector(".std")!);
    await tick();
    expect(calls).toEqual([]);
    expect(text(".std .acts")[0]).toContain("Lift STD-1? No agent is told it any more.");
    press("Yes, lift it");
    await until("it is read again", () => again.mock.calls.length === 2);
    expect(sent(calls)).toEqual([["/api/standing", { product: "lantern", id: "STD-1", lift: true }]]);
  });

  it("says a thing that stands was lifted already, and reads again", async () => {
    kernelOf({ "POST /api/standing": () => ({ status: 409, body: { error: { code: "stale", message: "STD-1 was already lifted.", detail: {} } } }) });
    const again = vi.fn();
    draw("stands", configure(), again);
    press("Lift", root.querySelector(".std")!);
    await tick();
    press("Yes, lift it");
    await until("it says so", () => root.querySelector(".err") !== null);
    expect(text(".err")[0]).toContain("(STD-1 was already lifted.)");
    expect(again).toHaveBeenCalledTimes(1);
  });

  it("keeps automatic implementation separate from feedback analysis", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    const data = configure();
    draw("stands", data);
    const boxes = () => root.querySelectorAll<HTMLInputElement>(".feedback-settings input");
    expect(boxes()[1]!.disabled).toBe(true);
    boxes()[0]!.click();
    await tick();
    expect(sent(calls)).toEqual([["/api/change", {product:"lantern", thing:"lantern", rev:4, feedback:"analyze"}]]);
    draw("stands", configure({ product: { ...data.product, feedback: "analyze" } }));
    await tick();
    expect(boxes()[0]!.checked).toBe(true);
    expect(boxes()[1]!.checked).toBe(false);
    boxes()[1]!.click();
    await tick();
    expect(sent(calls).at(-1)).toEqual(["/api/change", {product:"lantern", thing:"lantern", rev:4, feedback:"build"}]);
  });

  it("provides a single DEV tag with the current Provost origin and no credentials", () => {
    draw("stands");
    expect(text(".overlay-setup code")).toEqual([`<script defer src="${window.location.origin}/dev/provost.js"></script>`]);
  });

  it("sets his standard for a loop by standard, and the DEV address by change on the Product", async () => {
    const calls = kernelOf({ "POST /api/standard": () => OK, "POST /api/change": () => OK });
    draw("stands");
    expect(text(".standard .v")).toEqual(["60 minutes"]);
    press("Change", root.querySelector(".standard")!);
    await tick();
    put('input[aria-label="Minutes a loop is meant to take"]', "45");
    await tick();
    press("Save", root.querySelector(".standard")!);
    await until("the box closes", () => root.querySelector(".standard input") === null);

    expect(text(".dev .v")).toEqual(["not set"]);
    press("Set it", root.querySelector(".dev")!);
    await tick();
    put('input[aria-label="The address of its DEV"]', " http://127.0.0.1:8792 ");
    await tick();
    press("Save", root.querySelector(".dev")!);
    await until("the box closes", () => root.querySelector(".dev input") === null);
    expect(sent(calls)).toEqual([
      ["/api/standard", { product: "lantern", loop_minutes: 45 }],
      ["/api/change", { product: "lantern", thing: "lantern", dev_address: "http://127.0.0.1:8792", rev: 4 }],
    ]);

    calls.length = 0;
    draw("stands", configure({ dev: { address: "http://127.0.0.1:8792", commit_at: "/version" } }));
    expect(text(".dev .nt")).toEqual(["It is asked which commit it serves at /version."]);
    press("Change", root.querySelector(".dev")!);
    await tick();
    put('input[aria-label="The address of its DEV"]', "");
    await tick();
    press("Save", root.querySelector(".dev")!);
    await until("the box closes", () => root.querySelector(".dev input") === null);
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "lantern", clear: ["dev_address"], rev: 4 }]]);
  });

  it("names the secrets given and never a value, whatever the kernel sent", () => {
    const leaked = { name: "MAIL_KEY", given_ms: T0 - 7200000, value: "not-a-real-key-123" };
    for (const tab of ["budget", "outcomes&record=OUT-1", "releases&record=REL-1", "features&record=FEA-8", "tasks&record=TSK-6", "stands"]) {
      draw(tab, configure({ secrets: [leaked] }));
      expect(root.innerHTML, String(tab)).not.toContain("not-a-real-key-123");
    }
    expect(text(".secrets .v")).toEqual(["MAIL_KEY, given 03-21 10:00"]);
    expect(root.querySelector('input[type="password"]')).toBeNull();
  });

  it("offers no edits on a read-only Product, while retaining sorting and the Provost Agent", () => {
    const locked = configure();
    locked.frame.banner = banner({ record: { ...banner().record, read_only: true } });
    for (const tab of ["budget", "features&record=FEA-9", "stands"]) {
      draw(tab, locked);
      const actions = [...root.querySelectorAll("button:not(.tell-link)")].filter(button => !button.closest("th, .turn"));
      expect(actions, tab).toEqual([]);
      expect(root.querySelector("input, textarea, select"), tab).toBeNull();
    }
    expect(text(".locked")).toEqual(["This Product can only be read here, so nothing on this page can be changed."]);
  });

  it("offers the Provost Agent for new standing instructions without repeating the prompt on unrelated screens", () => {
    for (const tab of ["budget", "outcomes&record=OUT-1", "releases&record=REL-1", "features&record=FEA-8", "tasks&record=TSK-6", "documents"]) {
      draw(tab);
      expect(root.textContent, tab).not.toContain("on the right");
      expect(root.querySelector(".tell-link"), tab).toBeNull();
    }
    draw("stands");
    expect(text(".tell-link")).toEqual(["Provost Agent"]);
    expect(root.textContent).toContain("To add an instruction, tell the Provost Agent what to do from now on.");
  });

  it("draws every word an agent or he wrote as text, never as a page's own marks", () => {
    const mark = '<img src=x onerror="window.hit=1"><script>window.hit=1</script>';
    const data = configure({ stands: [stand(1, { text: mark, words: { say: null, text: mark, said_ms: T0 } })], secrets: [{ name: mark, given_ms: T0 }], dev: { address: mark, commit_at: mark } });
    data.features[0]!.name = mark;
    data.tasks[0]!.name = mark;
    data.outcomes[0]!.name = mark;
    data.releases[0]!.name = mark;
    for (const tab of ["budget", "outcomes&record=OUT-1", "releases&record=REL-1", "features&record=FEA-8", "tasks&record=TSK-6", "stands"]) {
      draw(tab, data);
      expect(root.querySelectorAll("img, script").length, String(tab)).toBe(0);
    }
    expect(text(".std:not(.lifted) .said")).toEqual([mark]);
  });
});
