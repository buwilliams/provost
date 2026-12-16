// One Variations table per level. Line actions must stay with their row through sorting and filtering.
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { variationRow } from "./draw_support";
import { FIGURE_ROWS, page } from "../src/pages/Variations";
import { parse } from "../src/router";
import { kernelOf, until } from "./speak_made_up";
import { FEA9_COMPARE, FEA9_PAGE, column, devPreview, feaA, feaB, feaBase, featureCompare, featureStanding, outcomeCompare, productCompare } from "./variations_made_up";
import type { Compared } from "../src/api";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  vi.restoreAllMocks();
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));
const hrefs = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.getAttribute("href"));
const lineIds = () => [...root.querySelectorAll("tbody tr a.op")].map(link => Number(link.getAttribute("data-line")));
const cell = (n: number, name: string) => variationRow(root, n).querySelector<HTMLTableCellElement>('td[data-name="' + name + '"]')!;
const actions = (n: number) => cell(n, "Actions");
const words = (n: number, name: string) => clean(cell(n, name).textContent);
function figures(n: number, level: keyof typeof FIGURE_ROWS, expected: [string, string?][]) {
  const items = [...cell(n, "Progress").querySelectorAll("[data-figure]")];
  expect(items.map(item => item.getAttribute("data-figure"))).toEqual(FIGURE_ROWS[level]);
  expect(items).toHaveLength(expected.length);
  items.forEach((item, index) => {
    const [value, detail = ""] = expected[index]!;
    expect(clean(item.textContent)).toContain(FIGURE_ROWS[level][index]!);
    expect(clean(item.querySelector("b, .none")?.textContent)).toBe(value);
    expect(clean(item.querySelector("small")?.textContent)).toBe(detail);
  });
}

let again = 0;
function draw(data: Compared, address: string): void {
  const [path, query] = address.split("?");
  window.history.replaceState(null, "", address);
  again = 0;
  render(<page.View data={data} route={parse(path!, query !== undefined ? "?" + query : "")} again={() => again++} />, root);
}

