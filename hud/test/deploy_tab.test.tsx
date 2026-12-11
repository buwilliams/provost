// The Product's Deploy tab (items 264, 266, 267): the sixth tab, its three Sections, the three bars always drawn
// with one mark each, the variations and his decisions about them under DEV, the machines moved here from the cost
// figure's page, what each bar asks behind one press, and the empty states said truthfully. Made-up data only.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Deploy, LineRow, Needs, PlaceAt } from "../src/api";
import { crumbsOf } from "../src/frame/crumbs";
import { page as productPage } from "../src/pages/Product";
import { ApiError } from "../src/api";
import { asksFact, countOf, foundWords, machinesFact, upWords, whenOf } from "../src/parts/deploy";
import { CheckList } from "../src/parts/rows";
import { parse } from "../src/router";
import { LANDED, NEWEST, SERVED_PASS, bar, barCheck, emptyDeploy, lanternDeploy, today } from "./deploy_made_up";
import { Whole, expectOneFirst, openSections, sections } from "./draw_support";
import { LANTERN, PRODUCTS, T0, frame } from "./frame_made_up";
import { LANTERN_THING, mainLine, variation } from "./lines_made_up";
import { factOf, foldTo } from "./open_support";
import { check, kernel, needsRead, productPlace } from "./pages_made_up";
import { kernelOf, until } from "./speak_made_up";
import { devOf, devPreview } from "./variations_made_up";

let root: HTMLElement;
beforeEach(() => {
  window.localStorage.clear();
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.history.replaceState(null, "", "/");
});

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string, under: ParentNode = root) => [...under.querySelectorAll(selector)].map((e) => clean(e.textContent));
const rowOf = (name: string) => root.querySelector<HTMLElement>('.bars .bar[data-bar="' + name + '"]')!;
/** One bar as he reads it: its standing, its first line, then each second line as "label: words". */
const said = (name: string) => [clean(rowOf(name).querySelector(".bs")!.textContent), clean(rowOf(name).querySelector(".bd")!.textContent), ...[...rowOf(name).querySelectorAll(".sub")].map((sub) => clean(sub.querySelector(".sl")!.textContent) + ": " + clean(sub.querySelector(".sd")!.textContent))];
const markOf = (el: Element) => [...el.classList].find((name) => name === "pass" || name === "red" || name === "none");

const A = (over: Partial<LineRow> = {}) => variation(2, "A", LANTERN_THING, "Try a variation: the reading list as a week planner.", { in_view: false, ...over });
const SEARCH = "?tab=deploy";

function draw(deploy: Deploy | undefined, lines: LineRow[] = [mainLine()], more: { search?: string; ready?: number[]; again?: () => void; frame?: Parameters<typeof frame>[1]; read_only?: boolean } = {}): void {
  const search = more.search ?? SEARCH;
  window.history.replaceState(null, "", "/p/lantern" + search);
  const place = productPlace({ lines, ...(deploy !== undefined ? { deploy } : {}) });
  const view = lines.find((row) => row.in_view) ?? lines[0]!;
  const data: PlaceAt<"product"> & { ready?: number[] } = { ...place, frame: frame([PRODUCTS, LANTERN], { line: view.n, in_view: view, ...more.frame }), ready: more.ready ?? [] };
  render(<Whole def={productPage} data={data} route={parse("/p/lantern", search)} again={more.again} />, root);
}

