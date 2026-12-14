// Making the next thing down from his words alone: "+ New" at the head of each list, and a new Product at the glance.

import { render } from "preact";
import type { ComponentChildren } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as featurePage } from "../src/pages/Feature";
import { page as outcomePage } from "../src/pages/Outcome";
import { page as productPage } from "../src/pages/Product";
import { page as productsPage } from "../src/pages/Products";
import { page as releasePage } from "../src/pages/Release";
import { parse } from "../src/router";
import { banner, glance, productsRow } from "./frame_made_up";
import { featurePlace, outcomePlace, productPlace, release, releasePlace } from "./pages_made_up";
import { kernelOf, type, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.replaceState(null, "", "/p/lantern");
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const button = (label: string) => [...root.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label)!;
const tick = () => new Promise((done) => setTimeout(done, 0));
const sent = (calls: Called[]) => calls.map((call) => [call.path, call.body]);
const made = (kind: string, id: string) => ({ kind, id, thing: {}, say: "SAY-9", change: 143 });
const WORDS = "A reader can lend a book to a friend.\nIt comes back after two weeks.\n\nNothing is lent twice.";

/** Press a list's "+ New", say it in his words, and start it. Answers the calls the kernel got and how often the page read again. */
async function start(view: (again: () => void) => ComponentChildren, label: string, id: string, words = WORDS) {
  const calls = kernelOf({ "POST /api/make": (call) => made(String(call.body!["kind"]), id) });
  const again = vi.fn();
  render(view(again), root);
  button(label).click();
  await tick();
  type(root.querySelector<HTMLTextAreaElement>("form.nf textarea")!, words);
  await tick();
  button("Start it").click();
  await until("the form closes", () => root.querySelector("form.nf") === null);
  return { calls, again };
}

describe("+ New, at the head of each list", () => {
  it.each(["Outcome", "Release", "Feature"])("can save a new %s without starting agent work", async (noun) => {
    const kind = noun.toLowerCase();
    const calls = kernelOf({ "POST /api/make": () => made(kind, "TEST-4") });
    render(<productPage.View data={productPlace()} route={parse("/p/lantern", "?tab=" + kind + "s")} again={() => {}} />, root);
    button("+ Add " + noun).click();
    await tick();
    type(root.querySelector<HTMLTextAreaElement>("form.nf textarea")!, WORDS);
    root.querySelector<HTMLInputElement>(".startPaused input")!.click();
    await tick();
    button("Save paused").click();
    await until("the form closes", () => root.querySelector("form.nf") === null);
    expect(sent(calls)).toEqual([["/api/make", { kind, product: "lantern", words: WORDS, paused: true }]]);
  });


  it("opens one box in place on the Product, asks nothing but his words, and refuses an empty box", async () => {
    const calls = kernelOf({ "POST /api/make": () => made("outcome", "OUT-4") });
    render(<productPage.View data={productPlace()} route={parse("/p/lantern", "?tab=outcomes")} again={() => {}} />, root);
    expect(root.querySelector("form.nf")).toBeNull();
    button("+ Add Outcome").click();
    await tick();
    expect(text("form.nf h3")).toEqual(["A new Outcome of Lantern"]);
    expect(text("form.nf .h")[0]).toContain("in your words");
    expect(root.querySelectorAll("form.nf textarea, form.nf input:not(.specFile,[type=checkbox]), form.nf select").length).toBe(1);
    expect(root.querySelector("form.nf textarea")?.getAttribute("aria-label")).toBe("In your words");
    expect(root.querySelector("form.nf input.specFile")).not.toBeNull();
    expect(root.querySelector("form.nf button.tell-link")).toBeNull();

    button("Start it").click();
    await tick();
    expect(text("form.nf .err")).toEqual(["Say it in your words first: the box is empty."]);
    type(root.querySelector<HTMLTextAreaElement>("form.nf textarea")!, "  \n ");
    await tick();
    button("Start it").click();
    await tick();
    expect(calls).toEqual([]);

    button("Cancel").click();
    await tick();
    expect(root.querySelector("form.nf")).toBeNull();
  });

  it("sends exactly the kind, the Product and his words, kept as typed, and reads the list again", async () => {
    const outcome = await start((again) => <productPage.View data={productPlace()} route={parse("/p/lantern", "?tab=outcomes")} again={again} />, "+ Add Outcome", "OUT-4");
    expect(sent(outcome.calls)).toEqual([["/api/make", { kind: "outcome", product: "lantern", words: WORDS }]]);
    expect(outcome.calls[0]!.key).not.toBeNull();
    expect(outcome.again).toHaveBeenCalledTimes(1);
    render(null, root);

    const release = await start((again) => <productPage.View data={productPlace()} route={parse("/p/lantern", "?tab=releases")} again={again} />, "+ Add Release", "REL-5");
    expect(sent(release.calls)).toEqual([["/api/make", { kind: "release", product: "lantern", words: WORDS }]]);
  });

  it("creates a Release on the variation being viewed", async () => {
    const release = await start((again) => <productPage.View data={productPlace()} route={parse("/p/lantern", "?v=3&tab=releases")} again={again} />, "+ Add Release", "REL-5");
    expect(sent(release.calls)).toEqual([["/api/make", { kind: "release", product: "lantern", line: 3, words: WORDS }]]);
  });

  it("makes a Feature in the Outcome he is at, or in the Release he is at", async () => {
    const inOutcome = await start((again) => <outcomePage.View data={outcomePlace()} route={parse("/p/lantern/o/OUT-2", "?tab=features")} again={again} />, "+ Add Feature", "FEA-20");
    expect(text("form.nf")).toEqual([]);
    expect(sent(inOutcome.calls)).toEqual([["/api/make", { kind: "feature", product: "lantern", words: WORDS, outcome: "OUT-2" }]]);
    expect(inOutcome.again).toHaveBeenCalledTimes(1);
    render(null, root);

    const inRelease = await start((again) => <releasePage.View data={releasePlace()} route={parse("/p/lantern/r/REL-2", "?tab=features")} again={again} />, "+ Add Feature", "FEA-21");
    expect(sent(inRelease.calls)).toEqual([["/api/make", { kind: "feature", product: "lantern", words: WORDS, release: "REL-2" }]]);
  });

  it("names the place in the form's title, and makes a Task serving the Feature he is at", async () => {
    render(<outcomePage.View data={outcomePlace()} route={parse("/p/lantern/o/OUT-2", "?tab=features")} again={() => {}} />, root);
    button("+ Add Feature").click();
    await tick();
    expect(text("form.nf h3")).toEqual(["A new Feature in OUT-2"]);
    render(null, root);

    const task = await start((again) => <featurePage.View data={featurePlace()} route={parse("/p/lantern/f/FEA-8", "?tab=tasks")} again={again} />, "+ Add Task", "TSK-30", "Put the newest page first in the list, not second.");
    expect(sent(task.calls)).toEqual([["/api/make", { kind: "task", product: "lantern", words: "Put the newest page first in the list, not second.", features: ["FEA-8"] }]]);
    expect(task.again).toHaveBeenCalledTimes(1);
  });

  it("shows the kernel's refusal with his words kept in the box", async () => {
    kernelOf({ "POST /api/make": () => ({ status: 400, body: { error: { code: "invalid", message: "FEA-8 is dropped.", detail: { field: "features" } } } }) });
    const again = vi.fn();
    render(<featurePage.View data={featurePlace()} route={parse("/p/lantern/f/FEA-8", "?tab=tasks")} again={again} />, root);
    button("+ Add Task").click();
    await tick();
    type(root.querySelector<HTMLTextAreaElement>("form.nf textarea")!, WORDS);
    await tick();
    button("Start it").click();
    await until("the refusal is shown", () => root.querySelector("form.nf .err") !== null);
    expect(text("form.nf .err")).toEqual(["Provost did not take it: FEA-8 is dropped."]);
    expect(root.querySelector<HTMLTextAreaElement>("form.nf textarea")!.value).toBe(WORDS);
    expect(again).not.toHaveBeenCalled();
  });

  it("offers nothing where the Product can only be read here, or in a Release that is met", () => {
    const locked = productPlace();
    locked.frame.banner = banner({ record: { ...banner().record, read_only: true } });
    for (const tab of ["", "?tab=outcomes", "?tab=releases"]) {
      render(<productPage.View data={locked} route={parse("/p/lantern", tab)} again={() => {}} />, root);
      expect(text(".add")).toEqual([]);
      render(null, root);
    }
    render(<releasePage.View data={releasePlace({ thing: release(1, { state: "met", met_ms: Date.UTC(2026, 2, 10, 18, 0) }) })} route={parse("/p/lantern/r/REL-1", "?tab=features")} again={() => {}} />, root);
    expect(text("section.sec .sech .t")).toEqual(["Features"]);
    expect(text(".add")).toEqual([]);
  });

  it("links directly to Budget and dates from Releases", () => {
    for (const tab of ["", "?tab=outcomes", "?tab=releases", "?tab=features", "?tab=runs"]) {
      render(<productPage.View data={productPlace()} route={parse("/p/lantern", tab)} again={() => {}} />, root);
      expect(!!root.querySelector("a[href$='/configure?tab=budget']")).toBe(tab==="?tab=releases");
      render(null, root);
    }
    render(<productsPage.View data={glance([productsRow()], 1)} route={parse("/", "")} again={() => {}} />, root);
    expect([...root.querySelectorAll(".strip .ql a")].map((a) => [a.textContent, a.getAttribute("href")])).toEqual([]);
  });
});