describe("the Variations collection", () => {
  it("reads once, with compare, the thing and the line in view", async () => {
    const calls = kernelOf({ "GET /api/place": () => featureCompare() });
    await page.read(parse("/p/lantern/variations", "?of=FEA-9&v=4"));
    expect(calls.length).toBe(1);
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ product: "lantern", thing: "FEA-9", line: "4", compare: "true" });
  });

  it("shows the main line and every Feature variation in one sortable table", () => {
    draw(featureCompare(), FEA9_COMPARE);
    expect(text("h1")).toEqual(["Variations"]);
    expect(root.querySelectorAll("table")).toHaveLength(1);
    expect(text(".collection thead th button").map(label => label.replace(/ [↑↓↕]$/, ""))).toEqual([
      "Variation", "What it tries", "Status", "Progress", "What differs", "On DEV", "Actions",
    ]);
    expect(text(".newvar")).toEqual(["+ New variation"]);
    expect(lineIds()).toEqual([1, 4, 5]);
    expect(hrefs("tbody td:first-child a.op")).toEqual([FEA9_PAGE, FEA9_PAGE + "?v=4", FEA9_PAGE + "?v=5"]);
    expect(text("tbody .op")).toEqual(["Main line", "Variation A", "Variation B"]);
    expect(clean(variationRow(root, 1).querySelector(".tag")?.textContent)).toBe("in view");
    expect(words(4, "What it tries")).toContain("Fold each list to one line");
    expect(words(5, "What it tries")).toContain("One table for the whole list");
    figures(1, "feature", [["0 of 3"], ["Building", "1 Task open"]]);
    figures(4, "feature", [["1 of 4", "1 of its own"], ["Building"]]);
    figures(5, "feature", [["0 of 4", "1 of its own"], ["Building", "1 Task open"]]);
    expect(words(4, "What differs")).toBe("3 commits of its ownDocuments: features/FEA-9.mdTSK-8");
    expect(cell(4, "What differs").querySelector("a")?.getAttribute("href")).toBe("/p/lantern/t/TSK-8?v=4");
    expect(words(5, "What differs")).toBe("Commits of its own: not known yet");
    expect(actions(1).querySelector(".choose")).toBeNull();
    for (const n of [4, 5]) expect(actions(n).querySelector(".choose")?.textContent).toBe("Choose this one");
    expect(text(".what")[0]).toContain("agents merge it with the latest changes for you to confirm");
    expect(root.querySelector(".below")).toBeNull();
  });

  it("marks the selected line and keeps running, waiting, and behind information on the right rows", () => {
    const active = feaA({ in_view: true, running: 1, behind: { landings: 2, since_ms: Date.UTC(2026, 2, 19, 9) } });
    const data = featureCompare([
      column(feaBase({ in_view: false }), featureStanding()),
      column(active, featureStanding()),
      column(feaB({ waiting_for_room: true }), featureStanding()),
    ], { line: 4, in_view: active });
    draw(data, FEA9_COMPARE + "&v=4");
    expect(text("tbody .tag")).toEqual(["in view"]);
    expect(cell(4, "Variation").querySelector(".tag")).not.toBeNull();
    expect(words(4, "Status")).toContain("1 run at work on it");
    expect(words(4, "Status")).toContain("The main line has landed 2 changes since this began (03-19).");
    expect(words(5, "Status")).toContain("the machine is full");
  });

  it("shows Features done and the acceptance check for each Outcome line", () => {
    draw(outcomeCompare(), "/p/lantern/variations?of=OUT-3");
    expect(lineIds()).toEqual([1, 3]);
    figures(1, "outcome", [["0 of 3"], ["None yet"]]);
    figures(3, "outcome", [["1 of 3"], ["Failed"]]);
    expect(words(3, "What differs")).toBe("6 commits of its ownDocuments: outcomes/OUT-3.md");
    expect(hrefs(".below a")).toEqual(["/p/lantern/variations?of=FEA-11"]);
  });

  it("uses the Product's banner figures and keeps unmeasured progress explicit", () => {
    draw(productCompare(), "/p/lantern/variations");
    expect(lineIds()).toEqual([1, 2]);
    expect(text(".what")[0]).toContain("the main line at once");
    figures(1, "product", [["+0.116 ~", "behind"], ["55 min", "standard 60 min"], ["03-26 ~", "due 04-10"]]);
    figures(2, "product", [["no figures yet"], ["no figures yet"], ["no figures yet"]]);
    expect(words(2, "What differs")).toBe("Nothing yet.");
    expect(hrefs(".below a")).toEqual(["/p/lantern/variations?of=OUT-3", FEA9_COMPARE]);
  });

  it("shows longer requests inline and leaves the actions disabled on a read-only Product", async () => {
    const data = productCompare();
    data.frame.banner!.record.read_only = true;
    data.compare.columns[1]!.tries = "Reading lists. ".repeat(15) + "The final instruction.";
    draw(data, "/p/lantern/variations");
    expect(words(2, "What it tries")).not.toContain("The final instruction.");
    cell(2, "What it tries").querySelector("button")!.click();
    await vi.waitFor(() => expect(words(2, "What it tries")).toContain("The final instruction."));
    expect(root.querySelector(".newvar, .choose, .undo, .put, .bringback, .delete")).toBeNull();
  });

  it("opens the right page for a direct DEV confirmation beyond the first 25 rows", async () => {
    const rows = Array.from({ length: 26 }, (_, i) => column(feaB({ n: 10 + i, letter: String.fromCharCode(65 + i) }), featureStanding()));
    const last = rows[25]!.line;
    const data = featureCompare([column(feaBase(), featureStanding()), ...rows]);
    const calls = kernelOf({ "POST /api/dev": () => devPreview(last) });
    draw(data, FEA9_COMPARE + "&put=35");
    await vi.waitFor(() => expect(calls[0]?.body).toEqual({ product: "lantern", variation: 35, preview: true }));
    await vi.waitFor(() => expect(cell(35, "On DEV").querySelectorAll(".vdp.put label")).toHaveLength(2));
  });

  it("keeps the main line visible and offers the first variation", async () => {
    draw(featureCompare([column(feaBase(), featureStanding())]), FEA9_COMPARE);
    expect(lineIds()).toEqual([1]);
    expect(hrefs("tbody .op")).toEqual([FEA9_PAGE]);
    expect(actions(1).querySelector("button")).toBeNull();
    root.querySelector<HTMLButtonElement>("button.newvar")!.click();
    await until("the form is open", () => root.querySelector("form.newv") !== null);
    expect(text("form.newv h3")).toEqual(["A new variation of FEA-9"]);
  });
});