describe("the Deploy tab of a Product", () => {
  it("is the sixth tab, after Runs, at ?tab=deploy, with Deploy in the breadcrumb", () => {
    draw(lanternDeploy());
    expect(text("#navbar .tabs a").slice(0, 6)).toEqual(["Product", "Outcomes", "Releases", "Features", "Runs", "Deploy"]);
    // After it stand the four the banner's cells open (item 273).
    expect(text("#navbar .tabs a").slice(6)).toEqual(["Velocity", "Pace", "Estimate", "Needs you"]);
    expect(text("#navbar .tabs a.on")).toEqual(["Deploy"]);
    expect(root.querySelector("#navbar .tabs a.on")!.getAttribute("href")).toBe("/p/lantern?tab=deploy");
    const crumbs = crumbsOf(frame([PRODUCTS, LANTERN]), parse("/p/lantern", SEARCH));
    expect(crumbs.map((part) => part.label)).toEqual(["Products", "Lantern", "Deploy"]);
    expect(crumbs[2]!.tab).toBe(true);
  });

  it("draws three Sections, the bars open and the other two folded, each with one short fact and no sentence", async () => {
    draw(lanternDeploy());
    expect(sections(root)).toEqual(["bars", "machines", "asks"]);
    expectOneFirst(root);
    expect(openSections(root)).toEqual(["bars"]);
    expect(text("section.sec .sech .t")).toEqual(["Bars", "Machines", "What each bar asks"]);
    expect(factOf(root, "machines")).toBe("1 up · 1 down · ~$7.11 so far");
    expect(factOf(root, "asks")).toBe("2 default · 1 its own");
    expect(root.querySelector('section.sec[data-section="bars"] .secb p')).toBeNull();
    // The first fact is the three marks themselves, said while it is folded: open, the rows just below say the same.
    expect(root.querySelector('section.sec[data-section="bars"] .sech .bmk')).toBeNull();
    await foldTo(root, "bars", false);
    expect([...root.querySelectorAll('section.sec[data-section="bars"] .sech .bmk')].map((mark) => mark.getAttribute("data-bar") + " " + markOf(mark))).toEqual(["main pass", "dev pass", "prod red"]);
  });

  it("says each bar's question beside its name: a bar is a question about quality, not a place", () => {
    draw(emptyDeploy());
    expect([...root.querySelectorAll(".bars .bar")].map((row) => [clean(row.querySelector(".bn")!.textContent), clean(row.querySelector(".bq")!.textContent)])).toEqual([
      ["MAIN", "May it join the line?"],
      ["DEV", "May it be put where you look at it?"],
      ["PROD", "May it be released?"],
    ]);
  });

  it("always draws MAIN, DEV and PROD, in that order, one mark each: a pass, a red and none differ in shape", () => {
    draw(lanternDeploy({ bars: [lanternDeploy().bars[0]!, lanternDeploy().bars[2]!, bar("prod")].map((row, i) => ({ ...row, bar: (["main", "dev", "prod"] as const)[i]! })) }));
    expect(text(".bars .bar .bn")).toEqual(["MAIN", "DEV", "PROD"]);
    expect([...root.querySelectorAll(".bars .bar")].map(markOf)).toEqual(["pass", "red", "none"]);
    expect([...root.querySelectorAll(".bars .bar > .bmk")].map((mark) => clean(mark.textContent))).toEqual(["●", "✕", "○"]);
    expect([...root.querySelectorAll(".bars .bar > .bmk [role=img]")].map((mark) => mark.getAttribute("aria-label"))).toEqual(["MAIN: pass", "DEV: red", "PROD: no check recorded"]);
    expect(text(".bars .bar .bs")).toEqual(["pass", "red", "no check recorded"]);
    // Three questions, not a pipeline of places: nothing points from one bar to the next.
    expect(root.querySelector(".bars")!.textContent).not.toMatch(/[→➜▶]|->/);
  });

  it("says of each bar the commit it was said of, what is there now and what is next", () => {
    draw(lanternDeploy(), [mainLine("/p/lantern", { running: 2 })]);
    expect(said("main")).toEqual(["pass", "4f2a91c0FEA-9 Invite a reader by name · 212 passed · 03-20 16:00", "next: 2 runs at work"]);
    expect(rowOf("main").querySelector("a.thing")!.getAttribute("href")).toBe("/p/lantern/f/FEA-9");
    expect(text(".br .branch", rowOf("main"))).toEqual(["branch main"]);
    expect(said("dev")).toEqual(["pass", "9b1d3e5a3 of 3 jobs · 09:18", "on DEV: 9b1d3e5asince 09:20 · lantern-dev.test", "next: 1 pass landed since it was asked · 1 commit not on DEV"]);
    expect(said("prod")).toEqual(["red", "9b1d3e5awhole suite 209 of 212 · speed 16 of 20 · 10:40, 38 min", "next: 1 pass landed since it was asked · REL-2 Shelves: 4 of 6 Features done"]);
    expect(rowOf("prod").querySelector(".sub a.thing")!.getAttribute("href")).toBe("/p/lantern/r/REL-2");
    // PROD is no place: nothing about an address is said of it.
    expect(rowOf("prod").querySelector(".serves")).toBeNull();
  });

  it("says a commit by the Feature of the pass that landed it, and says so where DEV serves a commit its bar was not asked of", () => {
    const deploy = lanternDeploy();
    draw({ ...deploy, bars: [deploy.bars[0]!, { ...deploy.bars[1]!, commit: NEWEST, short: "4f2a91c0", pass: LANDED, since: 0 }, { ...deploy.bars[2]!, pass: SERVED_PASS }], dev: { ...deploy.dev!, pass: SERVED_PASS, asked: false } });
    // What is deployed is a Feature he knows, not only eight hex digits.
    expect(said("dev").slice(0, 3)).toEqual(["pass", "4f2a91c0FEA-9 Invite a reader by name · 3 of 3 jobs · 09:18", "on DEV: 9b1d3e5aFEA-8 Share a list by its link · since 09:20 · lantern-dev.test · not the commit the bar was asked of"]);
    expect(rowOf("dev").querySelector(".serves a.thing")!.getAttribute("href")).toBe("/p/lantern/f/FEA-8");
    expect(said("prod")[1]).toBe("9b1d3e5aFEA-8 Share a list by its link · whole suite 209 of 212 · speed 16 of 20 · 10:40, 38 min");
    // Asked of the commit it serves, nothing more is said.
    render(null, root);
    draw(lanternDeploy());
    expect(rowOf("dev").querySelector(".notasked")).toBeNull();
  });

  it("says what is coming up at MAIN: the passes landed since it was asked, and a pass at work turned back there", () => {
    const deploy = lanternDeploy();
    const red = barCheck(20, { passed: 211, failed: 3 });
    draw({ ...deploy, bars: [{ ...deploy.bars[0]!, since: 2 }, deploy.bars[1]!, deploy.bars[2]!], coming: [{ loop: "LOOP-9", feature: "FEA-9", name: "Invite a reader by name", standing: "red", checks: [red] }] }, [mainLine("/p/lantern", { running: 1 })]);
    expect(said("main")[2]).toBe("next: 2 passes landed since it was asked · FEA-9 Invite a reader by name red at MAIN, 211 of 214, not landed · 1 run at work");
    // The mark is still what last joined the line; the red is what is coming, and is said in the accent.
    expect(said("main")[0]).toBe("pass");
    expect(text(".coming.red b.red", rowOf("main"))).toEqual(["red at MAIN"]);
    // A Feature this page does not list is said as words, never a link with no address.
    render(null, root);
    draw({ ...deploy, landed: { ...LANDED, feature: "FEA-99", name: "Gone" }, bars: [{ ...deploy.bars[0]!, pass: { ...LANDED, feature: "FEA-99", name: "Gone" } }, deploy.bars[1]!, deploy.bars[2]!] });
    expect(rowOf("main").querySelector("a.thing")).toBeNull();
    expect(text("span.thing", rowOf("main"))).toEqual(["FEA-99 Gone"]);
  });

  it("names the job that did not pass on a red DEV, and keeps saying what DEV serves", () => {
    const deploy = lanternDeploy();
    const jobs = deploy.bars[1]!.checks.map((row, i) => (i === 1 ? barCheck(10, { ...row, passed: 2, failed: 1, met: false }) : row));
    draw({ ...deploy, bars: [deploy.bars[0]!, { ...deploy.bars[1]!, standing: "red", checks: jobs }, deploy.bars[2]!] });
    expect(said("dev").slice(0, 3)).toEqual(["red", "9b1d3e5a2 of 3 jobs · 09:18 · “Share a list by its link” did not pass", "on DEV: 9b1d3e5asince 09:20 · lantern-dev.test"]);
    // Provost shows the red and refuses nothing: the way to DEV is still there.
    expect(text(".sub.serves .sa button", rowOf("dev"))).toEqual(["See it on DEV"]);
  });

  it("says a DEV that did not answer, with the kernel's reason and when it asked", () => {
    draw(lanternDeploy({ dev: { state: "not_known", address: "https://lantern-dev.test", commit: null, short: null, asked_ms: today(11, 59), said: "connection refused", since_ms: null }, not_on_dev: null }));
    expect(said("dev")[2]).toBe("on DEV: DEV did not answer: connection refused · asked 11:59");
    expect(said("dev")[3]).toBe("next: 1 pass landed since it was asked");
  });

  it("names the branch the bars speak of, and the repository's own where the work is beside it", () => {
    draw(lanternDeploy({ line: { n: 1, main: true, branch: "agents-work", apart_from: "main" } }));
    expect(text(".br .branch", rowOf("main"))).toEqual(["branch agents-work, beside the repository’s own main"]);
  });

  it("shows what each bar asks behind one press: each row's 'asks' opens the third Section at that bar's words", async () => {
    draw(lanternDeploy());
    expect([...root.querySelectorAll(".bars .bar a.asks")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern?tab=deploy#asks-main", "/p/lantern?tab=deploy#asks-dev", "/p/lantern?tab=deploy#asks-prod"]);
    // The three links read the same to the eye; each says which bar it is of to a screen reader.
    expect([...root.querySelectorAll(".bars .bar a.asks")].map((a) => a.getAttribute("aria-label"))).toEqual(["What MAIN asks", "What DEV asks", "What PROD asks"]);
    // Folded, none of the words is on the page.
    expect(root.textContent).not.toContain("The change builds with the line");
    await foldTo(root, "asks", true);
    const rows = [...root.querySelectorAll("dl.basks > div")];
    expect(rows.map((row) => [row.getAttribute("data-bar"), clean(row.querySelector("dt b")!.textContent), clean(row.querySelector("dt .q")!.textContent), clean(row.querySelector("dt .src")!.textContent)])).toEqual([
      ["main", "MAIN", "May it join the line?", "default"],
      ["dev", "DEV", "May it be put where you look at it?", "default"],
      ["prod", "PROD", "May it be released?", "its own · way/bars.md ›"],
    ]);
    expect(text("dd p", rows[0]!)).toEqual(["The change builds with the line, the product still starts, and the checks written for this change pass.", "Red It goes back to the agent that made it. Nothing else waits."]);
    // The Product's own words are drawn whole, with no "Red" line of Provost's beside them, and lead to its document.
    expect(text("dd", rows[2]!)).toEqual(["Every test, the two speed checks, and the night-mode walk on a phone."]);
    expect(rows[2]!.querySelector("dt a")!.getAttribute("href")).toBe("/p/lantern/configure?tab=documents&doc=way%2Fbars.md");
    // An address ending "#asks" opens it whatever is remembered.
    render(null, root);
    window.localStorage.clear();
    window.history.replaceState(null, "", "/p/lantern?tab=deploy#asks");
    render(<Whole def={productPage} data={{ ...productPlace({ deploy: lanternDeploy() }) }} route={parse("/p/lantern", SEARCH)} />, root);
    await vi.waitFor(() => expect(openSections(root)).toContain("asks"));
    // An address ending "#asks-prod" opens it too, and goes to PROD's own words once they are drawn: not to the
    // Section's heading, which would leave them below the window's edge.
    render(null, root);
    window.localStorage.clear();
    const went: [string, unknown][] = [];
    const scroll = vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(function (this: Element, how?: unknown) {
      went.push([this.id, how]);
    });
    window.history.replaceState(null, "", "/p/lantern?tab=deploy#asks-prod");
    render(<Whole def={productPage} data={{ ...productPlace({ deploy: lanternDeploy() }) }} route={parse("/p/lantern", SEARCH)} />, root);
    await vi.waitFor(() => expect(went).toEqual([["asks-prod", { block: "center" }]]));
    expect(openSections(root)).toContain("asks");
    expect(root.querySelector("#asks-prod")!.getAttribute("data-bar")).toBe("prod");
    expect(window.location.hash).toBe("");
    scroll.mockRestore();
  });
});

describe("the Product's variations, under DEV", () => {
  it("draws each with its letter, his words, its own three marks, where its DEV stands and his decisions", () => {
    const b = variation(3, "B", LANTERN_THING, "Rooms as a map", { in_view: false, running: 1, dev: devOf("on_dev", { spent_cents: 92 }) });
    draw(lanternDeploy({ marks: [{ line: 2, main: "pass", dev: "none", prod: "none" }, { line: 3, main: "pass", dev: "pass", prod: "none" }] }), [mainLine(), A(), b], { ready: [3] });
    // They are inside the open Section, under DEV: no press is needed to find them.
    const rows = [...rowOf("dev").querySelectorAll("li.dvar")];
    expect(rows.map((row) => clean(row.querySelector(".vl")!.textContent))).toEqual(["A", "B"]);
    expect(clean(rows[0]!.querySelector(".vw")!.textContent)).toBe("The reading list as a week planner.");
    expect(rows.map((row) => [...row.querySelectorAll(".bmk")].map((mark) => mark.getAttribute("data-bar") + " " + markOf(mark)))).toEqual([
      ["main pass", "dev none", "prod none"],
      ["main pass", "dev pass", "prod none"],
    ]);
    // A is not on DEV: the way to put it there shows the price first, and its home is this tab.
    expect(clean(rows[0]!.querySelector(".dvh")!.textContent)).toBe("Not on DEV Put it on DEV…");
    expect(rows[0]!.querySelector("a.vact.put")!.getAttribute("href")).toBe("/p/lantern?tab=deploy&put=2");
    // B is on DEV and ready: see it, what it costs and has cost, the way off, and choosing it.
    expect(text(".tag.ready", rows[1]!)).toEqual(["ready to check"]);
    // Its button names the variation: the main line's own "See it on DEV" stands a few lines above, for another DEV.
    expect(text(".dvh button", rows[1]!)).toEqual(["See B on DEV"]);
    expect(text(".dvs > span", rows[1]!)).toEqual(["about $24.00 a month ~", "Take it off DEV"]);
    expect(clean(rows[1]!.querySelector(".vs")!.textContent)).toBe("1 run at work · $0.92 so far on DEV ~");
    expect(rows.map((row) => text("button.choose", row))).toEqual([["Choose this one"], ["Choose this one"]]);
    // Each leads to its own three bars, on this tab; and all of them side by side.
    expect(rows.map((row) => row.querySelector("a.vl")!.getAttribute("href"))).toEqual(["/p/lantern?tab=deploy&v=2", "/p/lantern?tab=deploy&v=3"]);
    expect(rowOf("dev").querySelector("a.cmpl")!.getAttribute("href")).toBe("/p/lantern/variations");
  });

  it("opens the confirm with the sizes and their prices first at ?tab=deploy&put=2, and puts it on DEV at one press", async () => {
    const line = A();
    const calls = kernelOf({ "POST /api/dev": (call) => ((call.body as { preview?: boolean }).preview === true ? devPreview(line) : { line, change: 143 }) });
    let again = 0;
    draw(lanternDeploy(), [mainLine(), line], { search: "?tab=deploy&put=2", again: () => again++ });
    await until("the sizes are drawn", () => root.querySelector(".vdp.put label") !== null);
    expect(text(".vdp.put > b")).toEqual(["Put variation A of Lantern on DEV"]);
    expect(text(".vdp.put label .n")).toEqual(["like the main DEV", "small, sample data"]);
    expect(text(".vdp.put label .price")[1]).toBe("about $24.00 a month ~ · about $0.04 an hour ~");
    // No size is picked for him: a press without one is refused here.
    root.querySelector<HTMLButtonElement>(".vdp.put button.doput")!.click();
    await until("the press is refused", () => root.querySelector(".vdp.put .err") !== null);
    expect(calls.filter((call) => call.method === "POST").length).toBe(1);
    root.querySelectorAll<HTMLInputElement>(".vdp.put input[type=radio]")[1]!.click();
    await until("it is picked", () => root.querySelectorAll<HTMLInputElement>(".vdp.put input[type=radio]")[1]!.checked);
    root.querySelector<HTMLButtonElement>(".vdp.put button.doput")!.click();
    await until("the page is read again", () => again === 1);
    expect(calls.at(-1)!.body).toEqual({ product: "lantern", variation: 2, form: "small, sample data" });
    expect(window.location.pathname + window.location.search).toBe("/p/lantern?tab=deploy");
  });

  it("takes a variation off DEV at one press, and says what that did", async () => {
    const line = A({ dev: devOf("on_dev") });
    const calls = kernelOf({ "POST /api/dev": () => ({ line: { ...line, dev: devOf("stopping") }, change: 144 }) });
    let again = 0;
    draw(lanternDeploy(), [mainLine(), line], { again: () => again++ });
    root.querySelector<HTMLButtonElement>("li.dvar button.takeoff")!.click();
    await until("the page is read again", () => again === 1);
    expect(calls.at(-1)!.body).toEqual({ product: "lantern", variation: 2, off: true });
    expect(clean(root.querySelector(".dvars .vsay b")!.textContent)).toBe("Variation A of Lantern is coming off DEV.");
  });

  it("with a variation in view, the three bars are its own and its row is marked", () => {
    const a = A({ in_view: true, waiting_for_room: true });
    draw(emptyDeploy({ line: { n: 2, main: false, branch: "provost/line-2", apart_from: null }, marks: [{ line: 2, main: "none", dev: "none", prod: "none" }] }), [mainLine("/p/lantern", { in_view: false }), a], { search: "?v=2&tab=deploy" });
    expect(text(".br .branch", rowOf("main"))).toEqual(["branch provost/line-2"]);
    expect(said("main")).toEqual(["no check recorded", "Nothing has landed on it yet", "next: waiting for room"]);
    expect(said("dev")[2]).toBe("on DEV: nothing: it is not on DEV");
    expect(rowOf("dev").querySelector("a.giveaddr")).toBeNull();
    expect(root.querySelector("li.dvar")!.classList.contains("on")).toBe(true);
    expect(root.querySelector("li.dvar a.vl")!.getAttribute("aria-current")).toBe("true");
    expect(text("li.dvar .tag.inview")).toEqual(["in view"]);
  });

  it("with a variation in view that is on DEV, there is one 'See' button for its DEV, on its own row", () => {
    const a = A({ in_view: true, dev: devOf("on_dev") });
    draw(emptyDeploy({ line: { n: 2, main: false, branch: "provost/line-2", apart_from: null }, dev: { state: "on_dev", address: "https://a.lantern-dev.test", commit: null, short: null, asked_ms: null, said: null, since_ms: null }, marks: [{ line: 2, main: "none", dev: "none", prod: "none" }] }), [mainLine("/p/lantern", { in_view: false }), a], { search: "?v=2&tab=deploy" });
    expect(text("button.seedev", rowOf("dev"))).toEqual(["See A on DEV"]);
  });

  it("draws every state and no act where the record can only be read", () => {
    draw(lanternDeploy(), [mainLine(), A()], { frame: { banner: { ...frame([PRODUCTS, LANTERN]).banner!, record: { ...frame([PRODUCTS, LANTERN]).banner!.record, read_only: true } } } });
    expect(clean(root.querySelector("li.dvar .dvh")!.textContent)).toBe("Not on DEV");
    expect(root.querySelector("li.dvar button.choose")).toBeNull();
  });
});

describe("the empty states of the Deploy tab", () => {
  it("says 'no check recorded' against every bar, never a pass, and still says what is known", () => {
    draw(emptyDeploy({ landed: { loop: "LOOP-1", feature: "FEA-7", name: "Share one shelf", commit: NEWEST, short: "4f2a91c0", at_ms: today(9, 14) } }));
    expect([...root.querySelectorAll(".bars .bar")].map(markOf)).toEqual(["none", "none", "none"]);
    expect(said("main")).toEqual(["no check recorded", "4f2a91c0FEA-7 Share one shelf · landed 09:14"]);
    // First sight is not left unexplained: one line says a mark fills as agents record against a bar.
    expect(text(".bars p.nobar")).toEqual(["A mark fills when an agent records a check against its bar."]);
    expect(said("prod")).toEqual(["no check recorded", "", "next: REL-2 Shelves: 4 of 6 Features done"]);
    expect(factOf(root, "asks")).toBe("default");
  });

  it("says why every mark is empty where checks were recorded before the bars, and that a landing's check named none", () => {
    draw(emptyDeploy({ no_bar: 7, landed: { loop: "LOOP-1", feature: "FEA-7", name: "Share one shelf", commit: NEWEST, short: "4f2a91c0", at_ms: today(9, 14), no_bar: 1 } }));
    expect(text(".bars p.nobar")).toEqual(["The 7 checks recorded so far name no bar, so they are on none. A mark fills when an agent records a check against its bar."]);
    expect(said("main")).toEqual(["no check recorded", "4f2a91c0FEA-7 Share one shelf · landed 09:14 · its check named no bar"]);
    // Once any bar has a check the line is gone: the marks speak for themselves.
    render(null, root);
    draw(lanternDeploy());
    expect(root.querySelector(".bars p.nobar")).toBeNull();
  });

  it("with nothing landed, no DEV address, no variation and no machine: each is said, and nothing else is drawn", async () => {
    draw(emptyDeploy());
    expect(said("main")).toEqual(["no check recorded", "Nothing has landed yet"]);
    // The DEV row is drawn all the same (the question holds wherever the product runs), with the way to give its address.
    expect(said("dev")).toEqual(["no check recorded", "", "on DEV: No DEV address is recorded"]);
    // It leads to the box itself (What stands, its Section opened by "#dev"), and is a quiet link, not the page's one button.
    expect(rowOf("dev").querySelector("a.giveaddr")!.getAttribute("href")).toBe("/p/lantern/configure?tab=stands#dev");
    expect(rowOf("dev").querySelector("a.giveaddr")!.classList.contains("btn")).toBe(false);
    expect(rowOf("dev").querySelector(".seedev")).toBeNull();
    expect(root.querySelector(".dvars")).toBeNull();
    expect(factOf(root, "machines")).toBe("none recorded");
    await foldTo(root, "machines", true);
    expect(text('section.sec[data-section="machines"] .secb p')).toEqual(["No machine is recorded. Its agents record the machines that build, check and host for it; Provost keeps no record of a build."]);
    expect(root.querySelector("table.pmach")).toBeNull();
  });

  it("where an older Provost does not give the bars, says so and still lists the machines it gives", async () => {
    draw(undefined);
    expect(sections(root)).toEqual(["bars", "machines"]);
    expect(factOf(root, "bars")).toBe("not given by this Provost");
    expect(text("#navbar .tabs a.on")).toEqual(["Deploy"]);
  });
});

describe("the Product's machines, on the Deploy tab", () => {
  it("lists each machine with whether it is up, what it is for, its host, its price and what it has cost, marked as an agent's word", async () => {
    const machines = [
      { name: "build-1", what: "builds and runs the full check", host: "made-up-host", up: false, hour_cents: 42, from_ms: Date.UTC(2026, 2, 20, 8, 0), to_ms: Date.UTC(2026, 2, 20, 14, 0), cents: 252, claimed: true },
      { name: "db", what: null, hour_cents: null, from_ms: Date.UTC(2026, 2, 19, 9, 0), to_ms: null, cents: 1200, claimed: false },
    ];
    draw(lanternDeploy({ machines }));
    expect(factOf(root, "machines")).toBe("1 up · 1 down · ~$14.52 so far");
    await foldTo(root, "machines", true);
    expect([...root.querySelectorAll("table.pmach tbody tr")].map((tr) => text("td", tr))).toEqual([
      ["build-1", "up 03-20 08:00 to 03-20 14:00", "builds and runs the full check", "made-up-host", "$0.42 an hour", "$2.52 ~"],
      ["db", "up since 03-19 09:00", "", "", "price not known", "$12.00"],
    ]);
    // "~" says what it means on itself.
    expect(root.querySelector("table.pmach abbr.approx")?.getAttribute("title")).toBe("about: as its agents recorded it, not from the host's bill");
    // Nothing here starts, stops or deploys anything.
    expect(root.querySelector('section.sec[data-section="machines"] .secb button')).toBeNull();
    // An address ending "#machines" opens it: where the cost figure's old Machines tab leads.
    expect(root.querySelector('section.sec[data-section="machines"]')!.id).toBe("machines");
  });
});

describe("the read of the Product's page", () => {
  it("asks for the bars, and for the variations ready to check, on the Deploy tab alone", async () => {
    const ready: Needs = { ...needsRead([]), vet: { ...needsRead([]).vet, variations: [{ line: A(), thing: LANTERN_THING, href: "/p/lantern/variations", ready_ms: T0 }] } };
    const stood = kernel((address) => (address.startsWith("/api/needs") ? ready : productPlace({ deploy: emptyDeploy() })));
    vi.stubGlobal("fetch", stood.fetch);
    const data = (await productPage.read(parse("/p/lantern", "?v=2&tab=deploy"))) as { ready?: number[] };
    expect(stood.asked.sort()).toEqual(["/api/needs?product=lantern", "/api/place?product=lantern&line=2&deploy=true"]);
    expect(data.ready).toEqual([2]);
    stood.asked.length = 0;
    await productPage.read(parse("/p/lantern", "?tab=runs"));
    await productPage.read(parse("/p/lantern", ""));
    expect(stood.asked).toEqual(["/api/place?product=lantern", "/api/place?product=lantern"]);
  });

  it("reads the page as an older Provost gives it where that Provost refuses 'deploy', with the machines from its cost figure", async () => {
    // The Provost running may be older than the pages it serves: it answers 400, "place" takes no "deploy".
    const machines = lanternDeploy().machines;
    const asked: string[] = [];
    vi.stubGlobal("fetch", async (address: string) => {
      asked.push(address);
      const json = (status: number, body: unknown) => new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });
      if (address.includes("deploy=true")) return json(400, { error: { code: "invalid", message: "\"place\" takes no \"deploy\": it takes product, thing, line, f, compare" } });
      if (address.startsWith("/api/needs")) return json(200, needsRead([]));
      if (address.startsWith("/api/cost")) return json(200, { machines });
      return json(200, productPlace({}));
    });
    const data = await productPage.read(parse("/p/lantern", SEARCH));
    expect(asked).toContain("/api/place?product=lantern");
    expect([data.page.deploy, data.ready, data.machines]).toEqual([undefined, [], machines]);
    // Drawn, the tab stands with its navigation bar, says what this Provost does not give, and lists the machines.
    window.history.replaceState(null, "", "/p/lantern" + SEARCH);
    render(<Whole def={productPage} data={{ ...data, frame: frame([PRODUCTS, LANTERN]) }} route={parse("/p/lantern", SEARCH)} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["Deploy"]);
    expect(sections(root)).toEqual(["bars", "machines"]);
    expect(factOf(root, "machines")).toBe("1 up · 1 down · ~$7.11 so far");
    await foldTo(root, "machines", true);
    expect(text("table.pmach td.nm")).toEqual(["preview-1", "build-1"]);
    // Any other refusal is not swallowed: the page says it could not be read.
    vi.stubGlobal("fetch", async () => new Response(JSON.stringify({ error: { code: "not_found", message: "No such Product." } }), { status: 404, headers: { "content-type": "application/json" } }));
    await expect(productPage.read(parse("/p/lantern", SEARCH))).rejects.toBeInstanceOf(ApiError);
  });

  it("still draws the tab where the kernel cannot say which variations are ready", async () => {
    const stood = kernel((address) => (address.startsWith("/api/needs") ? undefined : productPlace({ deploy: emptyDeploy() })));
    vi.stubGlobal("fetch", stood.fetch);
    const data = (await productPage.read(parse("/p/lantern", SEARCH))) as PlaceAt<"product"> & { ready?: number[] };
    expect([data.ready, data.page.deploy !== undefined]).toEqual([[], true]);
  });
});

