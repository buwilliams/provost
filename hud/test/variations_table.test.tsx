// The variations of one thing, side by side: a column for each line and the same rows in the same order for every
// column, at the three levels; a column with no figures yet; what is kept under the table, with the way back and
// the explicit delete. Made-up data only.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { everySectionOpen, factOf, titles } from "./open_support";
import { FIGURE_ROWS, page } from "../src/pages/Variations";
import { parse } from "../src/router";
import { kernelOf, until } from "./speak_made_up";
import { FEA9_COMPARE, column, feaA, feaB, feaBase, featureCompare, featureStanding, outcomeCompare, productCompare } from "./variations_made_up";
import type { Compared } from "../src/api";

let root: HTMLElement;
beforeEach(() => {
  everySectionOpen();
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
const rowOf = (label: string) => [...root.querySelectorAll('.cmp tr[data-row="' + label + '"] td')].map((e) => clean(e.textContent));

let again = 0;
function draw(data: Compared, address: string): void {
  const [path, query] = address.split("?");
  window.history.replaceState(null, "", address);
  again = 0;
  render(<page.View data={data} route={parse(path!, query !== undefined ? "?" + query : "")} again={() => again++} />, root);
}

describe("the side-by-side view", () => {
  it("reads once, with compare, the thing and the line in view", async () => {
    const calls = kernelOf({ "GET /api/place": () => featureCompare() });
    await page.read(parse("/p/lantern/variations", "?of=FEA-9&v=4"));
    expect(calls.length).toBe(1);
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ product: "lantern", thing: "FEA-9", line: "4", compare: "true" });
  });

  it("a Feature: the contract's rows in order, the same labels for every column", () => {
    draw(featureCompare(), FEA9_COMPARE);
    expect(titles(root)).toEqual(["Side by side"]);
    expect(factOf(root, "side-by-side")).toBe("FEA-9 Invite a reader by name · the main line and 2 variations");
    // The breadcrumb's "FEA-9" goes back to the Feature: nothing stands above the first Section.
    expect(root.querySelector(".ph")).toBeNull();
    expect(root.firstElementChild?.matches("section.sec")).toBe(true);
    expect(text("p.what")).toEqual(["A chosen one is not landed at once: agents join it with what the line did since, about one loop, and you confirm the result. The others are set aside and kept, off DEV."]);
    expect(text(".secr .newvar")).toEqual(["+ New variation"]);
    expect(text(".cmp thead th")).toEqual(["", "Main linein viewOpen FEA-9 ›", "AOpen FEA-9 in A ›", "BOpen FEA-9 in B ›"]);
    expect(hrefs(".cmp thead a.op")).toEqual(["/p/lantern/f/FEA-9", "/p/lantern/f/FEA-9?v=4", "/p/lantern/f/FEA-9?v=5"]);
    expect(text(".cmp tbody td.rh")).toEqual(["What it tries", "Tasks", "State", "What differs in the product", "On DEV", "Choose"]);
    // Every row has a cell for every column.
    for (const tr of root.querySelectorAll(".cmp tbody tr")) expect(tr.querySelectorAll("td").length).toBe(4);
    expect(rowOf("What it tries")).toEqual(["What it tries", "The line as it stands.", "“Fold each list to one line”", "“One table for the whole list”"]);
    expect(rowOf("Tasks")).toEqual(["Tasks", "0 of 3", "1 of 41 of its own", "0 of 41 of its own"]);
    expect(rowOf("State")).toEqual(["State", "Building1 Task open", "Building", "Building1 Task open"]);
    expect(rowOf("What differs in the product")).toEqual(["What differs in the product", "–", "3 commits of its ownDocuments: features/FEA-9.mdTSK-8", "Commits of its own: not known yet"]);
    expect(hrefs('.cmp tr[data-row="What differs in the product"] a')).toEqual(["/p/lantern/t/TSK-8?v=4"]);
    expect(rowOf("Choose")).toEqual(["Choose", "The main line", "Choose this one", "Choose this one"]);
    // The column of the line in view is marked, in the head and in every row.
    expect(root.querySelectorAll(".cmp .iv").length).toBe(7);
    // B is not on DEV: said once, under the table. A Feature has nothing lower down.
    expect(text(".fine.offdev")).toEqual(["A variation that is not on DEV can be checked by where it stands; it cannot be looked at."]);
    expect(root.querySelector(".fine.below")).toBeNull();
  });

  it("an Outcome: Features done and its acceptance check, and what is lower down", () => {
    draw(outcomeCompare(), "/p/lantern/variations?of=OUT-3");
    expect(titles(root)).toEqual(["Side by side", "Lower down in OUT-3"]);
    expect(factOf(root, "below")).toBe("1 also with variations");
    expect(text(".cmp tbody td.rh")).toEqual(["What it tries", ...FIGURE_ROWS.outcome, "What differs in the product", "On DEV", "Choose"]);
    expect(rowOf("Features done")).toEqual(["Features done", "0 of 3", "1 of 3"]);
    expect(rowOf("Acceptance check")).toEqual(["Acceptance check", "None yet", "Failed"]);
    expect(rowOf("What differs in the product")).toEqual(["What differs in the product", "–", "6 commits of its ownDocuments: outcomes/OUT-3.md"]);
    expect(text(".fine.below")).toEqual(["Lower down in OUT-3, also with variations: FEA-11 · 1, none on DEV. They belong to the line they were made from: choose another, and they are set aside with it, off DEV."]);
    expect(hrefs(".fine.below a")).toEqual(["/p/lantern/variations?of=FEA-11"]);
  });

  it("a Product: the banner's figures in the banner's words, and 'no figures yet' in a column that has none", () => {
    draw(productCompare(), "/p/lantern/variations");
    expect(factOf(root, "side-by-side")).toBe("Lantern · the main line and 1 variation");
    expect(text("p.what")).toEqual(["A chosen one is the main line at once, nothing merged. The others are set aside and kept, off DEV."]);
    expect(text(".cmp tbody td.rh")).toEqual(["What it tries", "Velocity", "Pace", "Estimate for completion", "What differs in the product", "On DEV", "Choose"]);
    expect(rowOf("Velocity")).toEqual(["Velocity", "+0.116 ~behind", "no figures yet"]);
    expect(rowOf("Pace")).toEqual(["Pace", "55 minstandard 60 min", "no figures yet"]);
    expect(rowOf("Estimate for completion")).toEqual(["Estimate for completion", "03-26 ~due 04-10", "no figures yet"]);
    expect(rowOf("What differs in the product")).toEqual(["What differs in the product", "–", "Nothing yet."]);
    expect(text(".fine.below a")).toEqual(["OUT-3 · 1, none on DEV", "FEA-9 · 2, 1 on DEV"]);
  });

  it("with no variation and nothing kept, says so and what a variation is", () => {
    draw(featureCompare([column(feaBase(), featureStanding())]), FEA9_COMPARE);
    expect(text("p.what")).toEqual(["FEA-9 has one line, and no variation yet."]);
    expect(text(".card .how")).toEqual(["Start one from your words, here or in the Provost Agent. Once there is one, the lines are set side by side on this page: what each tries, where it stands, what differs, and whether it is on DEV."]);
    expect(root.querySelector(".cmp")).toBeNull();
    expect(text(".card .q1")).toEqual(["A variation is another line for FEA-9, beside the main line. It has all its own data. It goes on DEV only when you put it there."]);
  });

  it("'+ New variation' opens the small form in place, for this thing", () => {
    draw(featureCompare(), FEA9_COMPARE);
    root.querySelector<HTMLButtonElement>(".secr .newvar")!.click();
    return until("the form is open", () => root.querySelector("form.newv") !== null).then(() => expect(text("form.newv h3")).toEqual(["A new variation of FEA-9"]));
  });
});