describe("live, set aside and landed variations", () => {
  const aside = () => feaB({ state: "set_aside", set_aside_ms: Date.UTC(2026, 2, 21, 9, 0) });
  const landed = () => feaA({ n: 6, letter: "C", href: FEA9_PAGE + "?v=6", state: "landed", dev: feaB().dev, chosen: { state: "landed", at_ms: Date.UTC(2026, 2, 20, 17, 45), task: null, task_href: null, reason: null, commit: "4c1e9a7" } });
  const kept = () => featureCompare([
    column(feaBase(), featureStanding()),
    column(feaA(), featureStanding()),
    column(aside(), featureStanding({ tasks_done: 1 })),
    column(landed(), featureStanding({ status: "done", tasks_done: 2, tasks_total: 2, tasks_open: 0 }), { can_undo: true }),
  ]);

  it("keeps each line's status, progress and allowed actions in the same row", () => {
    draw(kept(), FEA9_COMPARE);
    expect(root.querySelectorAll("table")).toHaveLength(1);
    expect(lineIds()).toEqual([1, 4, 5, 6]);
    expect(words(5, "Status")).toContain("Set aside");
    expect(words(6, "Status")).toContain("Landed");
    expect(words(5, "What it tries")).toContain("One table for the whole list");
    figures(5, "feature", [["1 of 3", "0 of its own"], ["Building", "1 Task open"]]);
    figures(6, "feature", [["2 of 2", "0 of its own"], ["Done"]]);
    expect(variationRow(root, 6).querySelector("a.tovet")?.getAttribute("href")).toBe("/p/lantern/changed");
    expect(words(5, "Actions")).toContain("Bring it back");
    expect(actions(5).querySelector(".delete")).not.toBeNull();
    expect(actions(6).querySelector(".undo")).not.toBeNull();
    for (const n of [5, 6]) expect(variationRow(root, n).querySelector(".choose, .put, .takeoff")).toBeNull();
  });

  it("searches names and intent, combines filters and clears them without losing sort order", async () => {
    draw(kept(), FEA9_COMPARE);
    const search = root.querySelector<HTMLInputElement>('input[aria-label="Filter by Variation"]')!;
    const status = root.querySelector<HTMLSelectElement>('select[aria-label="Filter by Status"]')!;
    const onDev = root.querySelector<HTMLSelectElement>('select[aria-label="Filter by On DEV"]')!;
    const change = (target: HTMLInputElement | HTMLSelectElement, value: string) => {
      target.value = value;
      target.dispatchEvent(new Event(target === search ? "input" : "change", { bubbles: true }));
    };
    root.querySelector<HTMLButtonElement>("th:first-child button")!.click();
    await vi.waitFor(() => expect(lineIds()).toEqual([6, 5, 4, 1]));
    change(search, "one table");
    await vi.waitFor(() => expect(lineIds()).toEqual([5]));
    change(status, "Live");
    await vi.waitFor(() => expect(text(".collection [role=status]")).toContain("No matching records."));
    change(search, "");
    await vi.waitFor(() => expect(lineIds()).toEqual([4, 1]));
    change(onDev, "On DEV");
    await vi.waitFor(() => expect(lineIds()).toEqual([4]));
    root.querySelector<HTMLButtonElement>(".finders button")!.click();
    await vi.waitFor(() => expect(lineIds()).toEqual([6, 5, 4, 1]));
    change(search, "variation B");
    await vi.waitFor(() => expect(lineIds()).toEqual([5]));
    expect(actions(5).querySelector(".bringback")).not.toBeNull();
  });

  it("'Bring it back' posts the change, says what happened and reads again", async () => {
    const calls = kernelOf({ "POST /api/change": () => ({ change: 150, line: feaB() }) });
    draw(kept(), FEA9_COMPARE);
    actions(5).querySelector<HTMLButtonElement>(".bringback")!.click();
    await until("it is read again", () => again === 1);
    expect(calls.map((c) => c.method + " " + c.path)).toEqual(["POST /api/change"]);
    expect(calls[0]!.body).toEqual({ product: "lantern", variation: 5, state: "live" });
    expect(text(".vsay")).toEqual(["Variation B of FEA-9 is back beside the line it was made from. It can be chosen or not. It is not on DEV."]);
  });

  it("'Delete…' says what goes and what stays, and needs its letter typed", async () => {
    const calls = kernelOf({ "POST /api/delete": () => ({ product: "lantern", variation: 5, deleted: true, branch: "removed", said: "Its branch is removed. What it cost stays counted." }) });
    draw(kept(), FEA9_COMPARE);
    actions(5).querySelector<HTMLButtonElement>(".delete")!.click();
    await until("the form is open", () => actions(5).querySelector("form.del") !== null);
    expect(text("tbody form.del p")[0]).toBe("Delete variation B for good. Its branch, its working copy and its own documents go, and no page shows it again. What it cost stays counted, and the entry that it was deleted stays in the history. This is the one act that cannot be taken back.");
    const form = actions(5).querySelector<HTMLFormElement>("form.del")!;
    const box = form.querySelector<HTMLInputElement>("input")!;
    const type = (value: string) => {
      box.value = value;
      box.dispatchEvent(new Event("input", { bubbles: true }));
    };
    // With nothing typed, or another letter, nothing is posted.
    form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("it is refused in the page", () => actions(5).querySelector("form.del .err") !== null);
    expect(text("tbody form.del .err")).toEqual(["Type its letter, B, to delete it. Nothing is deleted."]);
    type("A");
    await until("the letter is in", () => box.value === "A");
    form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    expect(calls.length).toBe(0);
    type("B");
    await new Promise((done) => setTimeout(done, 5));
    form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("it is read again", () => again === 1);
    expect(calls[0]!.body).toEqual({ product: "lantern", variation: 5, name: "B" });
    expect(text(".vsay")).toEqual(["Variation B is deleted. Its branch is removed. What it cost stays counted."]);
  });

  it("shows the kernel's refusal of a delete in its plain words", async () => {
    kernelOf({ "POST /api/delete": () => ({ status: 400, body: { error: { code: "invalid", message: "It is still on DEV. Take it off first.", detail: { field: "variation", reason: "on_dev" } } } }) });
    draw(kept(), FEA9_COMPARE);
    actions(5).querySelector<HTMLButtonElement>(".delete")!.click();
    await until("the form is open", () => actions(5).querySelector("form.del") !== null);
    const form = actions(5).querySelector<HTMLFormElement>("form.del")!;
    const box = form.querySelector<HTMLInputElement>("input")!;
    box.value = "B";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    await new Promise((done) => setTimeout(done, 5));
    form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("the refusal is shown", () => actions(5).querySelector("form.del .err") !== null);
    expect(text("tbody form.del .err")).toEqual(["It is still on DEV. Take it off first."]);
    expect(again).toBe(0);
  });

  it("offers no act where the Product can only be read", () => {
    const data = kept();
    data.frame.banner!.record.read_only = true;
    draw(data, FEA9_COMPARE);
    expect(root.querySelector(".newvar")).toBeNull();
    expect(root.querySelectorAll('tbody [data-name="Actions"] button, tbody .takeoff, tbody .stop, tbody a.put').length).toBe(0);
  });
});
