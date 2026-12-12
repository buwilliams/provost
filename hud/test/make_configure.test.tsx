// Configure: each tab drawn from made-up rows, and each plain edit of his sent as the contract's change.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Whole, sections } from "./draw_support";
import { everySectionOpen, factOf, titles } from "./open_support";
import type { Configure, StandingRow } from "../src/api";
import { page as configurePage, releaseNote, releaseSpent, tabOf } from "../src/pages/Configure";
import { parse } from "../src/router";
import { LANTERN, PRODUCTS, T0, banner, frame } from "./frame_made_up";
import { feature, outcome, release, task } from "./pages_made_up";
import { LANTERN_LINK, kernelOf, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  everySectionOpen();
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

  it("says what the page is for, and draws a tab for each kind of row with its count", () => {
    draw(null);
    // Nothing stands between the bar and the first Section: what the page is for is said inside it.
    expect(root.querySelector(".ph")).toBeNull();
    expect(root.querySelector(".seg")).toBeNull();
    expect(root.firstElementChild?.id).toBe("navbar");
    expect(sections(root)).toEqual(["product", "by-release", "delete"]);
    expect(titles(root)).toEqual(["The Product", "By Release", "Delete this Product"]);
    expect(text('section.sec[data-section="product"] p.hint')).toEqual(["Change a row here, or say it to the Provost Agent: both change the same rows."]);
    // The words open "Provost Agent".
    expect(text("p.hint .tell-link")).toEqual(["Provost Agent"]);
    expect(text("#navbar .tabs a")).toEqual(["Budget and dates", "Outcomes2", "Releases3", "Features4", "Tasks2", "Standing instructions1", "Documents"]);
    expect([...root.querySelectorAll("#navbar .tabs a")].map((a) => a.getAttribute("href"))).toEqual([
      "/p/lantern/configure",
      "/p/lantern/configure?tab=outcomes",
      "/p/lantern/configure?tab=releases",
      "/p/lantern/configure?tab=features",
      "/p/lantern/configure?tab=tasks",
      "/p/lantern/configure?tab=stands",
      "/p/lantern/configure?tab=documents",
    ]);
    expect(text("#navbar .tabs a.on")).toEqual(["Budget and dates"]);
    expect(root.querySelectorAll("[style]").length).toBe(0);
  });

  it("draws the budget's three cards and each Release's start, due date, cap and spend", () => {
    draw(null);
    expect(text(".facts > div b")).toEqual(["$1,000.00", "$699.50 ~", "2026-03-01 to 2026-03-30"]);
    expect(text(".facts .cap")[0]).toContain("Budget: that of REL-2.");
    expect(root.querySelector(".facts .spent a")?.getAttribute("href")).toBe("/p/lantern/cost");
    expect(text(".facts .spent a")).toEqual(["Give a new figure"]);
    expect(text("table.bt thead th")).toEqual(["Release", "Start", "Due", "Budget", "Spent", "", ""]);
    // Beside a cap, Spent is what counts against that cap: the figure the Product's page draws for the same Release.
    expect(text("td", rowOf("REL-2"))).toEqual(["REL-2", "2026-03-11", "2026-03-30", "$1,000.00", "$699.50", "current; spent is what counts against its budget; $379.50 in its own dates", "Change"]);
    expect(releaseSpent(release(4, { cap_cents: null, spent_cents: 28423, spent_whole_cents: null }))).toBe("$284.23");
    expect(releaseNote(release(4, { current: false, cap_cents: null, spent_cents: 28423, spent_whole_cents: null }))).toBe("spent in its own dates");
    expect(text("td", rowOf("REL-3"))).toEqual(["REL-3", "not set", "not set", "not set", "", "outside every figure until it has dates", "Set them"]);
    expect(text(".secr .add")).toEqual(["+ Add Release"]);
  });

  it("names the Product's own budget where it is the nearer, and where it is the only one", () => {
    const own = (cap: { cap_cents: number; room_cents: number; nearest: boolean }) => frame([PRODUCTS, LANTERN], { banner: banner({ product_cap: cap }) });
    const releases = { cap_cents: 150000, capped: ["REL-3"], spent: { ...banner().spent, nearest_cap: { release: "REL-2", cap_cents: 100000, room_cents: 35998 } }, starts: "2026-03-01", due: "2026-03-30" };
    // The Product's own is the nearer: it is the one named, not a Release's.
    draw(null, configure({ frame: own({ cap_cents: 70000, room_cents: 5998, nearest: true }), budget: releases }));
    expect(text(".facts .cap .nearest")).toEqual(["The work is paused first at the nearest budget, $700.00 (Lantern's own); $59.98 is left."]);
    // Reached: nothing is left under it.
    draw(null, configure({ frame: own({ cap_cents: 60000, room_cents: -373, nearest: true }), budget: releases }));
    expect(text(".facts .cap .nearest")).toEqual(["The work is paused first at the nearest budget, $600.00 (Lantern's own); nothing is left under it."]);
    // A Release's is the nearer: as before.
    draw(null, configure({ frame: own({ cap_cents: 300000, room_cents: 235998, nearest: false }), budget: releases }));
    expect(text(".facts .cap .nearest")).toEqual(["The work is paused first at the nearest budget, $1,000.00 (REL-2); $359.98 is left."]);
    // The figure under "The Product" is the Product's own wherever it has one, never a Release's standing for it;
    // the Release's that Velocity counts against is said beside it.
    expect(text(".facts .cap b")).toEqual(["$3,000.00"]);
    expect(text(".facts .cap")[0]).toContain("Budget: Lantern's own. That of REL-3 is $1,500.00. A Release's budget is changed in its row below");
    expect(text(".facts .cap")[0]).not.toContain("Budget: that of");
    // The nearest Release's is said even when it is the one Velocity counts against: the figure shown is no longer it.
    draw(null, configure({ frame: own({ cap_cents: 300000, room_cents: 230050, nearest: false }), budget: { cap_cents: 100000, capped: ["REL-2"], spent: { ...banner().spent, nearest_cap: { release: "REL-2", cap_cents: 100000, room_cents: 30050 } }, starts: "2026-03-01", due: "2026-03-30" } }));
    expect(text(".facts .cap b")).toEqual(["$3,000.00"]);
    expect(text(".facts .cap")[0]).toContain("Budget: Lantern's own. That of REL-2 is $1,000.00.");
    expect(text(".facts .cap .nearest")).toEqual(["The work is paused first at the nearest budget, $1,000.00 (REL-2); $300.50 is left."]);
    // No Release has a budget and the Product has one of its own: the page does not say "no budget".
    draw(null, configure({ frame: own({ cap_cents: 3000, room_cents: 2000, nearest: true }), budget: { cap_cents: null, capped: [], spent: { ...banner().spent, nearest_cap: null }, starts: null, due: null } }));
    expect(text(".facts .cap b")).toEqual(["$30.00"]);
    expect(text(".facts .cap")[0]).toContain("Budget: Lantern's own. No Release has one.");
    expect(text(".facts .cap .nearest")).toEqual(["The work is paused first at the nearest budget, $30.00 (Lantern's own); $20.00 is left."]);
    // Neither: as before.
    draw(null, configure({ budget: { cap_cents: null, capped: [], spent: { ...banner().spent, nearest_cap: null }, starts: null, due: null } }));
    expect(text(".facts .cap b")).toEqual(["no budget"]);
    expect(text(".facts .cap")[0]).toContain("No Release has a budget.");
  });

  it("says where the work stops first when a nearer cap than the one shown is another Release's", () => {
    // The cap shown is the nearest: nothing more is said.
    draw(null, configure({ budget: { cap_cents: 100000, capped: ["REL-2"], spent: { ...banner().spent, nearest_cap: { release: "REL-2", cap_cents: 100000, room_cents: 30050 } }, starts: "2026-03-01", due: "2026-03-30" } }));
    expect(root.querySelector(".facts .cap .nearest")).toBeNull();
    // The cap shown is REL-3's, and REL-2's is nearer.
    draw(null, configure({ budget: { cap_cents: 150000, capped: ["REL-3"], spent: { ...banner().spent, nearest_cap: { release: "REL-2", cap_cents: 100000, room_cents: 39616 } }, starts: "2026-03-01", due: "2026-03-30" } }));
    expect(text(".facts .cap b")).toEqual(["$1,500.00"]);
    expect(text(".facts .cap")[0]).toContain("Budget: that of REL-3.");
    expect(text(".facts .cap .nearest")).toEqual(["The work is paused first at the nearest budget, $1,000.00 (REL-2); $396.16 is left."]);
    // Passed already: no room is left, and no figure below zero is drawn.
    draw(null, configure({ budget: { cap_cents: 150000, capped: ["REL-3"], spent: { ...banner().spent, nearest_cap: { release: "REL-2", cap_cents: 100000, room_cents: -4275 } }, starts: "2026-03-01", due: "2026-03-30" } }));
    expect(text(".facts .cap .nearest")).toEqual(["The work is paused first at the nearest budget, $1,000.00 (REL-2); nothing is left under it."]);
  });

  it("saves a date by give and a cap by change, the cap first with the revision it read", async () => {
    const calls = kernelOf({ "POST /api/give": () => OK, "POST /api/change": () => OK });
    const again = vi.fn();
    draw(null, configure(), again);
    await open("REL-3", "Set them");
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
    draw(null);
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
    draw(null, configure(), again);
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

  it("draws Outcomes, Releases, Features and Tasks as plain tables, each with its + New and no drop-down on a closed row", () => {
    draw("outcomes");
    expect(text("#navbar .tabs a.on")).toEqual(["Outcomes2"]);
    // A tab that is one list: its header line has no control.
    expect(titles(root)).toEqual(["Outcomes"]);
    expect(factOf(root, "outcomes")).toBe("2");
    expect(root.querySelector("section.sec button.secw")!.getAttribute("aria-expanded")).toBe("true");
    expect(text("thead th")).toEqual(["Outcome", "Name", "Features done", ""]);
    expect(text("td", rowOf("OUT-2"))).toEqual(["OUT-2", "Sharing", "4 of 6", "Change"]);
    expect(text(".secr .add")).toEqual(["+ Add Outcome"]);

    draw("releases");
    expect(text("td", rowOf("REL-1"))).toEqual(["REL-1", "First light", "4 of 6", "Change"]);
    expect(text(".secr .add")).toEqual(["+ Add Release"]);

    draw("features");
    expect(text("thead th")).toEqual(["Feature", "Name", "Outcome", "Release", "State", ""]);
    expect(text("td", rowOf("FEA-9"))).toEqual(["FEA-9", "Invite a reader by name", "OUT-2", "REL-2", "building", "Change"]);
    expect(text("td", rowOf("FEA-11"))).toEqual(["FEA-11", "Read with no connection", "none", "REL-3", "planned", "Change"]);
    expect(rowOf("FEA-12").className).toBe("gone");
    expect(text("td.act", rowOf("FEA-12"))).toEqual(["set aside"]);
    expect(rowOf("FEA-9").querySelector("td.id a")?.getAttribute("href")).toBe("/p/lantern/f/FEA-9");
    expect(text(".secr .add")).toEqual(["+ Add Feature"]);
    expect(root.querySelectorAll("select").length).toBe(0);
    expect(root.querySelector(".fine a")?.getAttribute("href")).toBe("/p/lantern/history");

    draw("tasks");
    expect(text("thead th")).toEqual(["Task", "What", "Feature", "Made in loop", "State", "How it closed", ""]);
    // A Task kept as parked before agents worked Features is still owed: it reads as open, with what was said of it.
    expect(text("td", rowOf("TSK-10"))).toEqual(["TSK-10", "Invite a reader by e-mail", "FEA-9", "", "open", "it waits on your answer", "Change"]);
    expect(text(".fine").join(" ")).toContain("A Task is a note of something owed on a Feature; the Feature is done only when none is open.");
    expect(text(".secr .add")).toEqual(["+ Add Task"]);
  });

  it("makes a new row from his words alone, from a tab's + New", async () => {
    const calls = kernelOf({ "POST /api/make": () => ({ kind: "task", id: "TSK-11", thing: {}, say: "SAY-9", change: 150 }) });
    const again = vi.fn();
    draw("tasks", configure(), again);
    press("+ Add Task");
    await tick();
    expect(text("form.nf h3")).toEqual(["A new Task in Lantern"]);
    put("form.nf textarea", "Put the newest page first in the list, not second.");
    await tick();
    // A Task serves a Feature: with none chosen nothing is sent. Every Feature that is not dropped is offered: a Task on a done one sets it building again.
    press("Start it");
    await tick();
    expect(text("form.nf .err")).toEqual(["A Task serves a Feature: say which."]);
    expect(sent(calls)).toEqual([]);
    expect([...root.querySelectorAll<HTMLOptionElement>("form.nf select option")].map((option) => option.value)).toEqual(["", "FEA-8", "FEA-9", "FEA-11"]);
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
    draw("outcomes", configure(), again);
    await open("OUT-2");
    expect(root.querySelector<HTMLInputElement>('input[aria-label="Name of OUT-2"]')!.value).toBe("Sharing");
    put('input[aria-label="Name of OUT-2"]', "Sharing with a friend");
    put('textarea[aria-label="Words of OUT-2"]', "A reader can share a list.\nThe friend needs no account.");
    await tick();
    press("Save");
    await until("the row closes", () => root.querySelector("tr.ed") === null);
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "OUT-2", rev: 1, name: "Sharing with a friend", text: "A reader can share a list.\nThe friend needs no account." }]]);
    expect(again).toHaveBeenCalledTimes(1);

    calls.length = 0;
    await open("OUT-2");
    press("Save");
    await tick();
    expect(calls).toEqual([]);
    expect(root.querySelector("tr.ed")).toBeNull();
  });

  it("moves a Feature to another Outcome or Release by move; a rename with it goes first", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK, "POST /api/move": () => OK });
    draw("features");
    await open("FEA-9");
    expect(text("tr.ed select#cf-o-FEA-9 option")).toEqual(["none", "OUT-1", "OUT-2"]);
    expect(text("tr.ed select#cf-r-FEA-9 option")).toEqual(["none", "REL-2", "REL-3"]);
    put("#cf-r-FEA-9", "REL-3", "change");
    put("#cf-o-FEA-9", "", "change");
    await tick();
    press("Save");
    await until("the row closes", () => root.querySelector("tr.ed") === null);
    expect(sent(calls)).toEqual([["/api/move", { product: "lantern", thing: "FEA-9", release: "REL-3", clear: ["outcome"], rev: 7 }]]);

    calls.length = 0;
    await open("FEA-9");
    put('input[aria-label="Name of FEA-9"]', "Invite a reader");
    put("#cf-o-FEA-9", "OUT-1", "change");
    await tick();
    press("Save");
    await until("the row closes", () => root.querySelector("tr.ed") === null);
    expect(sent(calls)).toEqual([
      ["/api/change", { product: "lantern", thing: "FEA-9", rev: 7, name: "Invite a reader" }],
      ["/api/move", { product: "lantern", thing: "FEA-9", outcome: "OUT-1" }],
    ]);
  });

  it("counts a Release as dated only with both its dates, as the Product's own page and the figures do", () => {
    // REL-3 has no dates; give REL-4 a due date and no start: neither is dated, and each row says what it lacks.
    const data = configure();
    const releases = data.releases.map((row) => (row.id === "REL-3" ? { ...row, starts: null, due: "2026-10-31" } : row));
    const live = releases.filter((row) => row.state !== "dropped");
    const both = live.filter((row) => row.starts !== null && row.due !== null).length;
    draw(null, { ...data, releases });
    expect(text(".cfh span")[0]).toContain(both + " of its Releases have both dates.");
    expect(text(".cfh span")[0]).toContain(live.length - both + " without are outside every figure until they have them.");
    expect(releaseNote(release(3, { current: false, starts: null, due: "2026-10-31", cap_cents: null, spent_cents: null, spent_whole_cents: null }))).toBe("outside every figure until it has a start date too");
    expect(releaseNote(release(3, { current: false, starts: "2026-10-01", due: null, cap_cents: null, spent_cents: null, spent_whole_cents: null }))).toBe("outside every figure until it has a due date too");
  });

  it("sets a parked Feature building again at one press on its row, with the revision it read; a Task has no such press", async () => {
    const calls = kernelOf({ "POST /api/change": () => OK });
    const again = vi.fn();
    const data = configure();
    data.features = data.features.map((row) => (row.id === "FEA-11" ? { ...row, status: "parked" as const } : row));
    draw("features", data, again);
    expect(text("td.act", rowOf("FEA-11"))).toEqual(["Set it building again Change"]);
    expect(text("td.act", rowOf("FEA-9"))).toEqual(["Change"]);
    [...rowOf("FEA-11").querySelectorAll<HTMLElement>("td.act button, td.act a")].find((e) => e.textContent?.trim() === "Set it building again")!.click();
    await until("the page is read again", () => again.mock.calls.length === 1);
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "FEA-11", state: "building", rev: 1 }]]);
    render(null, root);
    draw("tasks", configure(), again);
    expect(text("td.act", rowOf("TSK-10"))).toEqual(["Change"]);
  });

  it("sets a row aside by drop after one confirm in place; done work is renamed only", async () => {
    const calls = kernelOf({ "POST /api/drop": () => OK });
    const again = vi.fn();
    draw("features", configure(), again);
    await open("FEA-8");
    expect(text("tr.ed .nt")).toEqual(["Done work is not moved or set aside."]);
    expect(root.querySelectorAll("tr.ed select").length).toBe(0);
    press("Cancel");
    await tick();

    await open("FEA-9");
    press("Set aside");
    await tick();
    expect(calls).toEqual([]);
    expect(text("tr.ed .aside")[0]).toContain("Set FEA-9 aside? It is kept, as dropped, and counts in nothing.");
    press("Yes, set it aside");
    await until("the row closes", () => root.querySelector("tr.ed") === null);
    expect(sent(calls)).toEqual([["/api/drop", { product: "lantern", thing: "FEA-9" }]]);
    expect(again).toHaveBeenCalledTimes(1);
  });

  it("says a stale row moved, reads again and closes it; any other refusal keeps the row open with the kernel's words", async () => {
    const calls = kernelOf({ "POST /api/change": () => STALE });
    const again = vi.fn();
    draw("features", configure(), again);
    await open("FEA-9");
    put('input[aria-label="Name of FEA-9"]', "Invite a reader");
    await tick();
    press("Save");
    await until("it says so", () => root.querySelector(".err") !== null);
    expect(text(".err")[0]).toBe("That row moved since this page read it, so nothing was changed. It is read again here: look, then change it. (FEA-9 has changed since it was read.)");
    expect(again).toHaveBeenCalledTimes(1);
    expect(root.querySelector("tr.ed")).toBeNull();
    expect(calls.length).toBe(1);

    vi.unstubAllGlobals();
    kernelOf({ "POST /api/change": () => ({ status: 400, body: { error: { code: "invalid", message: "A name cannot be empty.", detail: { field: "name" } } } }) });
    await open("FEA-9");
    expect(root.querySelector(".err")).toBeNull();
    put('input[aria-label="Name of FEA-9"]', "x");
    await tick();
    press("Save");
    await until("it says so", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["Provost did not take it: A name cannot be empty."]);
    expect(root.querySelector("tr.ed")).not.toBeNull();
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
    for (const tab of [null, "outcomes", "releases", "features", "tasks", "stands"]) {
      draw(tab, configure({ secrets: [leaked] }));
      expect(root.innerHTML, String(tab)).not.toContain("not-a-real-key-123");
    }
    expect(text(".secrets .v")).toEqual(["MAIL_KEY, given 03-21 10:00"]);
    expect(root.querySelector('input[type="password"]')).toBeNull();
  });

  it("offers nothing to press where the Product can only be read here", () => {
    const locked = configure();
    locked.frame.banner = banner({ record: { ...banner().record, read_only: true } });
    for (const tab of [null, "features", "stands"]) {
      draw(tab, locked);
      // The words that open "Provost Agent" stay: he can still say something there.
      expect(text("button:not(.tell-link):not(.secw)"), String(tab)).toEqual([]);
    }
    expect(text(".locked")).toEqual(["This Product can only be read here, so nothing on this page can be changed."]);
  });

  it("says where Provost is told by its name, 'Provost Agent', on every tab, and never 'on the right'", () => {
    for (const tab of [null, "outcomes", "releases", "features", "tasks", "stands", "documents"]) {
      draw(tab);
      expect(root.textContent, String(tab)).not.toContain("on the right");
    }
    draw(null);
    expect(text("p.fine").filter((words) => words?.includes("Provost Agent"))).toEqual(["Change a row here, or say it to the Provost Agent: both change the same rows.", "Or say it to the Provost Agent: it changes these same rows. Every change shows in what changed, for you to confirm."]);
    draw("features");
    expect(text("p.fine").some((words) => words?.endsWith("Or say it to the Provost Agent."))).toBe(true);
    draw("stands");
    expect(text("p.fine").some((words) => words?.startsWith("To add one, say it to the Provost Agent, as in “From now on, …”."))).toBe(true);
  });

  it("draws every word an agent or he wrote as text, never as a page's own marks", () => {
    const mark = '<img src=x onerror="window.hit=1"><script>window.hit=1</script>';
    const data = configure({ stands: [stand(1, { text: mark, words: { say: null, text: mark, said_ms: T0 } })], secrets: [{ name: mark, given_ms: T0 }], dev: { address: mark, commit_at: mark } });
    data.features[0]!.name = mark;
    data.tasks[0]!.name = mark;
    data.outcomes[0]!.name = mark;
    data.releases[0]!.name = mark;
    for (const tab of [null, "outcomes", "releases", "features", "tasks", "stands"]) {
      draw(tab, data);
      expect(root.querySelectorAll("img, script").length, String(tab)).toBe(0);
    }
    expect(text(".std:not(.lifted) .said")).toEqual([mark]);
  });
});
