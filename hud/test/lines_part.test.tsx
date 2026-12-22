// Creation belongs to Variations. The pages for individual records keep the selected line and link to its table.
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as featurePage } from "../src/pages/Feature";
import { page as outcomePage } from "../src/pages/Outcome";
import { page as productPage } from "../src/pages/Product";
import { page as products } from "../src/pages/Products";
import { parse } from "../src/router";
import { FEA9_COMPARE, FEA9_PAGE, feaA, feaB, feaBase } from "./variations_made_up";
import { glance, productsRow } from "./frame_made_up";
import { FEA9_THING, LANTERN_THING, OUT3_THING, mainLine, variation } from "./lines_made_up";
import { feature, featurePlace, outcome, outcomePlace, productPlace } from "./pages_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.replaceState(null, "", FEA9_COMPARE);
  window.localStorage.clear();
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));
const hrefs = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.getAttribute("href"));

describe("variation context on individual pages", () => {
  function checkTitle(scope: string, name: string) {
    expect(text(scope + " h1")).toEqual([name + "variation A"]);
    expect(root.querySelector("section[data-section=this-variation], .vin, .choose, .dvp, .newvar")).toBeNull();
  }

  it("shows the selected Product variation in the heading and keeps its releases available", () => {
    const a = variation(2, "A", LANTERN_THING, "Try the list as a week planner.", { in_view: true });
    const place = productPlace({ lines: [mainLine(LANTERN_THING.href, { in_view: false }), a] });
    place.frame.in_view = a;
    place.frame.line = 2;
    place.frame.banner!.of_line = { n: 2, main: false, letter: "A" };
    render(<productPage.View data={place} route={parse("/p/lantern", "?v=2")} again={() => {}} />, root);
    checkTitle(".overview", "Lantern");
    render(<productPage.View data={place} route={parse("/p/lantern", "?v=2&tab=releases")} again={() => {}} />, root);
    expect(root.querySelector(".overview")).toBeNull();
    expect(root.querySelector("table[aria-label=Releases]")).not.toBeNull();
  });

  it("keeps the Outcome line on links to its Features", () => {
    const a = variation(3, "A", LANTERN_THING, "Keep the whole shelf offline.", { in_view: true });
    const out = outcomePlace({ thing: outcome(3, { name: "Offline" }), lines: [mainLine(OUT3_THING.href, { in_view: false }), a] });
    out.frame = { ...out.frame, line: 3, in_view: a };
    render(<outcomePage.View data={out} route={parse(OUT3_THING.href, "?v=3")} again={() => {}} />, root);
    checkTitle(".hd", "Offline");
    render(<outcomePage.View data={out} route={parse(OUT3_THING.href, "?v=3&tab=features")} again={() => {}} />, root);
    expect(hrefs("tr.grp a").length).toBeGreaterThan(0);
    expect(hrefs("tr.grp a").every((href) => href?.endsWith("?v=3"))).toBe(true);
  });

  it("names the selected Feature variation and keeps it on history links", () => {
    const a = feaA({ in_view: true });
    const data = featurePlace({ thing: feature(9, { name: FEA9_THING.name }), lines: [feaBase({ in_view: false }), a, feaB()] });
    data.frame = { ...data.frame, line: 4, in_view: a };
    const route = parse(FEA9_PAGE, "?v=4");
    render(<featurePage.View data={data} route={route} again={() => {}} />, root);
    checkTitle(".hd", FEA9_THING.name);
    render(<div id="menu">{featurePage.menu?.(data, route, { again: () => {}, close: () => {} })}</div>, root);
    expect(hrefs("#menu a.history")).toEqual(["/p/lantern/history?thing=FEA-9&v=4"]);
  });

  it("keeps the main line heading and history free of variation labels", () => {
    const route = parse("/p/lantern/f/FEA-8", "");
    render(<featurePage.View data={featurePlace()} route={route} again={() => {}} />, root);
    expect(root.querySelector(".hd h1 .tag, section[data-section=this-variation]")).toBeNull();
    render(<div id="menu">{featurePage.menu?.(featurePlace(), route, { again: () => {}, close: () => {} })}</div>, root);
    expect(hrefs("#menu a.history")).toEqual(["/p/lantern/history?thing=FEA-8"]);
  });

  it("does not advertise record-level Variations on individual rows", () => {
    const place = productPlace({
      outcomes: [outcome(2, { variations: 0 }), outcome(3, { variations: 1 })],
      features: [feature(8), feature(9, { variations: 2 }), feature(11, { variations: 1, href: "/p/lantern/f/FEA-11?v=2" })],
    });
    render(<productPage.View data={place} route={parse("/p/lantern", "?tab=outcomes")} again={() => {}} />, root);
    expect(root.querySelector(".collection a.vcount")).toBeNull();
    render(<productPage.View data={place} route={parse("/p/lantern", "?tab=features")} again={() => {}} />, root);
    expect(root.querySelector(".collection a.vcount")).toBeNull();
  });

  it("says nothing of variations on the glance's row: they are in the Menu once he is inside the Product", () => {
    render(<products.View data={glance([productsRow({ variations_live: 2 })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(root.querySelector(".strip a.variations")).toBeNull();
    expect(hrefs(".strip .ql a")).toEqual([]);
  });
});
