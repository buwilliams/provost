// Creation belongs to Variations. The pages for individual records keep the selected line and link to its table.
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Compared } from "../src/api";
import { page as featurePage } from "../src/pages/Feature";
import { page as outcomePage } from "../src/pages/Outcome";
import { page as productPage } from "../src/pages/Product";
import { page as products } from "../src/pages/Products";
import { page as variations } from "../src/pages/Variations";
import { NewVariation } from "../src/parts/lines";
import { current, parse } from "../src/router";
import { FEA9_COMPARE, FEA9_PAGE, feaA, feaB, feaBase, featureCompare, outcomeCompare, productCompare } from "./variations_made_up";
import { banner, glance, productsRow } from "./frame_made_up";
import { FEA9_THING, LANTERN_THING, OUT3_THING, mainLine, variation } from "./lines_made_up";
import { feature, featurePlace, outcome, outcomePlace, productPlace } from "./pages_made_up";
import { kernelOf, until } from "./speak_made_up";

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

function draw(data: Compared = featureCompare(), address = FEA9_COMPARE) {
  window.history.replaceState(null, "", address);
  render(<variations.View data={data} route={current()} again={() => {}} />, root);
}

describe("'+ New variation'", () => {
  const box = () => root.querySelector<HTMLTextAreaElement>("form.newv textarea")!;
  const type = async (value: string) => {
    box().value = value;
    box().dispatchEvent(new Event("input", { bubbles: true }));
    // The page draws again with his words before he presses.
    await new Promise((done) => setTimeout(done, 0));
  };
  const submit = () => root.querySelector<HTMLFormElement>("form.newv")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
  const open = async () => {
    root.querySelector<HTMLButtonElement>("button.newvar")!.click();
    await until("the form opens", () => root.querySelector("form.newv") !== null);
  };

  it("opens and cancels an inline form with one field and the cost of starting a variation", async () => {
    draw();
    await open();
    expect(text("form.newv h3")).toEqual(["A new variation of FEA-9"]);
    expect(root.querySelectorAll("form.newv textarea, form.newv input, form.newv select").length).toBe(1);
    expect(text("form.newv .quiet")).toEqual(["Starting it deploys nothing: it goes on DEV only when you put it there, with the price first. The variation's cost is spent against Lantern's budget.", "No budget is set. No loop has been costed yet."]);
    // The other way to begin one is said by where it is, and the words open it.
    expect(text("form.newv .btns span")).toEqual(['Or begin "Try a variation:" in the Provost Agent.']);
    expect(text("form.newv .btns .tell-link")).toEqual(["Provost Agent"]);
    expect(root.textContent).not.toContain("on the right");
    expect(root.querySelector("dialog, #navbar .sheet")).toBeNull();
    expect(root.querySelector("button.newvar")?.getAttribute("aria-expanded")).toBe("true");
    root.querySelector<HTMLButtonElement>('form.newv button[type="button"]')!.click();
    await until("Cancel closes it", () => root.querySelector("form.newv") === null);
    expect(root.querySelector("button.newvar")?.getAttribute("aria-expanded")).toBe("false");
  });

  it("says the room under the nearer budget: the Product's own where that is nearer, else the nearest Release's", () => {
    const rel = { release: "REL-2", cap_cents: 100000, room_cents: 29550 };
    const room = (over: Parameters<typeof banner>[0]) => {
      render(null, root);
      render(<NewVariation product="lantern" productName="Lantern" of="FEA-9" called="FEA-9" base={null} close={() => {}} banner={banner(over)} />, root);
      return text("form.newv .quiet.room")[0];
    };
    expect(room({ spent: { ...banner().spent, nearest_cap: rel } })).toBe("$295.50 left under REL-2's budget of $1,000.00. No loop has been costed yet.");
    expect(room({ spent: { ...banner().spent, nearest_cap: rel }, product_cap: { cap_cents: 300000, room_cents: 230050, nearest: false } })).toBe("$295.50 left under REL-2's budget of $1,000.00. No loop has been costed yet.");
    expect(room({ spent: { ...banner().spent, nearest_cap: rel }, product_cap: { cap_cents: 300000, room_cents: 12050, nearest: true } })).toBe("$120.50 left under Lantern's own budget of $3,000.00. No loop has been costed yet.");
    expect(room({ spent: { ...banner().spent, nearest_cap: null }, product_cap: { cap_cents: 300000, room_cents: 230050, nearest: true } })).toBe("$2,300.50 left under Lantern's own budget of $3,000.00. No loop has been costed yet.");
    expect(room({ spent: { ...banner().spent, nearest_cap: null } })).toBe("No budget is set. No loop has been costed yet.");
  });

  it("refuses an empty box in the page, before any call", async () => {
    const calls = kernelOf({});
    draw();
    await open();
    submit();
    await until("it is refused", () => root.querySelector("form.newv .err") !== null);
    await type("   \n ");
    submit();
    await new Promise((done) => setTimeout(done, 5));
    expect(text("form.newv .err")).toEqual(["Say first what to try differently: the box is empty."]);
    expect(calls).toEqual([]);
  });

  it("posts exactly the contract's body for a Feature on the main line, and goes to the new line's address", async () => {
    const made = variation(7, "C", FEA9_THING, "Group the list by shelf.\n  Keep the order inside a shelf.");
    const calls = kernelOf({ "POST /api/make": () => ({ kind: "variation", id: "7", thing: made, say: "SAY-9", change: 143 }) });
    draw();
    await open();
    await type("Group the list by shelf.\n  Keep the order inside a shelf.");
    submit();
    await until("it is posted", () => calls.length === 1);
    expect(calls[0]!.method + " " + calls[0]!.path).toBe("POST /api/make");
    // His words go as he typed them; the main line is not named.
    expect(calls[0]!.body).toEqual({ kind: "variation", product: "lantern", of: "FEA-9", words: "Group the list by shelf.\n  Keep the order inside a shelf." });
    expect(calls[0]!.key).toMatch(/^[0-9a-f-]{36}$/);
    await until("he is at the new line", () => current().line === 7);
    expect(current().address).toBe("/p/lantern/f/FEA-9?v=7");
    expect(root.querySelector("form.newv")).toBeNull();
  });

  it("names no `of` for the Product, and the Product's variation in view as the line it is made from", async () => {
    const made = variation(8, "B", LANTERN_THING, "Try shelves as tabs.");
    const calls = kernelOf({ "POST /api/make": () => ({ kind: "variation", id: "8", thing: made, say: "SAY-9", change: 143 }) });
    draw(productCompare(), "/p/lantern/variations");
    await open();
    expect(text("form.newv h3")).toEqual(["A new variation of Lantern"]);
    await type("Try shelves as tabs.");
    submit();
    await until("it is posted", () => calls.length === 1);
    expect(calls[0]!.body).toEqual({ kind: "variation", product: "lantern", words: "Try shelves as tabs." });
    render(null, root);

    // An Outcome seen in variation A of the Product: its new variation is made from that line.
    const ofProduct = variation(2, "A", LANTERN_THING, "Try the list as a week planner.", { in_view: true, href: "/p/lantern/o/OUT-3?v=2", compare_href: "/p/lantern/variations?of=OUT-3" });
    const data = outcomeCompare();
    data.compare.columns = [{ ...data.compare.columns[0]!, line: ofProduct }];
    data.page.lines = [ofProduct];
    data.frame.in_view = ofProduct;
    data.frame.line = 2;
    draw(data, ofProduct.compare_href + "&v=2");
    expect(text("tbody a.op")).toEqual(["Product variation A"]);
    expect(hrefs("tbody a.op")).toEqual(["/p/lantern/o/OUT-3?v=2"]);
    expect(root.querySelector('tbody [data-name="Actions"] button')).toBeNull();
    await open();
    await type("Keep the whole shelf offline.");
    submit();
    await until("it is posted", () => calls.length === 2);
    expect(calls[1]!.body).toEqual({ kind: "variation", product: "lantern", of: "OUT-3", words: "Keep the whole shelf offline.", line: 2 });
  });

  it("starts a Product variation from the live Product line shown in the table", async () => {
    const data = productCompare();
    const row = data.compare.columns[1]!.line;
    data.compare.columns[0]!.line.in_view = false;
    row.in_view = true;
    data.frame.line = row.n;
    data.frame.in_view = row;
    const made = variation(9, "C", LANTERN_THING, "New approach");
    const calls = kernelOf({ "POST /api/make": () => ({ kind: "variation", id: "9", thing: made, say: "SAY-10", change: 144 }) });
    draw(data, "/p/lantern/variations?v=2");
    await open();
    expect(text("form.newv .then")[0]).toContain("variation A of Lantern");
    await type("New approach");
    submit();
    await until("new line opens", () => current().line === 9);
    expect(calls[0]!.body).toEqual({ kind: "variation", product: "lantern", words: "New approach", line: 2 });
  });

  it("keeps his words in the box when the kernel refuses", async () => {
    kernelOf({ "POST /api/make": () => ({ status: 503, body: { error: { code: "read_only", message: "This Product can only be read here." } } }) });
    draw();
    await open();
    await type("Fold it.");
    submit();
    await until("the refusal is said", () => root.querySelector("form.newv .err") !== null);
    expect(text("form.newv .err")).toEqual(["Provost did not take it: This Product can only be read here."]);
    expect(box().value).toBe("Fold it.");
  });
});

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
    const a = variation(3, "A", OUT3_THING, "Keep the whole shelf offline.", { in_view: true });
    const out = outcomePlace({ thing: outcome(3, { name: "Offline" }), lines: [mainLine(OUT3_THING.href, { in_view: false }), a] });
    out.frame = { ...outcomeCompare().frame, line: 3, in_view: a };
    render(<outcomePage.View data={out} route={parse(OUT3_THING.href, "?v=3")} again={() => {}} />, root);
    checkTitle(".hd", "Offline");
    render(<outcomePage.View data={out} route={parse(OUT3_THING.href, "?v=3&tab=features")} again={() => {}} />, root);
    expect(hrefs("tr.grp a").length).toBeGreaterThan(0);
    expect(hrefs("tr.grp a").every((href) => href?.endsWith("?v=3"))).toBe(true);
  });

  it("names the selected Feature variation and keeps it on history links", () => {
    const a = feaA({ in_view: true });
    const data = featurePlace({ thing: feature(9, { name: FEA9_THING.name }), lines: [feaBase({ in_view: false }), a, feaB()] });
    data.frame = { ...featureCompare().frame, line: 4, in_view: a };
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

  it("tags the rows of Outcomes and Features that have variations, each a link to their Variations table with the line kept", () => {
    const place = productPlace({
      outcomes: [outcome(2, { variations: 0 }), outcome(3, { variations: 1 })],
      features: [feature(8), feature(9, { variations: 2 }), feature(11, { variations: 1, href: "/p/lantern/f/FEA-11?v=2" })],
    });
    render(<productPage.View data={place} route={parse("/p/lantern", "?tab=outcomes")} again={() => {}} />, root);
    expect(text(".collection a.vcount")).toEqual(["1 variation"]);
    expect(hrefs(".collection a.vcount")).toEqual(["/p/lantern/variations?of=OUT-3"]);
    render(<productPage.View data={place} route={parse("/p/lantern", "?tab=features")} again={() => {}} />, root);
    expect(text(".collection a.vcount")).toEqual(["2 variations", "1 variation"]);
    expect(hrefs(".collection a.vcount")).toEqual(["/p/lantern/variations?of=FEA-9", "/p/lantern/variations?of=FEA-11&v=2"]);
  });

  it("says nothing of variations on the glance's row: they are in the Menu once he is inside the Product", () => {
    render(<products.View data={glance([productsRow({ variations_live: 2 })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(root.querySelector(".strip a.variations")).toBeNull();
    expect(hrefs(".strip .ql a")).toEqual([]);
  });
});
