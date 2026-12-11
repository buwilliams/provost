// The variations of a Product, an Outcome and a Feature: the switch, Compare and "+ New variation" in the frame's
// navigation bar (item 262), the Section "This variation" for the one in view, the small form, the tags on rows, and
// the glance's count. Made-up data only.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LineRow } from "../src/api";
import { page as featurePage } from "../src/pages/Feature";
import { page as outcomePage } from "../src/pages/Outcome";
import { page as productPage } from "../src/pages/Product";
import { page as products } from "../src/pages/Products";
import { NewVariation } from "../src/parts/lines";
import { current, parse } from "../src/router";
import { Variations, Whole, sections } from "./draw_support";
import { FEA8, LANTERN, OUT2, PRODUCTS, REL2, banner, frame, glance, productsRow } from "./frame_made_up";
import { FEA9_THING, LANTERN_THING, OUT3_THING, mainLine, variation } from "./lines_made_up";
import { feature, featurePlace, outcome, outcomePlace, productPlace } from "./pages_made_up";
import { kernelOf, until } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.replaceState(null, "", "/p/lantern/f/FEA-9");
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

const FEA9 = { stop: "feature" as const, id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" };
const PAGE = "/p/lantern/f/FEA-9";
const base = (over: Partial<LineRow> = {}) => mainLine(PAGE, { compare_href: "/p/lantern/variations?of=FEA-9", ...over });
const A = (over: Partial<LineRow> = {}) => variation(4, "A", FEA9_THING, "Fold each list to one line, so a long list fits one screen.", over);
const B = (over: Partial<LineRow> = {}) => variation(5, "B", FEA9_THING, "One table for the whole list", over);
const at = (inView: LineRow) => frame([PRODUCTS, LANTERN, OUT2, REL2, FEA9], { line: inView.n, in_view: inView });

describe("the part Variations", () => {
  it("reads 'no variations' with none, and still offers a new one", () => {
    render(<Variations frame={at(base())} lines={[base()]} of="FEA-9" />, root);
    expect(text("#navbar .lines")).toEqual(["no variations+ New variation"]);
    expect(root.querySelector("#navbar .switch, #navbar .pick")).toBeNull();
    expect(root.querySelector("#navbar a.compare")).toBeNull();
    // Nothing of variations is in the content.
    expect(root.querySelector(".vin, .vline, section.sec")).toBeNull();
  });

  it("draws a segment for each live line with the start of its words, the main line in view, and the way to compare", () => {
    render(<Variations frame={at(base())} lines={[base(), A(), B()]} of="FEA-9" />, root);
    expect(text("#navbar .switch a")).toEqual(["Main line", "A", "B"]);
    expect(hrefs("#navbar .switch a")).toEqual([PAGE, PAGE + "?v=4", PAGE + "?v=5"]);
    expect(text("#navbar .switch a.on")).toEqual(["Main line"]);
    expect(root.querySelector("#navbar .switch a.on")!.getAttribute("aria-current")).toBe("true");
    // His words for a line are in its title: the switch itself holds its name alone.
    expect(root.querySelectorAll("#navbar .switch a")[1]!.getAttribute("title")).toBe("Variation A: Fold each list to one line, so a long list fits one screen.");
    expect(hrefs("#navbar a.compare")).toEqual(["/p/lantern/variations?of=FEA-9"]);
    // In order: the switch, Compare, "+ New variation"; and nothing else.
    expect(text("#navbar .lines > a.compare, #navbar .lines > button.newvar")).toEqual(["Compare", "+ New variation"]);
    expect([...root.querySelectorAll("#navbar .lines > *")].map((e) => e.className)).toEqual(["switch", "pick", "compare", "newvar"]);
    // On the main line there is no Section about a variation.
    expect(root.querySelector(".vin, section.sec")).toBeNull();
  });

  it("with one in view: marks its segment, and one row says what it tries and where its DEV stands", () => {
    const a = A({ in_view: true, running: 1, behind: { landings: 2, since_ms: Date.UTC(2026, 2, 19, 9, 0) } });
    render(<Variations frame={at(a)} lines={[base({ in_view: false }), a, B()]} of="FEA-9" />, root);
    expect(text("#navbar .switch a.on")).toEqual(["A"]);
    // It is a Section, the first, with which variation it is and where its DEV stands as its one fact.
    expect(sections(root)).toEqual(["this-variation"]);
    expect(text("section.sec .sech")).toEqual(["▾This variation · variation A of FEA-9 · not on DEV"]);
    expect(text(".vin .w")).toEqual(["Variation A tries: “Fold each list to one line, so a long list fits one screen.”"]);
    expect(text(".vin .dvh")).toEqual(["Not on DEV Put it on DEV…"]);
    expect(text(".vin .s")).toEqual(["1 run at work on it · The main line has landed 2 changes since this began (03-19)."]);
  });

  it("says where a variation's DEV stands in the row's own words, in each state", () => {
    const since = Date.UTC(2026, 2, 21, 9, 5);
    const states: [LineRow["dev"]["state"], string][] = [
      ["not_on_dev", "Not on DEV Put it on DEV…"],
      ["putting", "Agents are putting it on DEV, at your word"],
      ["on_dev", "See it on DEV"],
      ["behind", "See it on DEV"],
      ["stopping", "Stopping since 09:05"],
    ];
    for (const [state, words] of states) {
      const a = A({ in_view: true, dev: { state, his: true, address: null, form: "small, sample data", month_cents: 2400, hour_cents: 4, since_ms: since, owed: null, spent_cents: 0 } });
      render(<Variations frame={at(a)} lines={[base({ in_view: false }), a]} of="FEA-9" />, root);
      expect(text(".vin .dvh"), state).toEqual([words]);
      render(null, root);
    }
  });

  it("with one chosen: 'chosen, not yet landed' in the switch and on its row, then landed, or why it could not be", () => {
    const chosen = { state: "not_landed" as const, at_ms: Date.UTC(2026, 2, 21, 9, 0), task: "TSK-31", task_href: "/p/lantern/t/TSK-31", reason: null, commit: null };
    // Seen from the main line, the chosen one's segment says so in place of its words.
    render(<Variations frame={at(base())} lines={[base(), A({ chosen }), B({ state: "set_aside", set_aside_ms: chosen.at_ms })]} of="FEA-9" />, root);
    expect(text("#navbar .switch a")).toEqual(["Main line", "A"]);
    // The one set aside is kept: Compare is the way to it.
    expect(hrefs("#navbar a.compare")).toEqual(["/p/lantern/variations?of=FEA-9"]);
    expect(root.querySelector("#navbar a.compare")!.getAttribute("title")).toContain("set aside or landed, which are kept");
    render(null, root);

    const a = A({ in_view: true, chosen });
    render(<Variations frame={at(a)} lines={[base({ in_view: false }), a]} of="FEA-9" />, root);
    expect(text(".vin .chosen")).toEqual(["Chosen, not yet landed · TSK-31"]);
    expect(hrefs(".vin .chosen a")).toEqual(["/p/lantern/t/TSK-31"]);
    render(null, root);

    const parked = A({ in_view: true, chosen: { ...chosen, state: "could_not", reason: "cannot be joined: both changed the list's heading" } });
    render(<Variations frame={at(parked)} lines={[base({ in_view: false }), parked]} of="FEA-9" />, root);
    expect(text(".vin .chosen")).toEqual(["Chosen, could not be landed: cannot be joined: both changed the list's heading · TSK-31 · it needs you ›"]);
    render(null, root);

    // A landed one is not in the switch: Compare is the way to it, on the side-by-side page.
    const landed = A({ state: "landed", chosen: { ...chosen, state: "landed", task: null, task_href: null, commit: "4c1e9a7" } });
    render(<Variations frame={at(base())} lines={[base(), landed]} of="FEA-9" />, root);
    expect(root.querySelector("#navbar .switch")).toBeNull();
    expect(text("#navbar .lines")).toEqual(["no variationsCompare+ New variation"]);
  });

  it("on the page of another thing, says which variation is in view and gives the way back", () => {
    // FEA-8 seen with a variation of FEA-9 in view: the variation is none of FEA-8's.
    const a = A({ in_view: true });
    const fea8 = mainLine("/p/lantern/f/FEA-8", { in_view: false, compare_href: "/p/lantern/variations?of=FEA-8" });
    render(<Variations frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { line: 4, in_view: a })} lines={[fea8]} of="FEA-8" />, root);
    expect(text("#navbar .lines")).toEqual(["no variations+ New variation"]);
    expect(text("section.sec .sech")).toEqual(["▾This variation · variation A of FEA-9 · not on DEV"]);
    expect(text(".vin.elsewhere .w")).toEqual(["In variation A of FEA-9: “Fold each list to one line, so a long list fits one screen.”"]);
    expect(hrefs(".vin.elsewhere a")).toEqual([PAGE + "?v=4", "/p/lantern/f/FEA-8"]);
    expect(text(".vin.elsewhere .a")).toEqual(["Back to the main line"]);
    render(null, root);

    // A Feature seen in a variation of the Product: that variation is the base line of the Feature's own.
    const ofProduct = variation(2, "A", LANTERN_THING, "Try the list as a week planner.", { in_view: true, href: PAGE + "?v=2", compare_href: "/p/lantern/variations?of=FEA-9" });
    render(<Variations frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA9], { line: 2, in_view: ofProduct })} lines={[ofProduct]} of="FEA-9" />, root);
    expect(text(".vin.elsewhere .w")).toEqual(["In variation A of Lantern: “Try the list as a week planner.”"]);
    expect(hrefs(".vin.elsewhere .a a")).toEqual([PAGE]);
  });

  it("offers nothing to start where the Product can only be read", () => {
    render(<Variations frame={at(base())} lines={[base(), A()]} of="FEA-9" locked={true} />, root);
    expect(root.querySelector("button.newvar")).toBeNull();
    expect(text("#navbar a.compare")).toEqual(["Compare"]);
  });
});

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

  it("opens the small form as a sheet under the bar, and Esc or the button closes it: his words only, and one quiet line that it deploys nothing and where its cost goes", async () => {
    render(<Variations frame={at(base())} lines={[base()]} of="FEA-9" />, root);
    await open();
    expect(text("form.newv h3")).toEqual(["A new variation of FEA-9"]);
    expect(root.querySelectorAll("form.newv textarea, form.newv input, form.newv select").length).toBe(1);
    expect(text("form.newv .quiet")).toEqual(["Starting it deploys nothing: it goes on DEV only when you put it there, with the price first. The variation's cost is spent against Lantern's budget.", "No budget is set. No loop has been costed yet."]);
    // The other way to begin one is said by where it is, and the words open it.
    expect(text("form.newv .btns span")).toEqual(['Or begin "Try a variation:" in the Provost Agent.']);
    expect(text("form.newv .btns .tell-link")).toEqual(["Provost Agent"]);
    expect(root.textContent).not.toContain("on the right");
    // The form is the bar's own sheet, not a part of the content; the button says it is open.
    expect(root.querySelector("#navbar > .sheet > form.newv")).not.toBeNull();
    expect(root.querySelector("button.newvar")!.getAttribute("aria-expanded")).toBe("true");
    await until("Esc closes it", () => {
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
      return root.querySelector("form.newv") === null;
    });
    expect(root.querySelector("button.newvar")!.getAttribute("aria-expanded")).toBe("false");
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
    render(<Variations frame={at(base())} lines={[base()]} of="FEA-9" />, root);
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
    render(<Variations frame={at(base())} lines={[base(), A()]} of="FEA-9" />, root);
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
    render(<Variations frame={frame([PRODUCTS, LANTERN])} lines={[mainLine()]} of={null} />, root);
    await open();
    expect(text("form.newv h3")).toEqual(["A new variation of Lantern"]);
    await type("Try shelves as tabs.");
    submit();
    await until("it is posted", () => calls.length === 1);
    expect(calls[0]!.body).toEqual({ kind: "variation", product: "lantern", words: "Try shelves as tabs." });
    render(null, root);

    // An Outcome seen in variation A of the Product: its new variation is made from that line.
    const ofProduct = variation(2, "A", LANTERN_THING, "Try the list as a week planner.", { in_view: true, href: "/p/lantern/o/OUT-3?v=2", compare_href: "/p/lantern/variations?of=OUT-3" });
    render(<Variations frame={frame([PRODUCTS, LANTERN, { stop: "outcome", id: "OUT-3", name: "Offline", href: "/p/lantern/o/OUT-3?v=2" }], { line: 2, in_view: ofProduct })} lines={[ofProduct]} of="OUT-3" />, root);
    await open();
    await type("Keep the whole shelf offline.");
    submit();
    await until("it is posted", () => calls.length === 2);
    expect(calls[1]!.body).toEqual({ kind: "variation", product: "lantern", of: "OUT-3", words: "Keep the whole shelf offline.", line: 2 });
  });

  it("keeps his words in the box when the kernel refuses", async () => {
    kernelOf({ "POST /api/make": () => ({ status: 503, body: { error: { code: "read_only", message: "This Product can only be read here." } } }) });
    render(<Variations frame={at(base())} lines={[base()]} of="FEA-9" />, root);
    await open();
    await type("Fold it.");
    submit();
    await until("the refusal is said", () => root.querySelector("form.newv .err") !== null);
    expect(text("form.newv .err")).toEqual(["Provost did not take it: This Product can only be read here."]);
    expect(box().value).toBe("Fold it.");
  });
});

