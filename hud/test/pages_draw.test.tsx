import { render } from "preact";
import { AgentInView } from "../src/parts/OpenClaude";
import type { AgentShown } from "../src/api";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as featurePage } from "../src/pages/Feature";
import { page as historyPage } from "../src/pages/History";
import { needsPage } from "./draw_support";
import { byRelease, page as outcomePage } from "../src/pages/Outcome";
import { page as productPage } from "../src/pages/Product";
import { page as releasePage } from "../src/pages/Release";
import { page as taskPage } from "../src/pages/Task";
import { parse } from "../src/router";
import { Whole, openSections, sections } from "./draw_support";
import { banner } from "./frame_made_up";
import { ask, doc, entry, feature, featurePlace, historyRead, kernel, needsRead, outcomePlace, productPlace, releasePlace, task, taskPlace } from "./pages_made_up";
import { work } from "./runs_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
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
const tick = () => new Promise((done) => setTimeout(done, 0));
const nothing = () => {};
/** Press the control of a Section, by its name. */
const open = (name: string) => root.querySelector<HTMLButtonElement>("section.sec[data-section=" + name + "] .sech button")!.click();
/** A page's own entries of the one Menu, drawn alone: what the frame draws inside the Menu under "Here". */
const menu = <T,>(def: { menu?: (data: T, route: ReturnType<typeof parse>, at: { again: () => void; close: () => void }) => unknown }, data: T, route: ReturnType<typeof parse>) =>
  render(<AgentInView.Provider value={(data as { frame?: { agent?: AgentShown | null } }).frame?.agent ?? null}><div id="menu">{def.menu?.(data, route, { again: nothing, close: nothing }) as never}</div></AgentInView.Provider>, root);

