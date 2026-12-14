import { render } from "preact";
import { act } from "preact/test-utils";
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
import { Whole } from "./draw_support";
import { banner } from "./frame_made_up";
import { ask, check, doc, entry, feature, featurePlace, historyRead, kernel, needsRead, outcome, outcomePlace, productPlace, releasePlace, task, taskPlace } from "./pages_made_up";
import { Held, opened } from "./rail_made_up";
import { conversation, kernelOf, until } from "./speak_made_up";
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

/** A page's own entries of the one Menu, drawn alone: what the frame draws inside the Menu under "Here". */
const menu = <T,>(def: { menu?: (data: T, route: ReturnType<typeof parse>, at: { again: () => void; close: () => void }) => unknown }, data: T, route: ReturnType<typeof parse>) =>
  render(<AgentInView.Provider value={(data as { frame?: { agent?: AgentShown | null } }).frame?.agent ?? null}><div id="menu">{def.menu?.(data, route, { again: nothing, close: nothing }) as never}</div></AgentInView.Provider>, root);

describe("the Product", () => {
  /** The page as the frame draws it: its navigation bar, then its content. */
  const Product = (props: { data: ReturnType<typeof productPlace>; route: ReturnType<typeof parse>; again: () => void }) => <Whole def={productPage} {...props} />;
  const at = parse("/p/lantern", "");

  it("puts the six measures and the review link above the work",()=>{
    render(<Product data={productPlace()} route={at} again={nothing}/>,root);
    expect(text(".overview h1")).toEqual(["Lantern"]);
    expect(text(".purpose")).toEqual(["A made-up reading-list app."]);
    expect(root.querySelectorAll(".scoreboard > *")).toHaveLength(6);
    expect(hrefs(".requestSummary a")).toEqual(["/p/lantern?tab=needs"]);
    expect(root.querySelector("#work,#budget,.runs")).toBeNull();
  });
  it("keeps Settings free of operational controls", () => {
    render(<Product data={productPlace()} route={parse("/p/lantern", "?tab=settings")} again={nothing} />, root);
    expect(root.querySelector(".workActions, .workStatus, button.pause, button.resume")).toBeNull();
    expect(hrefs(".settingsGrid a")).not.toContain("/p/lantern/leaving");
    expect(hrefs(".settingsGrid a")).toContain("/p/lantern/cost?tab=comes");
  });

  it("says it is paused when the kernel's word on its work says so", () => {
    const data = productPlace({ work: work({ hold: "paused", hold_since_ms: Date.UTC(2026, 2, 21, 11, 2) }) });
    // On the Runs tab, at the head of its first Section. Resume belongs to Overview.
    render(<Product data={data} route={parse("/p/lantern", "?tab=runs")} again={nothing} />, root);
    expect(text("section.sec#work .sech")).toEqual(["Current work · paused · none running"]);
    expect(text("dl.workstrip [data-figure=hold]")).toEqual(["Pausedby you since 11:02"]);
    expect(root.querySelector("dl.workstrip button")).toBeNull();
    render(<Product data={data} route={at} again={nothing} />, root);
    expect(text(".scopeControl button")).toEqual(["Start"]);
  });

  it("keeps row controls separate from navigation and shows inherited pauses", () => {
    const data = productPlace();
    const outcome = data.page.outcomes[0]!;
    const feature = data.page.features.find(f => f.id === "FEA-9")!;
    const release = data.page.releases[0]!;
    release.control = { paused: true, inherited: null };
    outcome.control = { paused: true, inherited: null };
    feature.control = { paused: false, inherited: "OUT-2" };
    for (const [tab, label] of [["outcomes", "Resume " + outcome.id], ["releases", "Resume " + release.id], ["features", "Pause FEA-9"]]) {
      render(<Product data={data} route={parse("/p/lantern", "?tab=" + tab)} again={nothing} />, root);
      expect(root.querySelector("thead th:nth-child(3)")?.textContent).toContain("Paused");
      const button = root.querySelector(`td[data-name="Paused"] button[aria-label="${label}"]`);
      expect(button).toBeTruthy();
      expect(button!.closest("a")).toBeNull();
    }
    expect(root.querySelector('input[placeholder="All pause states"]')).toBeTruthy();
    expect(text("td .scopeControl [role=status]")).toContain("Paused by OUT-2");
  });

  it("links every Outcome, Release and Feature and filters Features by scope",async()=>{
    const data=productPlace();
    for (const tab of ["outcomes","releases","features"] as const){
      render(<Product data={data} route={parse("/p/lantern","?tab="+tab)} again={nothing}/>,root);
      expect(hrefs("tbody td:first-child a").sort()).toEqual(data.page[tab].map(r=>r.href).sort());
      expect(root.querySelector("thead th button")?.textContent).toContain("Key");
    }
    for(const [filter,value] of [["Outcome","OUT-2"],["Release","REL-2"]] as const){
      const input=root.querySelector<HTMLInputElement>("input[aria-label$="+filter+"]")!;
      input.value=value;input.dispatchEvent(new Event("input",{bubbles:true}));await Promise.resolve();
    }
    expect(text("tbody td:first-child")).toContain("FEA-9");
    expect(text('tbody td[data-name="Outcome"]').every(t=>t.startsWith("OUT-2"))).toBe(true);
    expect(text('tbody td[data-name="Release"]').every(t=>t.startsWith("REL-2"))).toBe(true);
  });
  it("pages by 25, sorts numeric keys, and resets the page on filtering",async()=>{
    const data=productPlace();
    const first=data.page.features[0]!;
    data.page.features=Array.from({length:26},(_,i)=>({...first,id:"FEA-"+(i+1),href:"/p/lantern/f/FEA-"+(i+1),release:i===25?"REL-3":"REL-2"}));
    render(<Product data={data} route={parse("/p/lantern","?tab=features")} again={nothing}/>,root);
    expect(text("tbody tr")).toHaveLength(25);
    expect(text("tbody td:first-child").at(-1)).toBe("FEA-25");
    root.querySelector<HTMLButtonElement>(".turn button:last-child")!.click();
    await Promise.resolve();
    expect(text("tbody td:first-child")).toEqual(["FEA-26"]);
    const filter=root.querySelector<HTMLInputElement>("input[aria-label$=Release]")!;
    filter.value="REL-2";filter.dispatchEvent(new Event("input",{bubbles:true}));
    await Promise.resolve();
    expect(text("tbody tr")).toHaveLength(25);
    root.querySelector<HTMLButtonElement>("thead th button")!.click();
    await Promise.resolve();
    expect(text("tbody td:first-child")[0]).toBe("FEA-25");
  });
  it("reads the place of its address, with the line passed through", async () => {
    const k = kernel(() => productPlace());
    vi.stubGlobal("fetch", k.fetch);
    await productPage.read(parse("/p/lantern", "?v=2"));
    expect(k.asked.sort()).toEqual(["/api/measures?product=lantern&line=2","/api/place?product=lantern&line=2"]);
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

  it("counts Outcomes without Features and shows acceptance independently of Feature progress",()=>{
    const standalone = outcome(2,{features_total:0,features_done:0,test:"passed",achieved:true});
    const data=productPlace({outcomes:[standalone,outcome(3,{features_total:0,features_done:0,test:"failed"}),outcome(4,{test:"passed",achieved:false,features_total:20,features_done:16})]});
    render(<productPage.View data={data} route={parse("/p/lantern","")} again={nothing}/>,root);
    expect(text(".scoreboard .metric b")[0]).toBe("1 of 3 achieved");
    render(<productPage.View data={data} route={parse("/p/lantern","?tab=outcomes")} again={nothing}/>,root);
    expect(text('td[data-name=Result]')).toEqual(["Achieved","Missed","Features incomplete"]);
    expect(root.textContent).not.toContain("0 of 0");
    render(<Outcome data={outcomePlace({thing:standalone,features:[]})} route={at} again={nothing}/>,root);
    expect(text(".evidence h2")).toEqual(["Achieved"]);
    expect(root.textContent).not.toContain("0 of 0");
  });

  it("shows the goal, tested result and source Run together, even without Features or a document", () => {
    const commit = "abcd123456789012345678901234567890123456";
    const data = outcomePlace({
      thing: outcome(2, { test: "passed", achieved: true, features_total: 0, features_done: 0 }),
      intent: "Readers can send a book to a friend.",
      acceptance: {
        ...check(9, { kind: "acceptance", name: "Send and open a shared book", bar: "dev" }),
        complete: true, passed_count: 2, failed_count: 0, not_measured: 0, commit, run: "RUN-17",
      },
      features: [],
    });
    render(<Outcome data={data} route={at} again={nothing} />, root);
    expect(text(".evidence .purpose")).toEqual(["What you wanted · Readers can send a book to a friend."]);
    expect(text(".evidence h2")).toEqual(["Achieved"]);
    expect(text(".acceptance p")).toEqual([
      "Latest acceptance check · Send and open a shared book",
      "2 passed · 0 failed · 0 unmeasured",
      "CHK-9 · checker · 03-19 10:00 · DEV · commit abcd12345",
    ]);
    expect(root.querySelector(".acceptance code")?.getAttribute("title")).toBe(commit);
    expect(hrefs(".evidence a.btn")).toContain("/p/lantern/run/RUN-17");
    expect(root.textContent).not.toContain("0 of 0");
  });

  it("keeps a partial check unverified and does not invent a commit or a Run", () => {
    const data = outcomePlace({
      thing: outcome(2, { features_done: 2, features_total: 2 }),
      acceptance: {
        ...check(10, { kind: "acceptance", name: "Sent a link. The recipient has not opened it yet.", passed: false }),
        complete: false, passed_count: 1, failed_count: 0, not_measured: 1,
      },
    });
    render(<Outcome data={data} route={at} again={nothing} />, root);
    expect(text(".evidence h2")).toEqual(["Unverified"]);
    expect(text(".acceptance p")).toContain("Partial check · 1 passed · 0 failed · 1 unmeasured");
    expect(text(".acceptance .fine")[0]).toContain("No commit recorded");
    expect(root.querySelector(".evidence a[href*='/run/']")).toBeNull();
  });

  it("opens Add evidence at this Outcome even after choosing the Product in the Agent", async () => {
    const data = outcomePlace();
    const calls = kernelOf({ "GET /api/conversation": () => conversation([]) });
    opened();
    render(<><Outcome data={data} route={at} again={nothing} /><Held frame={data.frame} route={at} /></>, root);
    await until("the Agent is ready", () => calls.length > 0);
    const about = () => text("#talk .lvb .l1 b")[0];
    await act(() => root.querySelector<HTMLButtonElement>("#talk .lvb")!.click());
    const product = [...root.querySelectorAll<HTMLButtonElement>("#talk .lvm button")].find((option) => option.querySelector("b")?.textContent === "Lantern")!;
    await act(() => product.click());
    expect(about()).toBe("Lantern");
    await act(() => root.querySelector<HTMLButtonElement>(".t-fold")!.click());
    expect(root.querySelector("#talk.folded")).not.toBeNull();
    const add = root.querySelector<HTMLButtonElement>(".evidence button.btn")!;
    expect(add.textContent).toBe("Add evidence");
    add.click();
    await until("the Agent is focused on this Outcome", () => about() === "OUT-2" && document.activeElement === root.querySelector("#talk textarea"));
    expect(calls.every((call) => call.method === "GET")).toBe(true);
  });

  it("says in one line whether it is achieved", () => {
    render(<Outcome data={outcomePlace()} route={at} again={nothing} />, root);
    // Where it stands is short words over its title; no line stands under the title (item 262), and how many
    // Features are done is the fact of its Features tab. The rule is said on hover over where it stands.
    expect(text(".hd .kind")).toEqual(["not achieved yet · no acceptance test yet"]);
    expect(text(".hd h1")).toEqual(["Sharing"]);
    expect(root.querySelector(".hd .one")).toBeNull();
    expect(root.querySelector(".pbar")).toBeNull();
    expect(root.querySelector(".hd .kind span")!.getAttribute("title")).toBe("Achievement requires a passing acceptance check and completion of every linked Feature that has not been dropped.");
    expect(text("#navbar .tabs a")).toEqual(["Outcome", "Features", "Runs"]);
    expect(hrefs("#navbar .tabs a")).toEqual(["/p/lantern/o/OUT-2", "/p/lantern/o/OUT-2?tab=features", "/p/lantern/o/OUT-2?tab=runs"]);
    // It has variations of its own (item 249): they are in the bar, on every tab.
    expect(text("#navbar .lines .none")).toEqual(["no variations"]);
    menu(outcomePage, outcomePlace(), at);
    expect(text("#menu a.needs-here")).toEqual(["Needs you here · 1"]);
    expect(hrefs("#menu a")).toEqual(["/p/lantern/needs", "/p/lantern/history?thing=OUT-2"]);
    expect(text("#menu a.history")).toEqual(["Activity"]);
  });

  it("lists on its Runs tab what ran for its Features, read by the Outcome itself", async () => {
    const k = kernel(() => ({ runs: [], more: false }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Outcome data={outcomePlace()} route={parse("/p/lantern/o/OUT-2", "?tab=runs")} again={nothing} />, root);
    await tick();
    await tick();
    expect(k.asked).toEqual(["/api/runs?product=lantern&thing=OUT-2"]);
    expect(text("section.sec[data-section=runs] .secw")).toEqual(["Runs · of OUT-2, newest first"]);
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
    // The figure and its terms are visible together.
    expect(text("section.sec[data-section=velocity] .secw")).toEqual(["Velocity · +0.121 ~ · behind"]);
    expect(root.querySelector("section.sec[data-section=velocity] abbr.approx")?.getAttribute("title")).toMatch(/^about: /);
    expect(text(".facts > div > b")).toEqual(["REL-2", "+0.121 ~", "0.525", "0.558 ~", "0.667", "0.778"]);
    expect(text(".facts > div:nth-child(4)")).toEqual(["0.558 ~cost used: $699.50 spent, budget $1,000.00, $320.00 of it before it began"]);
    // No sentence under the title (item 262): how it stands is the first Section, with what it has spent and its dates as its fact.
    expect(root.querySelector(".pbar")).toBeNull();
    expect(text("section.sec#budget .sech")).toEqual(["Budget and dates · $699.50 spent of $1,000.00 · 2026-03-11 to 03-30"]);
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
    expect(text("#menu a")).toEqual(["Activity", "Budget and dates"]);
    expect(hrefs("#menu a.budget-here")).toEqual(["/p/lantern/r/REL-2#budget"]);
  });

  it("shows why a Release is still open once under its title, only on the Release tab", () => {
    const reason = "Two Features still need to pass their checks.";
    const data = releasePlace({ open_reason: reason });
    render(<Release data={data} route={at} again={nothing} />, root);
    expect(text(".hd .one")).toEqual([reason]);
    render(<Release data={data} route={parse("/p/lantern/r/REL-2", "?tab=features")} again={nothing} />, root);
    expect(root.textContent).not.toContain(reason);
    const met = releasePlace({ thing: { ...data.page.thing, state: "met", current: false }, open_reason: reason });
    render(<Release data={met} route={at} again={nothing} />, root);
    expect(root.querySelector(".hd .one")).toBeNull();
  });

  it("distinguishes 100% of Features complete from a Release still awaiting an acceptance test", () => {
    const data = releasePlace({ open_reason: "OUT-1 needs an acceptance test." });
    data.page.velocity = { ...data.page.velocity!, time: null, cost: null, value: 1, standing: "completion", approx: false, scope: { value: 1, done: 6, of: 6 } };
    data.page.thing.features_done = data.page.thing.features_total;
    render(<Release data={data} route={at} again={nothing} />, root);
    expect(text(".hd .one")).toEqual([data.page.open_reason]);
    expect(text("section[data-section=velocity] .secw")).toEqual(["Velocity · 100% · Features complete"]);
    expect(text(".facts > div:nth-child(2)")).toEqual(["100%Features complete"]);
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

  it("defaults to seven days and sorts numerically in the selected window", () => {
    const data = releasePlace({ features: [
      feature(7, { attempts: { day: 2, week: 2, month: 20 } }),
      feature(8, { attempts: { day: 1, week: 11, month: 12 } }),
    ] });
    render(<Release data={data} route={parse("/p/lantern/r/REL-2", "?tab=features")} again={nothing} />, root);
    const values = () => text('td[data-name="Attempts"]');
    expect(values()).toEqual(["2", "11"]);
    act(() => root.querySelector<HTMLButtonElement>(".attemptHeader button")!.click());
    expect(values()).toEqual(["11", "2"]);
    const select = root.querySelector<HTMLSelectElement>(".attemptPeriod")!;
    act(() => {
      select.value = "day";
      select.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(values()).toEqual(["2", "1"]);
  });

  it("lists its Features with their Outcome, each a link, on its Features tab", () => {
    render(<Release data={releasePlace()} route={at} again={nothing} />, root);
    expect(root.querySelector("table.feas")).toBeNull();
    render(<Release data={releasePlace()} route={parse("/p/lantern/r/REL-2", "?tab=features")} again={nothing} />, root);
    expect(root.querySelector(".facts, .budact")).toBeNull();
    expect(text("table.feas thead th")).toEqual(["Feature", "", "Outcome", "State", "Attempts ↕24h7d30d", "Since", "Paused", ""]);
    expect(hrefs("table.feas tr.lk td.id a")).toEqual(["/p/lantern/f/FEA-7", "/p/lantern/f/FEA-8"]);
    expect(text("table.feas tbody td.q:nth-child(3)")).toEqual(["OUT-2", "OUT-1"]);
  });
});

describe("the Feature", () => {
  /** The page as the frame draws it: its navigation bar, then its content. */
  const Feature = (props: { data: Parameters<typeof featurePage.View>[0]["data"]; route: ReturnType<typeof parse>; again: () => void }) => <Whole def={featurePage} {...props} />;
  const at = parse("/p/lantern/f/FEA-8", "");
  const tasksAt = parse("/p/lantern/f/FEA-8", "?tab=tasks");

  it("draws its status, its Tasks, its passes and its checks", () => {
    render(<Feature data={featurePlace()} route={at} again={nothing} />, root);
    expect(text(".hd .kind")).toEqual([]);
    expect(text(".hd h1")).toEqual(["Comments on a shared book"]);
    expect(text(".hd .one")).toEqual(["Done, since 03-20 09:00 · no full check yet."]);
    expect(root.querySelector(".pbar, .hd-r")).toBeNull();
    expect(text("#navbar .tabs a")).toEqual(["Feature", "Tasks", "Runs"]);
    menu(featurePage, featurePlace(), at);
    expect(hrefs("#menu a")).toEqual(["/p/lantern/history?thing=FEA-8"]);
    expect(text("#menu button")).toEqual(["Open Claude Code here"]);

    // The Feature tab: whether it is done (its latest checks) and its document.
    render(<Feature data={featurePlace()} route={at} again={nothing} />, root);
    expect(text("section.sec[data-section=checks] .secw")).toEqual(["Verification · 1 passed"]);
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
    expect(text("section.sec[data-section=tasks] .secw")).toEqual(["Tasks · 0 open, 2 finished or dropped"]);
  });

  it("lists on its Runs tab all its runs, read by the Feature itself, then its passes", async () => {
    const k = kernel(() => ({ runs: [], more: false }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Feature data={featurePlace()} route={parse("/p/lantern/f/FEA-8", "?tab=runs")} again={nothing} />, root);
    await tick();
    await tick();
    expect(k.asked).toEqual(["/api/runs?product=lantern&thing=FEA-8"]);
    expect(text("section.sec .secw")).toEqual(["Runs · none at work", "Attempts · none yet"]);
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
    await tick();
    expect(k.asked).toEqual(["/api/spec/read?product=lantern&name=features%2FFEA-8.md"]);
    expect(text(".doc.md h3.md-h1")).toEqual(["FEA-8"]);
    expect(text(".doc.md p")).toEqual(["A reader can leave a comment."]);
    // The document is a Section: its header says its file and when it changed, and "Edit" stands at its right.
    expect(text("section.sec[data-section=document] .sech")).toEqual(["Specification · features/FEA-8.md · changed 03-19"]);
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
    expect(text("section.sec .secw")).toEqual(["What is owed · finished"]);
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
    expect(text("#menu a")).toEqual(["Activity"]);
    expect(text("#menu button")).toEqual(["Open Claude Code here"]);
  });

  it("lists on its Runs tab the runs that worked it, and nothing else", async () => {
    const k = kernel(() => ({ runs: [], more: false }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Task data={taskPlace()} route={parse("/p/lantern/t/TSK-6", "?f=FEA-8&tab=runs")} again={nothing} />, root);
    await tick();
    await tick();
    expect(k.asked).toEqual(["/api/runs?product=lantern&thing=TSK-6"]);
    expect(text("section.sec .secw")).toEqual(["Runs · of TSK-6, newest first"]);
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
    render(<Needs data={needsRead(asks)} route={at} again={nothing} />, root);
    expect(text("tbody td:last-child")).toEqual(["Holding up work","Can wait","For later"]);
    expect(text("tbody td:nth-child(2)")).toEqual(["When is REL-3 due?", "Question 2?", "Question 3?"]);
    expect(hrefs("tbody td:first-child a")).toEqual(["/p/lantern/needs/ASK-1", "/p/lantern/needs/ASK-2", "/p/lantern/needs/ASK-3"]);
    expect(text("tbody td:nth-child(3)")).toEqual(["REL-3 · Later", "FEA-9 · Invite a reader by name", "Lantern"]);
    expect(root.textContent).not.toContain("arrive at a later step");
  });

  it("says so when nothing needs him", () => {
    const data = needsRead([]);
    data.frame.banner = banner({ needs: { open: 0, holding: 0, href: "/p/lantern/needs" } });
    render(<Needs data={data} route={at} again={nothing} />, root);
    expect(text(".needs .fine.none")[0]).toContain("Nothing pending.");
    expect(root.querySelector("table.requests")).toBeNull();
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
    expect(text("table.hist tbody small.id")).toEqual(["142", "141", "140"]);
    expect(text("table.hist tbody tr:nth-child(1) td").slice(1)).toEqual(["Question raised REL-3 has no dates", "Provost", "Decision", "ASK-1, REL-3"]);
    expect(text("table.hist tbody tr:nth-child(2) td").slice(1)).toEqual(["status: building → done", "builder on the main line", "Work", "FEA-8"]);
    expect(text("table.hist tbody tr:nth-child(3) td")[2]).toBe("you");
    expect(text("table.hist tbody tr:nth-child(3) td.g")).toEqual(["cap: nothing → $1,000.00"]);
    expect(text("table.hist .mk")).toEqual(["said to be 03-18 12:00"]);
    expect(hrefs("table.hist td.t a")).toEqual(["/p/lantern/r/REL-3", "/p/lantern/f/FEA-8", "/p/lantern/f/FEA-8"]);
    expect(root.querySelector(".older")).toBeNull();
  });

  it("uses Stop language for old History commands, fields and built-in notes", () => {
    const row = entry(140, { command: "halt", cause: "halted by you", changed: [{ kind: "product", id: "lantern", field: "halted", from: "false", to: "true" }] });
    render(<History data={historyRead([row])} route={parse("/p/lantern/history", "?change=140")} again={nothing} />, root);
    expect(text("td.c")).toEqual(["Control"]);
    expect(root.querySelector("td.c")?.getAttribute("title")).toBe("Stop");
    expect(text(".chg")).toEqual(["stopped: false → true"]);
    expect(text(".cause")).toEqual(["stopped by you"]);
    expect(row.cause).toBe("halted by you");
  });

  it("summarizes a large import and opens all its changes and links at a stable address", () => {
    const things = Array.from({ length: 9 }, (_, i) => ({ kind: "feature", id: "FEA-" + (i + 1), name: null, href: "/p/lantern/f/FEA-" + (i + 1) }));
    const changed = things.map((thing) => ({ kind: "feature", id: thing.id, field: "status", from: null, to: "planned" }));
    const data = historyRead([entry(9, { command: "load", things, changed }), entry(8)]);
    const path = "/p/lantern/history";
    render(<History data={data} route={parse(path, "?thing=FEA-1")} again={nothing} />, root);
    expect(text("tr:first-child td.g a")).toEqual(["brought in · 9 changes"]);
    expect(hrefs("tr:first-child td.g a")).toEqual([path + "?thing=FEA-1&change=9"]);
    expect(text("tr:first-child td.t")).toEqual(["FEA-1, FEA-2 +7"]);
    expect(root.querySelector("td.g .chg")).toBeNull();

    render(<History data={data} route={parse(path, "?thing=FEA-1&change=9")} again={nothing} />, root);
    expect(root.querySelectorAll("table.hist tr.at td.t a").length).toBe(9);
    expect(root.querySelectorAll("table.hist tr.at td.g .chg").length).toBe(9);
    expect(root.querySelector("table.hist details")).toBeNull();
  });

  it("reads on with `before` when Older is pressed, and keeps what it read while the head is read again", async () => {
    const k = kernel(() => historyRead([entry(139), entry(138)], false));
    vi.stubGlobal("fetch", k.fetch);
    const at = parse("/p/lantern/history", "?thing=FEA-8");
    render(<History data={historyRead([entry(141), entry(140)], true)} route={at} again={nothing} />, root);
    expect(text(".overviewHead h1")).toEqual(["Activity · FEA-8"]);
    root.querySelector<HTMLButtonElement>(".older button")!.click();
    await tick();
    await tick();
    expect(k.asked).toEqual(["/api/history?product=lantern&thing=FEA-8&before=140"]);
    expect(text("table.hist tbody small.id")).toEqual(["141", "140", "139", "138"]);
    expect(root.querySelector(".older")).toBeNull();

    // A new entry arrives and the head is read again: the older rows stay, none is drawn twice.
    render(<History data={historyRead([entry(142), entry(141), entry(140), entry(139)], true)} route={at} again={nothing} />, root);
    await tick();
    expect(text("table.hist tbody small.id")).toEqual(["142", "141", "140", "139", "138"]);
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
    expect(text("table.hist tr.at small.id")).toEqual(["141"]);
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
    expect(made).toEqual(["", "+ Add Outcome", "+ Add Release", "+ Add Feature", "", "", "+ Add Feature", "", "+ Add Feature", "", "+ Add Task", "", "", ""]);
    // In the bar: "+ New variation" on every tab of the three levels that have variations, and nowhere else.
    const v = "+ New variation";
    expect(bar).toEqual([v, v, v, v, v, v, v, "", "", v, v, "", "", ""]);
  });

  it("goes down by a Feature with no Outcome or Release without a broken link", () => {
    render(<featurePage.View data={featurePlace({ outcome: null, release: null, thing: feature(8, { outcome: null, release: null }) })} route={parse("/p/lantern/f/FEA-8", "")} again={nothing} />, root);
    expect(text(".hd .kind")).toEqual([]);
    expect(hrefs(".hd .kind a")).toEqual([]);
  });
});