describe("what is set aside or landed, under the columns", () => {
  const aside = () => feaB({ state: "set_aside", set_aside_ms: Date.UTC(2026, 2, 21, 9, 0) });
  const landed = () => feaA({ n: 6, state: "landed", dev: feaB().dev, chosen: { state: "landed", at_ms: Date.UTC(2026, 2, 20, 17, 45), task: null, task_href: null, reason: null, commit: "4c1e9a7" } });
  const kept = () => featureCompare([column(feaBase(), featureStanding()), column(feaA(), featureStanding()), column(aside(), featureStanding({ tasks_done: 1 })), column(landed(), featureStanding({ status: "done", tasks_done: 2, tasks_total: 2 }), { can_undo: true })]);

  it("draws them after the live columns, quiet, each with what it can still do", () => {
    draw(kept(), FEA9_COMPARE);
    expect(text(".cmp thead th b")).toEqual(["Main line", "A"]);
    expect(titles(root)).toEqual(["Side by side", "Set aside or landed, and kept"]);
    expect(factOf(root, "kept")).toBe("2 · nothing in them runs; all of each is kept");
    expect(text(".vrow .nm")).toEqual(["Variation B", "Variation A"]);
    expect(text(".vrow .w")).toEqual(["“One table for the whole list”", "“Fold each list to one line”"]);
    expect(text(".vrow .s")).toEqual(["Set aside · Building · 1 of 3 Tasks", "Landed · the result is yours to confirm › · Done · 2 of 2 Tasks"]);
    expect(hrefs(".vrow .s a.tovet")).toEqual(["/p/lantern/changed"]);
    expect(text(".vrow .a")).toEqual(["Bring it backDelete…", "Undo"]);
  });

  it("'Bring it back' posts the change, says what happened and reads again", async () => {
    const calls = kernelOf({ "POST /api/change": () => ({ change: 150, line: feaB() }) });
    draw(kept(), FEA9_COMPARE);
    root.querySelector<HTMLButtonElement>(".vrow .bringback")!.click();
    await until("it is read again", () => again === 1);
    expect(calls.map((c) => c.method + " " + c.path)).toEqual(["POST /api/change"]);
    expect(calls[0]!.body).toEqual({ product: "lantern", variation: 5, state: "live" });
    expect(text(".vsay")).toEqual(["Variation B of FEA-9 is back beside the line it was made from. It can be chosen or not. It is not on DEV."]);
  });

  it("'Delete…' says what goes and what stays, and needs its letter typed", async () => {
    const calls = kernelOf({ "POST /api/delete": () => ({ product: "lantern", variation: 5, deleted: true, branch: "removed", said: "Its branch is removed. What it cost stays counted." }) });
    draw(kept(), FEA9_COMPARE);
    root.querySelector<HTMLButtonElement>(".vrow .delete")!.click();
    await until("the form is open", () => root.querySelector(".vrow form.del") !== null);
    expect(text(".vrow form.del p")[0]).toBe("Delete variation B for good. Its branch, its working copy and its own documents go, and no page shows it again. What it cost stays counted, and the entry that it was deleted stays in the history. This is the one act that cannot be taken back.");
    const form = root.querySelector<HTMLFormElement>(".vrow form.del")!;
    const box = form.querySelector<HTMLInputElement>("input")!;
    const type = (value: string) => {
      box.value = value;
      box.dispatchEvent(new Event("input", { bubbles: true }));
    };
    // With nothing typed, or another letter, nothing is posted.
    form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("it is refused in the page", () => root.querySelector(".vrow form.del .err") !== null);
    expect(text(".vrow form.del .err")).toEqual(["Type its letter, B, to delete it. Nothing is deleted."]);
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
    root.querySelector<HTMLButtonElement>(".vrow .delete")!.click();
    await until("the form is open", () => root.querySelector(".vrow form.del") !== null);
    const form = root.querySelector<HTMLFormElement>(".vrow form.del")!;
    const box = form.querySelector<HTMLInputElement>("input")!;
    box.value = "B";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    await new Promise((done) => setTimeout(done, 5));
    form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("the refusal is shown", () => root.querySelector(".vrow form.del .err") !== null);
    expect(text(".vrow form.del .err")).toEqual(["It is still on DEV. Take it off first."]);
    expect(again).toBe(0);
  });

  it("offers no act where the Product can only be read", () => {
    const data = kept();
    data.frame.banner!.record.read_only = true;
    draw(data, FEA9_COMPARE);
    expect(root.querySelector(".secr .newvar")).toBeNull();
    expect(root.querySelectorAll(".cmp button.choose, .vrow button, .cmp .takeoff, .cmp a.put").length).toBe(0);
  });
});