describe("the Product", () => {
  /** The page as the frame draws it: its navigation bar, then its content. */
  const Product = (props: { data: ReturnType<typeof productPlace>; route: ReturnType<typeof parse>; again: () => void }) => <Whole def={productPage} {...props} />;
  const at = parse("/p/lantern", "");

  it("draws its title with no summary sentence under it, its ten tabs and its variations in the bar, and its Sections with the first open", () => {
    render(<Product data={productPlace()} route={at} again={nothing} />, root);
    expect(text(".hd .kind")).toEqual(["Product"]);
    expect(text(".hd h1")).toEqual(["Lantern"]);
    expect(text(".hd .one")).toEqual(["A made-up reading-list app."]);
    // The summary sentence is gone (item 262): nothing stands between the title and the first Section.
    expect(root.querySelector(".pbar")).toBeNull();
    expect(root.textContent).not.toContain("REL-2 is 4 of 6 done");
    expect(root.textContent).not.toContain("Nothing is running");
    expect(root.querySelector(".hd")!.nextElementSibling!.matches("section.sec")).toBe(true);
    // One focus: no button beside the title.
    expect(root.querySelector(".hd-r")).toBeNull();
    // The tabs and the variations are one bar of the frame, not a row and a line floating in the content.
    expect(text("#navbar .tabs a")).toEqual(["Product", "Outcomes", "Releases", "Features", "Runs", "Deploy", "Velocity", "Pace", "Estimate", "Needs you"]);
    expect(text("#navbar .tabs a.on")).toEqual(["Product"]);
    expect(text("#navbar .lines")).toEqual(["no variations+ New variation"]);
    expect(root.querySelector(".seg, .vline, .bringline")).toBeNull();
    // The Product tab makes nothing but a variation: an Outcome and a Release are made on their own tabs.
    expect(text("button.newvar, button.add")).toEqual(["+ New variation"]);
    // Every part of the tab is a Section: a name and one short fact; the first open, the rest closed.
    expect(text("section.sec .sech")).toEqual(["▾Budget · REL-2: $699.50 spent of $1,000.00", "▸Vision · none written yet", "▸Other documents · those with no page of their own"]);
    expect(openSections(root)).toEqual(["budget"]);
    expect([...root.querySelectorAll("section.sec .sech button")].map((b) => b.getAttribute("aria-expanded"))).toEqual(["true", "false", "false"]);
  });

  it("says what needs him here, its history and what he can do here in the Menu, each where it stood on the page", () => {
    menu(productPage, productPlace(), at);
    expect(text("#menu a.needs-here")).toEqual(["Needs you here · 2"]);
    // The limits are reached from Leaving; the Menu's first entries keep to what he needs here.
    expect(hrefs("#menu a[role=menuitem]")).toEqual(["/p/lantern/needs", "/p/lantern/history"]);
    expect(text("#menu button")).toEqual(["Open Claude Code here", "Pause"]);
  });

  it("says it is paused when the kernel's word on its work says so", () => {
    const data = productPlace({ work: work({ hold: "paused", hold_since_ms: Date.UTC(2026, 2, 21, 11, 2) }) });
    // On the Runs tab, at the head of its first Section, with Resume beside it; the Section's fact says it too.
    render(<Product data={data} route={parse("/p/lantern", "?tab=runs")} again={nothing} />, root);
    expect(text("section.sec#work .sech")).toEqual(["▾Runs · paused · none running"]);
    expect(text("dl.workstrip [data-figure=hold]")).toEqual(["Pausedby you since 11:02 Resume"]);
    expect(text("dl.workstrip [data-figure=hold] button.resume")).toEqual(["Resume"]);
    // No sentence says it on the Product tab: there it is the banner's mark.
    render(<Product data={data} route={at} again={nothing} />, root);
    expect(root.textContent).not.toContain("Paused by you");
  });

  it("lists its Outcomes on one tab and its Releases on another, every row a link one stop down", () => {
    render(<Product data={productPlace()} route={parse("/p/lantern", "?tab=outcomes")} again={nothing} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["Outcomes"]);
    // A tab that is one list: the header line with its fact, and it folds like any other Section.
    expect(text("section.sec .sech")).toEqual(["▾Outcomes · 1 of 3 achieved"]);
    expect(root.querySelector("section.sec .sech button")!.getAttribute("aria-expanded")).toBe("true");
    expect(text(".add")).toEqual(["+ New Outcome"]);
    expect(root.querySelector("a.rel")).toBeNull();

    expect(hrefs("#outs tbody tr.lk td.id a")).toEqual(["/p/lantern/o/OUT-1", "/p/lantern/o/OUT-2", "/p/lantern/o/OUT-3"]);
    expect(text("#outs tbody td.n")).toEqual(["5 of 5", "4 of 6", "1 of 2"]);
    expect(text("#outs tbody td.xl")).toEqual(["passed", "none yet", "failed"]);
    expect([...root.querySelectorAll("#outs tbody td.id .st")].map((e) => e.className)).toEqual(["st done", "st", "st"]);

    render(<Product data={productPlace()} route={parse("/p/lantern", "?tab=releases")} again={nothing} />, root);
    expect(text("#navbar .tabs a.on")).toEqual(["Releases"]);
    expect(text("section.sec .sech")).toEqual(["▾Releases · 3 with both dates, 1 without"]);
    expect(text(".add")).toEqual(["+ New Release"]);
    expect(root.querySelector("#outs")).toBeNull();
    expect(hrefs("a.rel")).toEqual(["/p/lantern/r/REL-1", "/p/lantern/r/REL-2", "/p/lantern/r/REL-3", "/p/lantern/r/REL-4"]);
    expect(text("a.rel .s")).toEqual(["met 03-10", "current", "undated", "due 04-10"]);
    expect(root.querySelector("a.rel.cur .tag")?.textContent).toBe("current");
    expect(text("a.rel .d")).toEqual([
      "2026-03-01 to 03-10 · 4 of 4 done · $320.00 of $400.00 · as it stood when met",
      "2026-03-11 to 03-30 · 4 of 6 done · $699.50 of $1,000.00 · needs you",
      "0 of 2 done · $699.50 of $1,500.00",
      "2026-03-15 to 04-10 · 1 of 2 done · no budget",
    ]);
  });

  it("shows every Feature on the Features tab, with how many there are", () => {
    render(<Product data={productPlace()} route={at} again={nothing} />, root);
    expect(root.querySelector("table.feas")).toBeNull();
    expect(hrefs("#navbar .tabs a")).toEqual(["/p/lantern", "/p/lantern?tab=outcomes", "/p/lantern?tab=releases", "/p/lantern?tab=features", "/p/lantern?tab=runs", "/p/lantern?tab=deploy", "/p/lantern?tab=velocity", "/p/lantern?tab=pace", "/p/lantern?tab=estimate", "/p/lantern?tab=needs"]);
    render(<Product data={productPlace()} route={parse("/p/lantern", "?tab=features")} again={nothing} />, root);
    expect(text("section.sec .sech")).toEqual(["▾All Features · 4"]);
    expect(sections(root)).toEqual(["features"]);
    expect(root.querySelector("#outs, a.rel")).toBeNull();
    expect(hrefs("table.feas tr.lk td.id a")).toEqual(["/p/lantern/f/FEA-7", "/p/lantern/f/FEA-8", "/p/lantern/f/FEA-9", "/p/lantern/f/FEA-11"]);
    expect(text("table.feas thead th")).toEqual(["Feature", "", "Outcome", "Release", "State", "Since", ""]);
    expect(text("table.feas tbody tr:nth-child(3) td")).toEqual(["FEA-9", "Feature 9 needs you ›", "OUT-2", "REL-2", "building1 Task open", "03-19", "›"]);
    expect(text("table.feas .stt small")).toEqual(["no full check yet", "1 Task open"]);
    expect([...root.querySelectorAll("table.feas .stt .st")].map((e) => e.className)).toEqual(["st done", "st done", "st", "st plan"]);
  });

  it("reads the place of its address, with the line passed through", async () => {
    const k = kernel(() => productPlace());
    vi.stubGlobal("fetch", k.fetch);
    await productPage.read(parse("/p/lantern", "?v=2"));
    expect(k.asked).toEqual(["/api/place?product=lantern&line=2"]);
    expect(productPage.first?.(productPlace())).toBe("/p/lantern/o/OUT-1");
    // Zoom in follows the tab on view.
    const down = (search: string) => productPage.first?.(productPlace(), parse("/p/lantern", search));
    expect([down(""), down("?tab=outcomes"), down("?tab=releases"), down("?tab=features"), down("?tab=runs"), down("?tab=nothing")]).toEqual(["/p/lantern/o/OUT-1", "/p/lantern/o/OUT-1", "/p/lantern/r/REL-1", "/p/lantern/f/FEA-7", null, "/p/lantern/o/OUT-1"]);
  });
});