describe("the words of the Deploy tab", () => {
  it("counts one check by its own figures, and says where it did not finish", () => {
    expect(countOf(barCheck(1))).toBe("212 passed");
    expect(countOf(barCheck(1, { passed: 209, failed: 2, not_measured: 1 }))).toBe("209 of 212");
    expect(countOf(barCheck(1, { complete: false }))).toBe("212 passed, not complete");
  });

  it("says what a bar's checks found by what the bar asks", () => {
    expect(foundWords(bar("main"))).toEqual([]);
    expect(foundWords(bar("main", "pass", { checks: [barCheck(1)] }))).toEqual(["212 passed"]);
    expect(foundWords(bar("main", "red", { checks: [barCheck(1), barCheck(2, { failed: 1 })] }))).toEqual(["1 of 2 checks passed"]);
    expect(foundWords(bar("dev", "pass", { checks: [barCheck(1, { kind: "step" })] }))).toEqual(["1 of 1 job"]);
    expect(foundWords(bar("dev", "red", { checks: [barCheck(1, { kind: "step", name: "Share", failed: 1 }), barCheck(2, { kind: "step", name: "Read", complete: false })] }))).toEqual(["0 of 2 jobs", "“Share” and 1 more did not pass"]);
    expect(foundWords(bar("prod", "pass", { checks: [barCheck(1, { kind: "speed", speed_kind: "screens", passed: 20 }), barCheck(2, { kind: "speed", speed_kind: "start", passed: 5 }), barCheck(3), barCheck(4, { kind: "acceptance", name: "The walk", passed: 6 })] }))).toEqual(["whole suite 212 passed", "speed (screens) 20 passed", "speed (start) 5 passed", "1 more"]);
  });

  it("says a moment as a time of day when it is today, else with its day; and the facts of the two folded Sections", () => {
    expect([whenOf(today(9, 5), T0, "UTC"), whenOf(T0 - 86400000, T0, "UTC")]).toEqual(["09:05", "03-20 12:00"]);
    expect([machinesFact([]), machinesFact(lanternDeploy().machines), machinesFact([lanternDeploy().machines[0]!])]).toEqual(["none recorded", "1 up · 1 down · ~$7.11 so far", "1 up · ~$4.59 so far"]);
    expect(upWords({ ...lanternDeploy().machines[1]!, to_ms: null, up: false }, () => "then")).toBe("down");
    expect([asksFact(emptyDeploy().bars), asksFact(lanternDeploy().bars), asksFact(emptyDeploy().bars.map((row) => ({ ...row, own: true })))]).toEqual(["default", "2 default · 1 its own", "its own"]);
  });
});

describe("a check's row, at a Feature and a Task", () => {
  it("carries the bar it was recorded against as a small tag, and none where it named none", () => {
    render(<CheckList rows={[check(1, { bar: "main" }), check(2)]} zone="UTC" />, root);
    expect([...root.querySelectorAll("ul.checks li")].map((li) => text(".tag.ofbar", li))).toEqual([["MAIN"], []]);
  });
});