describe("the pages that carry the part", () => {
  it("has the switch in the bar on every tab of the Product, the Outcome and the Feature, 'This variation' first on the first tab, and the title names the variation in view", () => {
    const a = variation(2, "A", LANTERN_THING, "Try the list as a week planner.", { in_view: true });
    const place = productPlace({ lines: [mainLine("/p/lantern", { in_view: false }), a] });
    place.frame = frame([PRODUCTS, LANTERN], { line: 2, in_view: a, banner: banner({ of_line: { n: 2, main: false, letter: "A" } }) });
    render(<Whole def={productPage} data={place} route={parse("/p/lantern", "?v=2")} />, root);
    expect(text(".hd h1")).toEqual(["Lanternvariation A"]);
    expect(text(".hd h1 .tag")).toEqual(["variation A"]);
    expect(text("#navbar .switch a.on")).toEqual(["A"]);
    // No line of variations and no sentence about the one in view float in the content (item 262).
    expect(root.querySelector(".vline, p.looking, .pbar, .seg")).toBeNull();
    // Which one is in view, and where its DEV stands, is the first Section's fact; Budget is then closed.
    expect(sections(root).slice(0, 2)).toEqual(["this-variation", "budget"]);
    expect(text("section.sec.open .sech")).toEqual(["▾This variation · variation A of Lantern · not on DEV"]);
    // On another tab the title still names it, the switch is still in the bar, and the Section is not drawn.
    render(<Whole def={productPage} data={place} route={parse("/p/lantern", "?v=2&tab=releases")} />, root);
    expect(text(".hd h1 .tag")).toEqual(["variation A"]);
    expect(text("#navbar .switch a.on")).toEqual(["A"]);
    expect(sections(root)).toEqual(["releases"]);
    expect(hrefs("#navbar .tabs a")).toEqual(["/p/lantern?v=2", "/p/lantern?v=2&tab=outcomes", "/p/lantern?v=2&tab=releases", "/p/lantern?v=2&tab=features", "/p/lantern?v=2&tab=runs", "/p/lantern?v=2&tab=deploy", "/p/lantern?v=2&tab=velocity", "/p/lantern?v=2&tab=pace", "/p/lantern?v=2&tab=estimate", "/p/lantern?v=2&tab=needs"]);
    render(null, root);

    const o = variation(3, "A", OUT3_THING, "Keep the whole shelf offline.", { in_view: true });
    const out = outcomePlace({ thing: outcome(3, { name: "Offline" }), lines: [mainLine("/p/lantern/o/OUT-3", { in_view: false }), o] });
    out.frame = frame([PRODUCTS, LANTERN, { stop: "outcome", id: "OUT-3", name: "Offline", href: "/p/lantern/o/OUT-3?v=3" }], { line: 3, in_view: o });
    render(<Whole def={outcomePage} data={out} route={parse("/p/lantern/o/OUT-3", "?v=3")} />, root);
    expect(text(".hd h1")).toEqual(["OUT-3Offlinevariation A"]);
    // An Outcome has variations too (item 249): in the bar, with the one in view its first Section.
    expect(text("#navbar .switch a.on")).toEqual(["A"]);
    expect(text("section.sec.open .sech")).toEqual(["▾This variation · variation A of OUT-3 · not on DEV"]);
    // The one link the Outcome's page writes itself keeps the line in view.
    render(<Whole def={outcomePage} data={out} route={parse("/p/lantern/o/OUT-3", "?v=3&tab=features")} />, root);
    expect(hrefs("tr.grp a").every((href) => href !== null && href.endsWith("?v=3"))).toBe(true);
    expect(hrefs("tr.grp a").length).toBeGreaterThan(0);
    render(null, root);

    const f = A({ in_view: true });
    const fea = featurePlace({ thing: feature(9, { name: "Invite a reader by name" }), lines: [base({ in_view: false }), f, B()] });
    fea.frame = at(f);
    render(<Whole def={featurePage} data={fea} route={parse(PAGE, "?v=4")} />, root);
    expect(text(".hd h1")).toEqual(["FEA-9Invite a reader by namevariation A"]);
    expect(text("#navbar .switch a")).toEqual(["Main line", "A", "B"]);
    expect(text("section.sec.open .sech")).toEqual(["▾This variation · variation A of FEA-9 · not on DEV"]);
    render(<div id="menu">{featurePage.menu?.(fea, parse(PAGE, "?v=4"), { again: () => {}, close: () => {} })}</div>, root);
    expect(hrefs("#menu a.history")).toEqual(["/p/lantern/history?thing=FEA-9&v=4"]);
  });

  it("says which line is in view by the switch, and where a variation's DEV stands in the Section's fact: on DEV, being put there, a variation of a thing above", () => {
    const fea = (inView: LineRow, lines: LineRow[]) => {
      const place = featurePlace({ thing: feature(9, { name: "Invite a reader by name" }), lines });
      place.frame = at(inView);
      return place;
    };
    const fact = () => text("section.sec[data-section=this-variation] .f");
    const main = base();
    render(<Whole def={featurePage} data={fea(main, [main, A(), B()])} route={parse(PAGE, "")} />, root);
    expect(text("#navbar .switch a.on")).toEqual(["Main line"]);
    expect(fact()).toEqual([]);
    const up = A({ in_view: true, dev: { ...A().dev, his: true, state: "on_dev" } });
    render(<Whole def={featurePage} data={fea(up, [base({ in_view: false }), up])} route={parse(PAGE, "?v=4")} />, root);
    expect(fact()).toEqual(["· variation A of FEA-9 · on DEV"]);
    const putting = A({ in_view: true, dev: { ...A().dev, his: true, state: "putting" } });
    render(<Whole def={featurePage} data={fea(putting, [base({ in_view: false }), putting])} route={parse(PAGE, "?v=4")} />, root);
    expect(fact()).toEqual(["· variation A of FEA-9 · being put on DEV, at your word"]);
    // A variation of the Product in view, at a Feature that has none of its own: the Section names it, and the bar has no switch.
    const ofProduct = variation(2, "A", LANTERN_THING, "Try the list as a week planner.", { in_view: true });
    const below = featurePlace();
    below.frame = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { line: 2, in_view: ofProduct });
    render(<Whole def={featurePage} data={below} route={parse("/p/lantern/f/FEA-8", "?v=2")} />, root);
    expect(fact()).toEqual(["· variation A of Lantern · not on DEV"]);
    expect(text("#navbar .lines .none")).toEqual(["no variations"]);
  });

  it("names no variation in the title on the main line, and with no variation the bar says so in two quiet words", () => {
    render(<Whole def={featurePage} data={featurePlace()} route={parse("/p/lantern/f/FEA-8", "")} />, root);
    expect(root.querySelector(".hd h1 .tag")).toBeNull();
    expect(text("#navbar .lines .none")).toEqual(["no variations"]);
    expect(root.querySelector("p.looking, section.sec[data-section=this-variation]")).toBeNull();
    render(<div id="menu">{featurePage.menu?.(featurePlace(), parse("/p/lantern/f/FEA-8", ""), { again: () => {}, close: () => {} })}</div>, root);
    expect(hrefs("#menu a.history")).toEqual(["/p/lantern/history?thing=FEA-8"]);
  });

  it("tags the rows of Outcomes and Features that have variations, each a link to their side-by-side page with the line kept", () => {
    const place = productPlace({
      outcomes: [outcome(2, { variations: 0 }), outcome(3, { variations: 1 })],
      features: [feature(8), feature(9, { variations: 2 }), feature(11, { variations: 1, href: "/p/lantern/f/FEA-11?v=2" })],
    });
    render(<productPage.View data={place} route={parse("/p/lantern", "?tab=outcomes")} again={() => {}} />, root);
    expect(text("#outs a.vcount")).toEqual(["1 variation"]);
    expect(hrefs("#outs a.vcount")).toEqual(["/p/lantern/variations?of=OUT-3"]);
    render(<productPage.View data={place} route={parse("/p/lantern", "?tab=features")} again={() => {}} />, root);
    expect(text("table.feas a.vcount")).toEqual(["2 variations", "1 variation"]);
    expect(hrefs("table.feas a.vcount")).toEqual(["/p/lantern/variations?of=FEA-9", "/p/lantern/variations?of=FEA-11&v=2"]);
  });

  it("says nothing of variations on the glance's row: they are in the Menu once he is inside the Product", () => {
    render(<products.View data={glance([productsRow({ variations_live: 2 })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(root.querySelector(".strip a.variations")).toBeNull();
    expect(hrefs(".strip .ql a")).toEqual(["/p/lantern/changed"]);
  });
});