describe("the Outcome", () => {
  /** The page as the frame draws it: its navigation bar, then its content. */
  const Outcome = (props: { data: Parameters<typeof outcomePage.View>[0]["data"]; route: ReturnType<typeof parse>; again: () => void }) => <Whole def={outcomePage} {...props} />;
  const at = parse("/p/lantern/o/OUT-2", "");
  const features = parse("/p/lantern/o/OUT-2", "?tab=features");

  it("groups its Features by Release, in the order of the Releases, those in none last", () => {
    expect(byRelease(outcomePlace().page.features).map((g) => [g.release, g.rows.map((r) => r.id)])).toEqual([
      ["REL-1", ["FEA-3", "FEA-15"]],
      ["REL-2", ["FEA-7", "FEA-8", "FEA-9"]],
      [null, ["FEA-12"]],
    ]);
    render(<Outcome data={outcomePlace()} route={at} again={nothing} />, root);
    expect(root.querySelector("table.feas")).toBeNull();
    render(<Outcome data={outcomePlace()} route={features} again={nothing} />, root);
    expect(text("tr.grp")).toEqual(["In REL-1 · 2 of this Outcome's Features›", "In REL-2 · 3 of this Outcome's Features›", "In no Release · 1 of this Outcome's Features"]);
    expect(hrefs("tr.grp a")).toEqual(["/p/lantern/r/REL-1", "/p/lantern/r/REL-2"]);
    // With a variation in view the Product's address carries it in its query: the row still opens the Release, in that line.
    const inLine = outcomePlace();
    inLine.frame = { ...inLine.frame, banner: { ...inLine.frame.banner!, product: { ...inLine.frame.banner!.product, href: "/p/lantern?v=3" } } };
    render(<Outcome data={inLine} route={parse("/p/lantern/o/OUT-2", "?v=3&tab=features")} again={nothing} />, root);
    expect(hrefs("tr.grp a")).toEqual(["/p/lantern/r/REL-1?v=3", "/p/lantern/r/REL-2?v=3"]);
    render(<Outcome data={outcomePlace()} route={features} again={nothing} />, root);
    expect(text("tbody.group:nth-of-type(2) tr.lk td.id")).toEqual(["FEA-7", "FEA-8", "FEA-9"]);
    expect(hrefs("tr.lk:not(.grp) td.id a")).toEqual(["/p/lantern/f/FEA-3", "/p/lantern/f/FEA-15", "/p/lantern/f/FEA-7", "/p/lantern/f/FEA-8", "/p/lantern/f/FEA-9", "/p/lantern/f/FEA-12"]);
  });

  it("says in one line whether it is achieved", () => {
    render(<Outcome data={outcomePlace()} route={at} again={nothing} />, root);
    // Where it stands is short words over its title; no line stands under the title (item 262), and how many
    // Features are done is the fact of its Features tab. The rule is said on hover over where it stands.
    expect(text(".hd .kind")).toEqual(["Outcome · not achieved yet · no acceptance test yet"]);
    expect(text(".hd h1")).toEqual(["OUT-2Sharing"]);
    expect(root.querySelector(".hd .one")).toBeNull();
    expect(root.querySelector(".pbar")).toBeNull();
    expect(root.querySelector(".hd .kind span")!.getAttribute("title")).toBe("An Outcome is achieved when every Feature is done and each acceptance test passed.");
    expect(text("#navbar .tabs a")).toEqual(["Outcome", "Features", "Runs"]);
    expect(hrefs("#navbar .tabs a")).toEqual(["/p/lantern/o/OUT-2", "/p/lantern/o/OUT-2?tab=features", "/p/lantern/o/OUT-2?tab=runs"]);
    // It has variations of its own (item 249): they are in the bar, on every tab.
    expect(text("#navbar .lines .none")).toEqual(["no variations"]);
    menu(outcomePage, outcomePlace(), at);
    expect(text("#menu a.needs-here")).toEqual(["Needs you here · 1"]);
    expect(hrefs("#menu a")).toEqual(["/p/lantern/needs", "/p/lantern/history?thing=OUT-2"]);
    expect(text("#menu a.history")).toEqual(["History of OUT-2"]);
  });

  it("lists on its Runs tab what ran for its Features, read by the Outcome itself", async () => {
    const k = kernel(() => ({ runs: [], more: false }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Outcome data={outcomePlace()} route={parse("/p/lantern/o/OUT-2", "?tab=runs")} again={nothing} />, root);
    await tick();
    await tick();
    expect(k.asked).toEqual(["/api/runs?product=lantern&thing=OUT-2"]);
    expect(text("section.sec[data-section=runs] .secw")).toEqual(["▾Runs · of OUT-2, newest first"]);
    expect(text(".runs.bare .fine")).toEqual(["Nothing has run for OUT-2 yet."]);
    expect(outcomePage.first?.(outcomePlace(), parse("/p/lantern/o/OUT-2", "?tab=runs"))).toBeNull();
    expect(outcomePage.first?.(outcomePlace(), features)).toBe("/p/lantern/f/FEA-3");
  });
});

describe("the Release", () => {
  /** The page as the frame draws it: its navigation bar, then its content. */
  const Release = (props: { data: Parameters<typeof releasePage.View>[0]["data"]; route: ReturnType<typeof parse>; again: () => void }) => <Whole def={releasePage} {...props} />;
  const at = parse("/p/lantern/r/REL-2", "");

  it("draws its dates and cap, and its Velocity term by term as the banner holds it", () => {
    render(<Release data={releasePlace()} route={at} again={nothing} />, root);
    expect(text(".hd .kind")).toEqual(["Release · current"]);
    expect(text(".hd h1")).toEqual(["REL-2Shelves"]);
    // No line under the title repeats its dates and budget: "Budget and dates", directly under, says them once.
    expect(root.querySelector(".hd .one")).toBeNull();
    // Its Velocity is a Section, closed on arriving, with the figure as its fact; opened, it is term by term.
    expect(text("section.sec[data-section=velocity].closed .secw")).toEqual(["▸Velocity · +0.121 ~ · behind"]);
    expect(root.querySelector("section.sec[data-section=velocity] abbr.approx")?.getAttribute("title")).toMatch(/^about: /);
    expect(root.querySelector(".facts")).toBeNull();
    render(null, root);
    window.localStorage.setItem("provost.section.release.velocity", "open");
    render(<Release data={releasePlace()} route={at} again={nothing} />, root);
    window.localStorage.removeItem("provost.section.release.velocity");
    expect(text(".facts > div > b")).toEqual(["REL-2", "+0.121 ~", "0.525", "0.558 ~", "0.667", "0.778"]);
    expect(text(".facts > div:nth-child(4)")).toEqual(["0.558 ~cost used: $699.50 spent, budget $1,000.00, $320.00 of it before it began"]);
    // No sentence under the title (item 262): how it stands is the first Section, with what it has spent and its dates as its fact.
    expect(root.querySelector(".pbar")).toBeNull();
    expect(text("section.sec#budget .sech")).toEqual(["▾Budget and dates · $699.50 spent of $1,000.00 · 2026-03-11 to 03-30"]);
    // Where it stands is three small figures, not a sentence.
    expect(root.querySelector("section.sec#budget p.stands")).toBeNull();
    expect(text("section.sec#budget dl.stands dt")).toEqual(["Features done", "Spent since it began", "It is"]);
    expect(text("section.sec#budget dl.stands dd")).toEqual(["4 of 6", "$379.50", "open"]);
    expect(text("#navbar .tabs a")).toEqual(["Release", "Features", "Runs"]);
    // A Release has no variations of its own: the bar's right side is empty on the main line.
    expect(root.querySelector("#navbar .lines")).toBeNull();
    // The Section "Budget and dates" holds the Release tab's one act, "Change", and the Menu leads to it.
    expect(text(".budact button")).toEqual(["Change"]);
    menu(releasePage, releasePlace(), parse("/p/lantern/r/REL-2", "?tab=features"));
    expect(text("#menu a")).toEqual(["History of REL-2", "Budget and dates"]);
    expect(hrefs("#menu a.budget-here")).toEqual(["/p/lantern/r/REL-2#budget"]);
  });

  it("offers Budget and dates for an open Release only, on a record that can be written", () => {
    const met = releasePlace({ thing: { ...releasePlace().page.thing, state: "met", current: false } });
    render(<Release data={met} route={at} again={nothing} />, root);
    expect(root.querySelector(".budact")).toBeNull();
    menu(releasePage, met, at);
    expect(root.querySelector("#menu a.budget-here")).toBeNull();
    const readOnly = releasePlace();
    readOnly.frame.banner = banner({ record: { ...banner().record, read_only: true } });
    render(<Release data={readOnly} route={at} again={nothing} />, root);
    expect(root.querySelector(".budact")).toBeNull();
    menu(releasePage, readOnly, at);
    expect(root.querySelector("#menu a.budget-here")).toBeNull();
  });

  it("gives his dates and cap from Budget and dates, sending only what he changed, and reads the page again", async () => {
    const posted: { address: string; body: unknown }[] = [];
    vi.stubGlobal("fetch", async (address: string, init?: RequestInit) => {
      posted.push({ address, body: JSON.parse(String(init?.body)) });
      return new Response(JSON.stringify({ change: 143 }), { status: 200 });
    });
    const again = vi.fn();
    render(<Release data={releasePlace()} route={at} again={again} />, root);
    root.querySelector<HTMLButtonElement>("button.budget")?.click();
    await new Promise((done) => setTimeout(done, 0));
    const type = (label: string, value: string) => {
      const box = [...root.querySelectorAll<HTMLLabelElement>("form.given label")].find((l) => l.textContent?.trim().startsWith(label))!.querySelector("input")!;
      box.value = value;
      box.dispatchEvent(new Event("input", { bubbles: true }));
    };
    type("Due", "2026-04-02");
    type("Budget", "1,250.50");
    await new Promise((done) => setTimeout(done, 0));
    root.querySelector<HTMLFormElement>("form.given")?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    for (let i = 0; i < 5; i++) await new Promise((done) => setTimeout(done, 0));
    expect(posted).toEqual([
      { address: "/api/give", body: { product: "lantern", what: "date", release: "REL-2", due: "2026-04-02" } },
      { address: "/api/change", body: { product: "lantern", thing: "REL-2", cap_cents: 125050 } },
    ]);
    expect(again).toHaveBeenCalledTimes(1);
    expect(root.querySelector("form.given")).toBeNull();
  });

  it("draws no terms where the kernel gives the Release no Velocity of its own, and never the banner's", () => {
    const data = releasePlace({ velocity: undefined });
    render(<Release data={data} route={at} again={nothing} />, root);
    expect(root.querySelector(".facts")).toBeNull();
  });

  it("lists its Features with their Outcome, each a link, on its Features tab", () => {
    render(<Release data={releasePlace()} route={at} again={nothing} />, root);
    expect(root.querySelector("table.feas")).toBeNull();
    render(<Release data={releasePlace()} route={parse("/p/lantern/r/REL-2", "?tab=features")} again={nothing} />, root);
    expect(root.querySelector(".facts, .budact")).toBeNull();
    expect(text("table.feas thead th")).toEqual(["Feature", "", "Outcome", "State", "Since", ""]);
    expect(hrefs("table.feas tr.lk td.id a")).toEqual(["/p/lantern/f/FEA-7", "/p/lantern/f/FEA-8"]);
    expect(text("table.feas tbody td.q:nth-child(3)")).toEqual(["OUT-2", "OUT-1"]);
  });
});

describe("the Feature", () => {
  /** The page as the frame draws it: its navigation bar, then its content. */
  const Feature = (props: { data: Parameters<typeof featurePage.View>[0]["data"]; route: ReturnType<typeof parse>; again: () => void }) => <Whole def={featurePage} {...props} />;
  const at = parse("/p/lantern/f/FEA-8", "");
  const tasksAt = parse("/p/lantern/f/FEA-8", "?tab=tasks");

  it("draws its status, where it sits, its Tasks, its passes and its checks", () => {
    render(<Feature data={featurePlace()} route={at} again={nothing} />, root);
    // Where it sits is in the small line over its title, both as links; no sentence under the title (item 262).
    expect(text(".hd .kind")).toEqual(["Feature · in OUT-2 · REL-2"]);
    expect(hrefs(".hd .kind a")).toEqual(["/p/lantern/o/OUT-2", "/p/lantern/r/REL-2"]);
    expect([...root.querySelectorAll(".hd .kind a")].map((a) => a.getAttribute("title"))).toEqual(["Sharing", "Shelves"]);
    expect(text(".hd h1")).toEqual(["FEA-8Comments on a shared book"]);
    expect(text(".hd .one")).toEqual(["Done, since 03-20 09:00 · no full check yet."]);
    expect(root.querySelector(".pbar, .hd-r")).toBeNull();
    expect(text("#navbar .tabs a")).toEqual(["Feature", "Tasks", "Runs"]);
    menu(featurePage, featurePlace(), at);
    expect(hrefs("#menu a")).toEqual(["/p/lantern/history?thing=FEA-8"]);
    expect(text("#menu button")).toEqual(["Open Claude Code here"]);

    // The Feature tab: whether it is done (its latest checks) and its document.
    render(<Feature data={featurePlace()} route={at} again={nothing} />, root);
    expect(text("section.sec[data-section=checks].open .secw")).toEqual(["▾Latest checks · 1 passed"]);
    expect(root.querySelector(".h2r, p.atwork")).toBeNull();
    expect(text(".checks li")).toEqual(["CHK-5fullThe full check: passedby checker · 03-19 10:00 · 14 min"]);
    expect(root.querySelector("table.tasks")).toBeNull();

    render(<Feature data={featurePlace()} route={tasksAt} again={nothing} />, root);
    expect(text("table.tasks thead th")).toEqual(["Task", "State", "What", "Made in loop", "How it closed", ""]);
    expect(hrefs("table.tasks td.id a")).toEqual(["/p/lantern/t/TSK-6?f=FEA-8", "/p/lantern/t/TSK-7?f=FEA-8"]);
    expect(text("table.tasks tbody tr:first-child td")).toEqual(["TSK-6", "finished", "Comments under a shared book", "LOOP-4", "Built.", "›"]);
    expect(featurePage.first?.(featurePlace())).toBe("/p/lantern/t/TSK-6?f=FEA-8");
    expect(featurePage.first?.(featurePlace(), tasksAt)).toBe("/p/lantern/t/TSK-6?f=FEA-8");

    expect(root.querySelector(".findings")).toBeNull();
    expect(text("section.sec[data-section=tasks] .secw")).toEqual(["▾Tasks · 0 open, 2 finished or dropped"]);
  });

  it("lists on its Runs tab all its runs, read by the Feature itself, then its passes", async () => {
    const k = kernel(() => ({ runs: [], more: false }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Feature data={featurePlace()} route={parse("/p/lantern/f/FEA-8", "?tab=runs")} again={nothing} />, root);
    await tick();
    await tick();
    expect(k.asked).toEqual(["/api/runs?product=lantern&thing=FEA-8"]);
    expect(text("section.sec .secw")).toEqual(["▾Runs · none at work", "▸Passes · none yet"]);
    expect(featurePage.first?.(featurePlace(), parse("/p/lantern/f/FEA-8", "?tab=runs"))).toBeNull();
  });

  it("heads the column of the pass that made a Task with the Product's own word for a loop", () => {
    const data = featurePlace();
    data.frame.banner = banner({ pace: { ...banner().pace, label: "batch" } });
    render(<Feature data={data} route={tasksAt} again={nothing} />, root);
    expect(text("table.tasks thead th")[3]).toBe("Made in batch");
  });

  it("reads its document and shows it; a document that cannot be read is said so", async () => {
    const k = kernel((address) => (address.includes("FEA-8") ? { doc: doc("features/FEA-8.md"), text: "# FEA-8\n\nA reader can leave a comment." } : undefined));
    vi.stubGlobal("fetch", k.fetch);
    render(<Feature data={featurePlace({ doc: doc("features/FEA-8.md") })} route={at} again={nothing} />, root);
    await tick();
    // Closed, a document reads nothing; he opens it, and it is read and shown whole.
    expect(k.asked).toEqual([]);
    open("document");
    await tick();
    await tick();
    expect(k.asked).toEqual(["/api/spec/read?product=lantern&name=features%2FFEA-8.md"]);
    expect(text(".doc.md h3.md-h1")).toEqual(["FEA-8"]);
    expect(text(".doc.md p")).toEqual(["A reader can leave a comment."]);
    // The document is a Section: its header says its file and when it changed, and "Edit" stands at its right.
    expect(text("section.sec[data-section=document] .sech")).toEqual(["▾Its document · features/FEA-8.md · changed 03-19"]);
    expect(text("section.sec[data-section=document] .secr")).toEqual(["Edit"]);

    render(<Feature data={featurePlace({ doc: doc("features/gone.md") })} route={at} again={nothing} />, root);
    await tick();
    await tick();
    await tick();
    expect(root.querySelector("pre.doc, .doc.md")).toBeNull();
    expect(text(".docblock .err")).toEqual(["The document could not be read: text not found"]);
  });
});

describe("the Task", () => {
  /** The page as the frame draws it: its navigation bar, then its content. */
  const Task = (props: { data: Parameters<typeof taskPage.View>[0]["data"]; route: ReturnType<typeof parse>; again: () => void }) => <Whole def={taskPage} {...props} />;
  const at = parse("/p/lantern/t/TSK-6", "?f=FEA-8");

  it("draws how it stands and the pass that made it, the Features it serves and what is owed; the Tasks beside it are not listed here", () => {
    render(<Task data={taskPlace()} route={at} again={nothing} />, root);
    // The Features it serves are in the small line over its title, as links; no sentence under the title (item 262).
    expect(text(".hd .kind")).toEqual(["Task · of FEA-8 and FEA-10"]);
    expect(hrefs(".hd .kind a")).toEqual(["/p/lantern/f/FEA-8", "/p/lantern/f/FEA-10"]);
    expect(text(".hd h1")).toEqual(["TSK-6Comments under a shared book"]);
    expect(text(".hd .one")).toEqual(["Finished · made in loop LOOP-4, which landed 03-20 08:55"]);
    expect(root.querySelector(".pbar")).toBeNull();
    // The Task tab is what is owed alone: the table of the Feature's Tasks is the Feature's Tasks tab.
    expect(text("section.sec .secw")).toEqual(["▾What is owed · finished"]);
    expect(text("section.sec[data-section=owed] .secb p.asked").length).toBe(1);
    expect(root.querySelector("table.tasks")).toBeNull();
    expect(root.textContent).not.toContain("The Tasks of FEA-8");
    // A Task with no text and no result says so, so the tab is not left empty.
    expect(root.querySelector("p.nothing")).toBeNull();
    render(<Task data={taskPlace({ thing: { ...task(6, { result: null }), text: null } })} route={at} again={nothing} />, root);
    expect(root.querySelector("p.asked")).toBeNull();
    expect(text("section.sec[data-section=owed] p.nothing")).toEqual(["Nothing is written of what is owed."]);
    // A note: no findings beside it, no runs, no technical detail.
    expect(root.querySelector(".findings")).toBeNull();
    expect(root.querySelector(".card.tech")).toBeNull();
    expect(root.querySelector(".card.runs")).toBeNull();
    expect(text("#navbar .tabs a")).toEqual(["Task", "Runs"]);
    // The Feature he came by is kept on the tab's address.
    expect(hrefs("#navbar .tabs a")).toEqual(["/p/lantern/t/TSK-6?f=FEA-8", "/p/lantern/t/TSK-6?f=FEA-8&tab=runs"]);
    expect(root.querySelector(".hd-r")).toBeNull();
    // A Task has no "Needs you here": its history, and what its head offered.
    menu(taskPage, taskPlace(), at);
    expect(text("#menu a")).toEqual(["History of TSK-6"]);
    expect(text("#menu button")).toEqual(["Open Claude Code here"]);
  });

  it("lists on its Runs tab the runs that worked it, and nothing else", async () => {
    const k = kernel(() => ({ runs: [], more: false }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Task data={taskPlace()} route={parse("/p/lantern/t/TSK-6", "?f=FEA-8&tab=runs")} again={nothing} />, root);
    await tick();
    await tick();
    expect(k.asked).toEqual(["/api/runs?product=lantern&thing=TSK-6"]);
    expect(text("section.sec .secw")).toEqual(["▾Runs · of TSK-6, newest first"]);
    expect(root.querySelector("table.tasks, .asked")).toBeNull();
  });

  it("says when the pass that made it has not landed", () => {
    const open = taskPlace({ thing: { ...task(9, { state: "ready", open: true, landed_ms: null, result: null, loop: "LOOP-5" }), text: null }, loop: { id: "LOOP-5", launched_ms: Date.UTC(2026, 2, 20, 14, 0), landed_ms: null } });
    render(<Task data={open} route={at} again={nothing} />, root);
    expect(text(".hd .one")).toEqual(["Open · made in loop LOOP-5, started 03-20 14:00 and not landed"]);
  });

  it("reads the place of the Task with the Feature he came by", async () => {
    const k = kernel(() => taskPlace());
    vi.stubGlobal("fetch", k.fetch);
    await taskPage.read(at);
    expect(k.asked).toEqual(["/api/place?product=lantern&thing=TSK-6&f=FEA-8"]);
  });
});

describe("what needs him", () => {
  const Needs = needsPage.View;
  const at = parse("/p/lantern/needs", "");

  it("lists what holds the work first, then what can wait, then what is parked, each row numbered and opening its detail", () => {
    const asks = [
      ask(1, { holds: true, question: "When is REL-3 due?", means: "It stays outside the figures.", raised_by: "provost", thing: { kind: "release", id: "REL-3", name: "Later", href: "/p/lantern/r/REL-3" } }),
      ask(2, { default: "The link is enough." }),
      ask(3, { state: "parked", thing: null }),
    ];
    // Each group is a Section; he has opened the two that come closed, on an earlier visit.
    for (const name of ["pauses-nothing", "for-later"]) window.localStorage.setItem("provost.section.needs." + name, "open");
    render(<Needs data={needsRead(asks)} route={at} again={nothing} />, root);
    // No heading and no sentence stand over the list; "Yours to confirm" is the Section at its foot, folded.
    expect(root.querySelector(".ph")).toBeNull();
    expect(text("section.sec .sech .t")).toEqual(["Pauses work", "Pauses nothing", "For later", "Yours to confirm"]);
    expect(text("section.sec .sech .f")).toEqual(["· 1", "· 1", "· 1", "· no choice is left to confirm"]);
    expect(text(".nr .n")).toEqual(["1", "2", "3"]);
    expect(root.querySelectorAll(".nr.hold").length).toBe(1);
    expect(text(".nr .w > b")).toEqual(["When is REL-3 due?", "Question 2?", "Question 3?"]);
    expect(text(".nr .w small")).toEqual(["It stays outside the figures.", "If you say nothing: The link is enough.", "Put off by you."]);
    expect(hrefs("a.nr")).toEqual(["/p/lantern/needs/ASK-1", "/p/lantern/needs/ASK-2", "/p/lantern/needs/ASK-3"]);
    expect(text(".nr .pl")).toEqual(["REL-3 · Later", "FEA-9 · Invite a reader by name", "Lantern"]);
    expect(root.textContent).not.toContain("arrive at a later step");
  });

  it("says so when nothing needs him", () => {
    const data = needsRead([]);
    data.frame.banner = banner({ needs: { open: 0, holding: 0, href: "/p/lantern/needs" } });
    render(<Needs data={data} route={at} again={nothing} />, root);
    expect(text(".needs .fine.none")[0]).toContain("Nothing is in this list.");
    expect(text("section.sec .sech .t")).toEqual(["Yours to confirm"]);
    expect(root.querySelectorAll(".nr").length).toBe(0);
  });
});

describe("history", () => {
  const History = historyPage.View;

  it("draws each entry newest first: number, time, who, command, things as links, what changed, cause", () => {
    const rows = [
      entry(142, { command: "ask", who: { kind: "provost", name: null }, cause: "REL-3 has no dates", changed: [], things: [{ kind: "ask", id: "ASK-1", name: null, href: null }, { kind: "release", id: "REL-3", name: "Later", href: "/p/lantern/r/REL-3" }] }),
      entry(141),
      entry(140, { who: { kind: "owner", name: null }, happened_ms: Date.UTC(2026, 2, 18, 12, 0), changed: [{ kind: "release", id: "REL-2", field: "cap", from: null, to: "$1,000.00" }] }),
    ];
    render(<History data={historyRead(rows)} route={parse("/p/lantern/history", "")} again={nothing} />, root);
    expect(text("table.hist tbody td.id")).toEqual(["142", "141", "140"]);
    expect(text("table.hist tbody tr:nth-child(1) td").slice(2)).toEqual(["Provost", "ask", "ASK-1, REL-3", "", "REL-3 has no dates"]);
    expect(text("table.hist tbody tr:nth-child(2) td").slice(2)).toEqual(["builder on the main line", "Feature's status moved", "FEA-8", "status: building → done", ""]);
    expect(text("table.hist tbody tr:nth-child(3) td")[2]).toBe("you");
    expect(text("table.hist tbody tr:nth-child(3) td.g")).toEqual(["cap: nothing → $1,000.00"]);
    expect(text("table.hist .mk")).toEqual(["said to be 03-18 12:00"]);
    expect(hrefs("table.hist td.t a")).toEqual(["/p/lantern/r/REL-3", "/p/lantern/f/FEA-8", "/p/lantern/f/FEA-8"]);
    expect(root.querySelector(".older")).toBeNull();
  });

  it("folds a large entry's things and changes behind their count, so a load stays one row with every link kept", () => {
    const things = Array.from({ length: 9 }, (_, i) => ({ kind: "feature", id: "FEA-" + (i + 1), name: null, href: "/p/lantern/f/FEA-" + (i + 1) }));
    const changed = things.map((thing) => ({ kind: "feature", id: thing.id, field: "status", from: null, to: "planned" }));
    render(<History data={historyRead([entry(9, { command: "load", things, changed }), entry(8)])} route={parse("/p/lantern/history", "")} again={nothing} />, root);
    expect(text("table.hist tbody tr:nth-child(1) details.many summary")).toEqual(["9 things", "9 changes"]);
    expect(root.querySelectorAll("table.hist tbody tr:nth-child(1) td.t details a").length).toBe(9);
    expect(root.querySelectorAll("table.hist tbody tr:nth-child(1) td.g details .chg").length).toBe(9);
    expect(root.querySelector("table.hist tbody tr:nth-child(2) details")).toBeNull();
  });

  it("reads on with `before` when Older is pressed, and keeps what it read while the head is read again", async () => {
    const k = kernel(() => historyRead([entry(139), entry(138)], false));
    vi.stubGlobal("fetch", k.fetch);
    const at = parse("/p/lantern/history", "?thing=FEA-8");
    render(<History data={historyRead([entry(141), entry(140)], true)} route={at} again={nothing} />, root);
    expect(text(".hd h1")).toEqual(["Every change to FEA-8"]);
    root.querySelector<HTMLButtonElement>(".older button")!.click();
    await tick();
    await tick();
    expect(k.asked).toEqual(["/api/history?product=lantern&thing=FEA-8&before=140"]);
    expect(text("table.hist tbody td.id")).toEqual(["141", "140", "139", "138"]);
    expect(root.querySelector(".older")).toBeNull();

    // A new entry arrives and the head is read again: the older rows stay, none is drawn twice.
    render(<History data={historyRead([entry(142), entry(141), entry(140), entry(139)], true)} route={at} again={nothing} />, root);
    await tick();
    expect(text("table.hist tbody td.id")).toEqual(["142", "141", "140", "139", "138"]);
  });

  it("asks the kernel for the history of the thing in the address", async () => {
    const k = kernel(() => historyRead([]));
    vi.stubGlobal("fetch", k.fetch);
    await historyPage.read(parse("/p/lantern/history", "?thing=REL-2"));
    // Beside it, where the thing stands: the breadcrumb reads its whole path however he came.
    expect(k.asked).toEqual(["/api/history?product=lantern&thing=REL-2", "/api/place?product=lantern&thing=REL-2"]);
  });

  it("asks only for the history where it is the whole Product's, or of something that has no place", async () => {
    const k = kernel(() => historyRead([]));
    vi.stubGlobal("fetch", k.fetch);
    await historyPage.read(parse("/p/lantern/history", ""));
    await historyPage.read(parse("/p/lantern/history", "?thing=RUN-7"));
    expect(k.asked).toEqual(["/api/history?product=lantern", "/api/history?product=lantern&thing=RUN-7"]);
  });

  it("opened at a change, reads the record from that change back, marks its row and offers the newest changes", async () => {
    const k = kernel(() => historyRead([]));
    vi.stubGlobal("fetch", k.fetch);
    await historyPage.read(parse("/p/lantern/history", "?change=141"));
    expect(k.asked).toEqual(["/api/history?product=lantern&before=142"]);
    render(<History data={historyRead([entry(141), entry(140)])} route={parse("/p/lantern/history", "?change=141")} again={nothing} />, root);
    expect(text("table.hist tr.at td.id")).toEqual(["141"]);
    expect(text("p.from")).toEqual(["From change 141, as it took effect, and what came before it. The newest changes"]);
    expect(hrefs("p.from a")).toEqual(["/p/lantern/history"]);
    // Opened at none, no row is marked and nothing is said of it.
    render(<History data={historyRead([entry(141), entry(140)])} route={parse("/p/lantern/history", "")} again={nothing} />, root);
    expect(root.querySelector("table.hist tr.at")).toBeNull();
    expect(root.querySelector("p.from")).toBeNull();
  });
});

describe("every page down the rail", () => {
  it("writes no style by script, and offers '+ New' only where a list of the next thing down is drawn", () => {
    const pages = [
      <Whole def={productPage} data={productPlace()} route={parse("/p/lantern", "")} />,
      <Whole def={productPage} data={productPlace()} route={parse("/p/lantern", "?tab=outcomes")} />,
      <Whole def={productPage} data={productPlace()} route={parse("/p/lantern", "?tab=releases")} />,
      <Whole def={productPage} data={productPlace()} route={parse("/p/lantern", "?tab=features")} />,
      <Whole def={productPage} data={productPlace()} route={parse("/p/lantern", "?tab=runs")} />,
      <Whole def={outcomePage} data={outcomePlace()} route={parse("/p/lantern/o/OUT-2", "")} />,
      <Whole def={outcomePage} data={outcomePlace()} route={parse("/p/lantern/o/OUT-2", "?tab=features")} />,
      <Whole def={releasePage} data={releasePlace()} route={parse("/p/lantern/r/REL-2", "")} />,
      <Whole def={releasePage} data={releasePlace()} route={parse("/p/lantern/r/REL-2", "?tab=features")} />,
      <Whole def={featurePage} data={featurePlace()} route={parse("/p/lantern/f/FEA-8", "")} />,
      <Whole def={featurePage} data={featurePlace()} route={parse("/p/lantern/f/FEA-8", "?tab=tasks")} />,
      <Whole def={taskPage} data={taskPlace()} route={parse("/p/lantern/t/TSK-6", "")} />,
      <Whole def={needsPage} data={needsRead([ask(1, { holds: true })])} route={parse("/p/lantern/needs", "")} />,
      <Whole def={historyPage} data={historyRead([entry(142)])} route={parse("/p/lantern/history", "")} />,
    ];
    const made: string[] = [];
    const bar: string[] = [];
    for (const view of pages) {
      render(view, root);
      expect(root.querySelectorAll("[style]").length).toBe(0);
      made.push(text(".add").join(", "));
      bar.push(text("#navbar button.newvar").join(", "));
      render(null, root);
    }
    // In the content: only the list of the next thing down offers one. A variation is started from the bar.
    expect(made).toEqual(["", "+ New Outcome", "+ New Release", "", "", "", "+ New Feature", "", "+ New Feature", "", "+ New Task", "", "", ""]);
    // In the bar: "+ New variation" on every tab of the three levels that have variations, and nowhere else.
    const v = "+ New variation";
    expect(bar).toEqual([v, v, v, v, v, v, v, "", "", v, v, "", "", ""]);
  });

  it("goes down by a Feature with no Outcome or Release without a broken link", () => {
    render(<featurePage.View data={featurePlace({ outcome: null, release: null, thing: feature(8, { outcome: null, release: null }) })} route={parse("/p/lantern/f/FEA-8", "")} again={nothing} />, root);
    expect(text(".hd .kind")).toEqual(["Feature · in no Outcome · in no Release"]);
    expect(hrefs(".hd .kind a")).toEqual([]);
  });
});
