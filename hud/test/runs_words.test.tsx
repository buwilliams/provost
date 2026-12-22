// What a run, a Product's work and the technical detail say, in plain words, from made-up rows.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PassProgress } from "../src/api";
import { Banner } from "../src/frame/Banner";
import { atWorkFact, convergenceWords, page as featurePage, passesFact } from "../src/pages/Feature";
import { stampOf, timeOf } from "../src/format";
import { page as productPage } from "../src/pages/Product";
import { page as productsPage } from "../src/pages/Products";
import { page as runPage, runTab } from "../src/pages/Run";
import { page as taskPage } from "../src/pages/Task";
import { devWords, packageParts } from "../src/parts/detail";
import { RunTable, costWords, countWords, endWords, kindWords, minutesSince, stateWords } from "../src/parts/runs";
import { WorkStrip, workLoud } from "../src/parts/work";
import { hangs, pageFile, parse } from "../src/router";
import { Whole } from "./draw_support";
import { T0, banner, glance, productsRow } from "./frame_made_up";
import { check, feature, featurePlace, kernel, productPlace, task, taskPlace } from "./pages_made_up";
import { DEV, agentPackage, commit, ended, event, run, runRead, work } from "./runs_made_up";
import { reply, say } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  vi.stubGlobal("fetch", kernel(address => address.startsWith("/api/runs?") ? { runs: [], more: false } : undefined).fetch);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));
const text2 = (under: Element, selector: string) => [...under.querySelectorAll(selector)].map((e) => clean(e.textContent));
const hrefs = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.getAttribute("href"));
const nothing = () => {};
const words = (row: ReturnType<typeof run>) => stateWords(row, T0, "UTC");

describe("where a run stands, in plain words", () => {
  it("works out nothing but the whole minutes since a time the kernel gave", () => {
    expect(minutesSince(T0 - 4 * 60000, T0)).toBe(4);
    expect(minutesSince(T0 - 4 * 60000 - 59000, T0)).toBe(4);
    expect(minutesSince(T0 + 5000, T0)).toBe(0);
  });

  it("says each state", () => {
    expect(words(run(7))).toBe("Running · 4 min · cargo test");
    expect(words(run(7, { in_flight: null }))).toBe("Running · 4 min");
    expect(words(run(8, { state: "waiting", waiting_for: "room", started_ms: null }))).toBe("Waiting · machine is full");
    expect(words(run(8, { state: "waiting", waiting_for: null, started_ms: null }))).toBe("Waiting");
    expect(words(run(6, { warning: "stalled", last_heard_ms: T0 - 16 * 60000 }))).toBe("Running · no update for 16 min");
    expect(words(run(9, { warning: "not_heard", last_heard_ms: Date.UTC(2026, 2, 21, 10, 2) }))).toBe("Running · machine unreachable since 10:02");
    expect(words(ended(4, "said_nothing"))).toBe("Failed · no result reported");
    expect(words(ended(2, "dollar_cap"))).toBe("Stopped · spending limit reached");
  });

  it("shows the current terms on Runs with notes from older kernels", () => {
    for (const [how, note, shown] of [["halted", "halted by you", "stopped by you"]] as const) {
      const row = ended(5, how, { end: { how, note, turn: null } });
      render(<runPage.View data={runRead({ run: row })} route={parse("/p/lantern/run/RUN-5", "")} again={nothing} />, root);
      expect(text(".runfacts .note")).toEqual([shown]);
      expect(row.end?.note).toBe(note);
      render(null, root);
    }
  });

  it("counts Running, Waiting and Paused separately from terminal Runs", () => {
    expect(countWords([])).toBe("None yet.");
    expect(countWords([run(7), ended(5, "finished")])).toBe("1 running");
    expect(countWords([run(7, { state: "paused", waiting_for: "product_cap" }), ended(5, "finished")])).toBe("1 paused");
    expect(countWords([run(8), run(7, { state: "paused", waiting_for: "due" })])).toBe("1 running · 1 paused");
    expect(countWords([run(7, { state: "waiting", waiting_for: "room" })])).toBe("1 waiting");
    expect(countWords([ended(5, "finished"), ended(6, "halted"), ended(7, "crashed")])).toBe("No active Runs");
  });

  it("says which limit a run waits on, where the kernel names one", () => {
    const waiting = (waiting_for: "room" | "spacing" | "disk" | "subscription", waiting_limit: string | null) => words(run(8, { state: "waiting", waiting_for, waiting_limit, started_ms: null }));
    expect(waiting("spacing", "4 starts a minute")).toBe("Waiting · 4 starts a minute");
    expect(waiting("room", "2 runs at once")).toBe("Waiting · 2 runs at once");
    expect(waiting("room", "1536 MB of memory kept free")).toBe("Waiting · 1536 MB of memory kept free");
    expect(waiting("disk", "5000 MB of disk kept free")).toBe("Waiting · disk nearly full · 5000 MB of disk kept free");
    expect(waiting("spacing", null)).toBe("Waiting · starting shortly");
    expect(waiting("subscription", "retry at 4pm")).toBe("Waiting · subscription limit · retry at 4pm");
    expect(words(run(8, { state: "paused", waiting_for: "pause" }))).toBe("Paused · by you");
  });

  it("keeps each reason available in Run details", () => {
    const waiting = (["room", "spacing", "record", "disk", "machine", "first_build", "subscription"] as const)
      .map((waiting_for) => words(run(8, { state: "waiting", waiting_for })));
    const paused = (["pause", "halt", "stretch_limit", "product_cap", "due"] as const)
      .map((waiting_for) => words(run(8, { state: "paused", waiting_for })));
    expect(new Set([...waiting, ...paused]).size).toBe(12);
    for (const said of waiting) expect(said).toMatch(/^Waiting · /);
    for (const said of paused) expect(said).toMatch(/^Paused · /);
    const hows = ["finished", "parked", "said_nothing", "turn", "crashed", "would_not_start", "halted", "dollar_cap", "time_cap", "stalled", "machine_lost"] as const;
    const ends = hows.map((how) => endWords(how, null));
    expect(new Set(ends).size).toBe(hows.length);
    expect(endWords("turn", "waiting")).toBe("its agents were still at work");
    expect(endWords("turn", "nothing_ready")).toBe("nothing was ready");
    expect(endWords("turn", "needs_him")).toBe("what is left needs you");
    expect(endWords("turn", "held")).toBe("it settled nothing");
  });

  it("says what a run has cost, with no sum of its own beside it", () => {
    expect(costWords(ended(5, "finished", { cost_cents: 42 }))).toBe("$0.42");
    expect(costWords(run(7, { cost_cents: null }))).toBe("");
    expect(costWords(run(7, { cost_cents: 12, cost_counted: false }))).toBe("$0.12 ~");
    expect(costWords(ended(6, "halted", { cost_cents: null, cost_counted: false }))).toBe("no cost counted");
    expect(kindWords(run(7))).toBe("worker · builder");
    expect(kindWords(run(3, { kind: "coordinating", role: null }))).toBe("session");
  });
});

describe("a Product's work, in one sentence", () => {
  /** The strip's figures as he reads them: "Label: value", in order. */
  const figures = (w: ReturnType<typeof work>) => {
    render(null, root);
    render(<WorkStrip productHref="/p/lantern" work={w} zone="UTC" />, root);
    return [...root.querySelectorAll("dl.workstrip .wf")].map((f) => clean(f.querySelector("dt")!.textContent) + ": " + clean(f.querySelector("dd")!.textContent));
  };

  it("says what runs, what is held, and what is ready, each as a figure", () => {
    expect(figures(work())).toEqual(["Running: 0"]);
    expect(figures(work({ running: 2 }))).toEqual(["Running: 2"]);
    expect(figures(work({ running: 1, waiting: 1 }))).toEqual(["Running: 1", "Waiting: 1"]);
    expect(figures(work({ hold: "halted", hold_since_ms: Date.UTC(2026, 2, 21, 14, 2) }))).toEqual(["Stopped: by you since 14:02", "Running: 0"]);
    expect(figures(work({ hold: "halted", hold_from_start: true, hold_since_ms: Date.UTC(2026, 2, 21, 14, 2) }))[0]).toBe("Not started: by you since 14:02");
    // His pause holds at once: what it stopped waits, and nothing is said to be starting.
    expect(figures(work({ hold: "paused", hold_since_ms: Date.UTC(2026, 2, 21, 14, 2), waiting: 1 }))).toEqual(["Paused: by you since 14:02", "Running: 0"]);
    expect(figures(work({ running: 1, machine: { id: "mac-2", name: "the loft", here: false, state: "not_heard" } }))).toEqual(["Running: 1", "Machine: the loft, not heard from"]);
  });

  it("says once, with git's reason, that landed work would not push (item 225)", () => {
    const not_pushed = { pass: "LOOP-3", commit: "0123456789abcdef0123456789abcdef01234567", branch: "provost-main-line", reason: "error: remote unpack failed", since_ms: T0 };
    expect(figures(work({ running: 1, not_pushed }))).toEqual(["Running: 1", "Not on the remote: Provost could not push the branch provost-main-line (error: remote unpack failed)"]);
    expect([workLoud(work({ not_pushed })), workLoud(work())]).toEqual([true, false]);
  });

  it("keeps work details on Runs and Pause or Resume on Overview", () => {
    const going = productPlace({ work: work({ running: 2, owed: { ...work().owed, ready: 3 } }) });
    for (const tab of ["", "?tab=outcomes", "?tab=releases", "?tab=features", "?tab=runs"]) {
      render(<Whole def={productPage} data={going} route={parse("/p/lantern", tab)} />, root);
      expect(root.querySelector(".pbar")).toBeNull();
      expect(root.textContent).not.toContain("2 agents running.");
      expect(text(".productnav a[href$=runs]")).toEqual(["Runs"]);
      expect(root.querySelector(".productnav .dot")).toBeNull();
    }
    expect(text("section.sec#work .sech")).toEqual(["Current work · 2 running"]);
    const here = (data: ReturnType<typeof productPlace>) => {
      render(<productPage.View data={data} route={parse("/p/lantern", "")} again={nothing} />, root);
      return text(".scopeControl button");
    };
    // While runs are going he can stop them; waking is offered when nothing is.
    expect(here(going)).toEqual(["Pause"]);
    const held = productPlace({ work: work({ hold: "halted", hold_since_ms: T0 }) });
    render(<Whole def={productPage} data={held} route={parse("/p/lantern", "?tab=runs")} />, root);
    expect(text("dl.workstrip .wf.loud")).toEqual(["Stoppedby you since 12:00"]);
    expect(here(held)).toEqual(["Start"]);
  });

  it("puts each fact of the old sentence in a figure of its own: starting, the next session, sessions that settled nothing, parked Features, a silent machine, a failed push", () => {
    const not_pushed = { pass: "LOOP-3", commit: "0123456789abcdef0123456789abcdef01234567", branch: "provost-main-line", reason: "remote unpack failed", since_ms: T0 };
    const busy = work({
      running: 1,
      waiting: 1,
      again_at_ms: Date.UTC(2026, 2, 21, 14, 30),
      owed: { ready: 4, his: 2, stopped: 1, idle_sessions: 3, last_end_ms: null },
      parked_features: 2,
      parked: [
        { id: "FEA-9", name: "Invite a reader", href: "/p/lantern/f/FEA-9" },
        { id: "FEA-11", name: "Export", href: "/p/lantern/f/FEA-11" },
      ],
      not_pushed,
      machine: { id: "mac-2", name: "the loft", here: false, state: "not_heard" },
    });
    render(<Whole def={productPage} data={productPlace({ work: busy })} route={parse("/p/lantern", "?tab=runs")} />, root);
    expect(text("dl.workstrip .wf")).toEqual([
      "Running1",
      "Waiting1",
      "Features ready4",
      "Next session14:30",
      "Settled nothingthe last 3 sessions",
      "Parked by the agents2: FEA-9, FEA-11",
      "Need your answer2 Features",
      "Wait on a due date1 Feature",
      "Not on the remoteProvost could not push the branch provost-main-line (remote unpack failed)",
      "Machinethe loft, not heard from",
    ]);
    expect(hrefs("dl.workstrip [data-figure=parked] a")).toEqual(["/p/lantern/f/FEA-9", "/p/lantern/f/FEA-11"]);
    expect([...root.querySelectorAll("dl.workstrip .wf.loud")].map((e) => e.getAttribute("data-figure"))).toEqual(["idle", "notpushed", "machine"]);
    // What he should not have to look for is a dot on the Runs tab, and the Section's fact is loud.
    expect(root.querySelector('.productnav a[href$="tab=runs"] .dot')).toBeNull();
    expect(root.querySelector("section.sec#work .f.loud")).not.toBeNull();
    // The Features tab's fact carries the counts the sentence gave.
    render(<Whole def={productPage} data={productPlace({ work: busy })} route={parse("/p/lantern", "?tab=features")} />, root);
    expect(text(".overviewHead h1")).toEqual(["Features"]);
  });

  it("links a spent budget's figure to the Release whose budget it is", () => {
    const short = { what: "product_cap" as const, release: { id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" } };
    render(<Whole def={productPage} data={productPlace({ work: work({ short }) })} route={parse("/p/lantern", "?tab=runs")} />, root);
    expect(text("dl.workstrip [data-figure=short]")).toEqual(["Pausedbudget of Shelves reached"]);
    expect(hrefs("dl.workstrip a.tobudget")).toEqual(["/p/lantern/r/REL-2#budget"]);
    // His limit for the stretch is lifted on Limits.
    render(<Whole def={productPage} data={productPlace({ work: work({ short: { what: "stretch_limit", release: null } }) })} route={parse("/p/lantern", "?tab=runs")} />, root);
    expect(hrefs("dl.workstrip a.tobudget")).toEqual(["/p/lantern/limits"]);
  });

  it("is said once in the banner, as the mark in the Needs you cell, and on the glance's row", () => {
    const halted = banner({ product: { id: "lantern", name: "Lantern", href: "/p/lantern", paused: false, halted: true, running: 0 } });
    render(<Banner banner={halted} zone="UTC" />, root);
    // Nothing under the Product's name: the mark says it, and leads to where Resume is.
    expect(root.querySelector("#banner .subj .mw")).toBeNull();
    expect(text("#banner .m.need .stopmark")).toEqual(["stopped"]);
    expect(hrefs("#banner .stopmark")).toEqual(["/p/lantern"]);
    render(<Banner banner={banner({ product: { ...halted.product, halted: false, paused: true } })} zone="UTC" />, root);
    expect(text("#banner .m.need .stopmark")).toEqual(["paused"]);

    const data = glance([productsRow({ running: 2 }), productsRow({ id: "quill", name: "Quill", href: "/p/quill", banner: halted })], 0, 2);
    render(<productsPage.View data={data} route={parse("/", "")} again={nothing} />, root);
    expect(text("h1.verdict")).toEqual([]);
    // The row says no sentence of it: how many run is a figure, and the hold is the same mark as the banner's.
    expect(root.querySelector(".strip .state.work")).toBeNull();
    expect([...root.querySelectorAll(".rows > .project")].map((strip) => [text2(strip, ".ql a.running"), text2(strip, ".stopmark")])).toEqual([[[], []], [[], ["stopped"]]]);
  });
});

describe("runs on the pages down the rail", () => {
  const rows = [run(8, { state: "waiting", waiting_for: "room", started_ms: null, in_flight: null }), run(7), ended(5, "finished", { end: { how: "finished", turn: null, note: "Built." } }), ended(3, "turn", { kind: "coordinating", role: null, task: null, end: { how: "turn", turn: "waiting", note: null }, cost_cents: 3 }), run(9, { warning: "not_heard", machine: { id: "mac-2", name: "the loft", here: false } })];

  it("are the first Section of the Product's Runs tab: each row a link to its page, without stop controls", () => {
    render(<productPage.View data={productPlace({ runs: rows })} route={parse("/p/lantern", "")} again={nothing} />, root);
    expect(root.querySelector(".card.runs, .runs.bare")).toBeNull();
    render(<productPage.View data={productPlace({ runs: rows })} route={parse("/p/lantern", "?tab=runs")} again={nothing} />, root);
    expect(text(".overviewHead h1")).toEqual(["Runs"]);
    expect(productPage.first?.(productPlace({ runs: rows }), parse("/p/lantern", "?tab=runs"))).toBe("/p/lantern/run/RUN-8");
    expect(hrefs(".runs.bare td.id a")).toEqual(["/p/lantern/run/RUN-8", "/p/lantern/run/RUN-7", "/p/lantern/run/RUN-5", "/p/lantern/run/RUN-3", "/p/lantern/run/RUN-9"]);
    expect(text(".runs.bare td.st2 .badge")).toEqual(["Waiting", "Running", "Finished", "Finished", "Running"]);
    expect(text(".runs.bare td.update div")).toEqual(["machine is full", "cargo test", "Built.", "its agents were still at work", "machine unreachable since 11:59"]);
    expect(text(".runs.bare td.st2 .amount")).toEqual(["", "", "$0.42", "$0.03", ""]);
    expect(text(".runs.bare td.wh small")).toEqual(["worker · builder", "worker · builder", "worker · builder", "session", "worker · builder · on the loft"]);
    expect(root.querySelector(".runs.bare td button")).toBeNull();
    expect(root.querySelectorAll(".runs.bare tr.loud").length).toBe(1);
  });

  it("filters on exactly the six states and shows reasons instead of stale reports", async () => {
    const stale = { report: "Old update" };
    const mixed = [
      run(1, { ...stale, state: "waiting", waiting_for: "subscription", waiting_limit: "retry at 13:00" }),
      run(2, { ...stale, warning: "stalled", last_heard_ms: T0 - 16 * 60000 }),
      run(3, { ...stale, state: "paused", waiting_for: "product_cap" }),
      ended(4, "turn", { kind: "coordinating", report: "Reviewed the release" }),
      ended(5, "parked", stale),
      ended(6, "crashed", stale),
      ended(7, "said_nothing"),
      ended(8, "halted"),
      run(9, { ...stale, warning: "not_heard", last_heard_ms: null }),
      run(10, { ...stale, state: "paused", waiting_for: "pause" }),
    ];
    render(<RunTable rows={mixed} now={T0} zone="UTC" again={nothing} />, root);
    const states = root.querySelector<HTMLInputElement>('input[aria-label="Filter by State"]')!;
    expect([...states.list!.options].map(option => option.value)).toEqual(["Waiting", "Running", "Paused", "Finished", "Stopped", "Failed"]);
    expect(text("td.update")).toEqual([
      "subscription limit · retry at 13:00", "no update for 16 min", "budget reached", "Reviewed the release",
      "agent parked the Task", "agent crashed", "no result reported", "stopped by you", "machine unreachable", "you paused work",
    ]);
    states.value = "Failed";
    states.dispatchEvent(new Event("input", { bubbles: true }));
    await vi.waitFor(() => expect(text("td.id")).toEqual(["RUN-6", "RUN-7"]));
  });

  it("shows startup delays in the update without inventing a Starting state", () => {
    const row = run(7, { state: "waiting", waiting_for: "spacing", in_flight: null });
    render(<productPage.View data={productPlace({ runs: [row] })} route={parse("/p/lantern", "?tab=runs")} again={nothing} />, root);
    expect(text("td.st2 .badge")).toEqual(["Waiting"]);
    expect(text("td.update")).toEqual(["starting shortly"]);
  });

  it("limits reports to a single update, retaining the complete report on the Run", () => {
    const report = "Updated the sharing rule.\n\nThe complete report " + "with long details ".repeat(60);
    const features = [1, 2, 3, 4].map(n => ({ id: "FEA-" + n, name: "Title " + n, href: "/p/lantern/f/FEA-" + n }));
    const row = run(7, { report, features, task: null });
    render(<productPage.View data={productPlace({ runs: [row] })} route={parse("/p/lantern", "?tab=runs")} again={nothing} />, root);
    expect(text("td.update")).toEqual(["Updated the sharing rule."]);
    expect(hrefs("td.id a")).toContain(row.href);
    expect(text("td.features a")).toEqual(["FEA-1", "+3"]);
    expect(hrefs("td.features a")).toEqual([features[0]!.href, row.href]);
    render(<runPage.View data={runRead({run:row})} route={parse(row.href, "")} again={nothing} />,root);
    expect(root.textContent).toContain("The complete report");
    expect(root.textContent).toContain("FEA-4 Title 4");
  });

  it.each([false, true])("lists conversation Runs on the Product tab with a short work preview (has work %s)", async hasWork => {
    const work = hasWork ? [run(7)] : [];
    const exchange = ended(8, "turn", { kind: "conversation", task: null, role: null, line: 2, href: "/p/lantern/run/RUN-8?v=2" });
    const k = kernel(() => ({ frame: productPlace().frame, runs: [exchange, ...work], more: false }));
    vi.stubGlobal("fetch", k.fetch);
    render(<productPage.View data={productPlace({ runs: work })} route={parse("/p/lantern", "?v=2&tab=runs")} again={nothing} />, root);
    expect(root.textContent).not.toContain("Nothing has run for this Product yet.");
    await vi.waitFor(() => expect(hrefs(".runs.bare td.id a")).toEqual([exchange.href, ...work.map(row => row.href)]));
    expect(k.asked).toEqual(["/api/runs?product=lantern&line=2"]);
    expect(text(".runs.bare td.wh small")[0]).toBe("Provost's turn on your words");
    expect(root.querySelector("button.older")).toBeNull();
  });

  it("opens the whole list by `runs`, a page at a time", async () => {
    const k = kernel((address) => (address.includes("before=RUN-2") ? { frame: productPlace().frame, runs: [ended(1, "finished")], more: false } : { frame: productPlace().frame, runs: [run(7), ended(2, "finished")], more: true }));
    vi.stubGlobal("fetch", k.fetch);
    render(<productPage.View data={productPlace({ runs: [run(7), ...[6,5,4,3,2].map(n=>ended(n,"finished"))] })} route={parse("/p/lantern", "?v=2&tab=runs")} again={nothing} />, root);

    await vi.waitFor(() => expect(text(".runs.bare td.id")).toEqual(["RUN-7", "RUN-2"]));
    expect(k.asked).toEqual(["/api/runs?product=lantern&line=2"]);
    root.querySelector<HTMLButtonElement>("button.older")!.click();
    await vi.waitFor(() => expect(text(".runs.bare td.id")).toEqual(["RUN-7", "RUN-2", "RUN-1"]));
    expect(k.asked[1]).toBe("/api/runs?product=lantern&line=2&before=RUN-2");
    expect(root.querySelector("button.older")).toBeNull();
  });

  it("say on a Feature who is at work on it, read from its open pass, and that no agent is where none is: the count on its Runs tab and the fact of its Runs section", () => {
    vi.stubGlobal("fetch", kernel(() => ({ runs: [], more: false })).fetch);
    const at = (data: ReturnType<typeof featurePlace>, search: string) => render(<Whole def={featurePage} data={data} route={parse("/p/lantern/f/FEA-8", search)} again={nothing} />, root);
    const session = run(7, { kind: "coordinating", role: null, task: null });
    const passes = [
      { id: "LOOP-4", launched_ms: T0 - 3 * 3600000, landed_ms: T0 - 2 * 3600000, tasks_made: 2, tasks_open: 0 },
      { id: "LOOP-9", launched_ms: T0 - 4 * 60000, landed_ms: null, tasks_made: 0, tasks_open: 0 },
    ];
    const working = featurePlace({ thing: feature(8, { status: "building" }), runs: [session], passes });
    // No line floats under the title (item 262): on every tab the bar's Runs tab carries how many are at work.
    for (const search of ["", "?tab=tasks", "?tab=runs"]) {
      at(working, search);
      expect(root.querySelector("p.atwork")).toBeNull();
      expect(text("#navbar [role=tab]")).toEqual(["Feature", "Tasks", "Runs1"]);
    }
    // On the Runs tab, the Runs section says how many and in which pass, as its one short fact: never a sentence.
    // What the run is doing is its own row's to say, under it.
    expect(text("section.sec[data-section=runs] .f")).toEqual(["· 1 at work · loop LOOP-9, since " + timeOf(T0 - 4 * 60000, "UTC")]);
    expect(atWorkFact(working.page, "loop", "UTC")).toBe("1 at work · loop LOOP-9, since " + timeOf(T0 - 4 * 60000, "UTC"));
    expect(atWorkFact(working.page, "loop", "UTC")).not.toContain("running:");
    // A Feature action never stops a session that could span other Features.
    expect(root.querySelector("button.haltmany")).toBeNull();
    const here = (data: ReturnType<typeof featurePlace>) => {
      render(<div id="menu">{featurePage.menu?.(data, parse("/p/lantern/f/FEA-8", ""), { again: nothing, close: nothing })}</div>, root);
      return text("#menu button.haltmany");
    };
    expect(here(featurePlace({ thing: feature(8, { status: "building" }), runs: [session], passes }))).toEqual([]);
    expect(here(featurePlace({ thing: feature(8, { status: "building" }) }))).toEqual([]);
    at(featurePlace({ thing: feature(8, { status: "building" }) }), "?tab=runs");
    expect(text("section.sec[data-section=runs] .f")).toEqual(["· no agent at work now"]);
    expect(text("#navbar [role=tab]")).toEqual(["Feature", "Tasks", "Runs"]);
    // A Feature that is done has none to wait for.
    at(featurePlace(), "?tab=runs");
    expect(text("section.sec[data-section=runs] .f")).toEqual(["· none at work"]);
  });
});

describe("a Feature's passes", () => {
  const pass = (n: number, made: number, open = 0, landed = true) => ({ id: "LOOP-" + n, launched_ms: T0 - (20 - n) * 3600000, landed_ms: landed ? T0 - (20 - n) * 3600000 + 1800000 : null, tasks_made: made, tasks_open: open });

  it("shows the coordinator's response and best result even when the last pass made no Tasks", () => {
    vi.stubGlobal("fetch", kernel(() => ({ runs: [], more: false })).fetch);
    const best: PassProgress = { id: "LOOP-1", at_ms: T0, commit: "a".repeat(40), claimed: false,
      progress: "improved", text: "Sharing took 72 seconds.", remaining: "Save 12 seconds.", approach: "Show recent contacts.", next: "Measure lookup." };
    const latest: PassProgress = { ...best, id: "LOOP-3", progress: "regressed", text: "Sharing took 80 seconds.", approach: "Index names.",
      remaining: "Save 20 seconds.", next: "Measure rendering.", commit: "b".repeat(40) };
    const data = featurePlace({
      progress: { latest, best, stage: "investigate", action: "Trace the slowdown.", reason: "Two passes without improvement.",
        investigated: true, recovered: false, stalled_passes: 2, last_improved_ms: T0, attempts: 3, landed: 3,
        elapsed_ms: 180000, cost_cents: null, decisions: 1 },
      passes: [{ ...pass(1, 7), progress: best }, pass(2, 1), { ...pass(3, 0), progress: latest }],
    });
    data.frame.now_ms = T0 + 3_720_000;
    const draw = (tab: string) => render(<featurePage.View data={data} route={parse("/p/lantern/f/FEA-8", tab)} again={nothing} />, root);
    draw("");
    const report = text("[data-section=progress]")[0]!;
    for (const value of ["Investigation needed", best.text, latest.remaining, latest.next, "Trace the slowdown.", "3 min", "1h 2m ago", "Unknown"]) expect(report).toContain(value);
    expect(root.querySelector("[data-section=progress] code")?.getAttribute("title")).toBe(best.commit);
    expect(report).not.toContain("$0.00");
    draw("?tab=runs");
    expect(text("#attempts")[0]).not.toContain("converged");
    expect(text("#attempts details")[1]).toContain("Index names.");
    Object.assign(data.page.progress!, { stage: "done", recovered: true, cost_cents: 123 });
    draw("");
    expect(text("[data-section=progress]")[0]).toContain("Done after investigation");
    expect(text("[data-section=progress]")[0]).toContain("$1.23");
    expect(text("[data-section=progress]")[0]).not.toContain(latest.next);
  });

  it("reports recovery among investigated Features only", () => {
    const data = productPlace({ recovery: { investigated: 3, recovered: 2, rate: 2 / 3 } });
    render(<productPage.View data={data} route={parse("/p/lantern", "?tab=features")} again={nothing} />, root);
    expect(root.textContent).toContain("Recovered · 2 of 3 investigated Features (67%)");
  });

  it("say whether it keeps making Tasks or converges to zero, in his words", () => {
    expect(convergenceWords([], 0)).toBe("No pass has landed yet.");
    expect(convergenceWords([pass(1, 0, 0, false)], 0)).toBe("No pass has landed yet.");
    expect(convergenceWords([pass(1, 2, 2)], 2)).toBe("One pass has landed: it made 2 Tasks. 2 Tasks are still open.");
    expect(convergenceWords([pass(1, 0)], 0)).toBe("One pass has landed, and it made no Task.");
    expect(convergenceWords([pass(1, 5), pass(2, 2, 1)], 1)).toBe("Converging: the last pass made 2, down from 5. 1 Task is still open.");
    expect(convergenceWords([pass(1, 5), pass(2, 2), pass(3, 0)], 0)).toBe("Converged to zero: the last pass made no Task.");
    expect(convergenceWords([pass(1, 2), pass(2, 2, 2)], 2)).toBe("Not converging: the last two passes each made 2. 2 Tasks are still open.");
    expect(convergenceWords([pass(1, 2), pass(2, 3, 3)], 4)).toBe("Growing: the last pass made 3, up from 2. 4 Tasks are still open.");
    // Passes that land, make no Task and leave as many open as the pass before left: not converged, whatever they made.
    const held = (n: number, made: number, left: number | null) => ({ ...pass(n, made), tasks_left: left });
    expect(convergenceWords([held(1, 1, 1), held(2, 0, 1)], 1)).toBe("Not converging: the last two passes left 1, then 1 open. 1 Task is still open.");
    expect(convergenceWords([held(1, 3, 3), held(2, 0, 1)], 1)).toBe("Converged to zero: the last pass made no Task. 1 Task is still open.");
    expect(convergenceWords([held(1, 1, null), held(2, 0, 1)], 1)).toBe("Converged to zero: the last pass made no Task. 1 Task is still open.");
    // A pass that never landed is left out of the count.
    expect(convergenceWords([pass(1, 5), pass(2, 9, 0, false), pass(3, 2)], 0)).toBe("Converging: the last pass made 2, down from 5.");
  });

  it("links the rolling counts to the Feature history and separates interruptions from zero remaining", async () => {
    vi.stubGlobal("fetch", kernel(() => ({ runs: [], more: false })).fetch);
    const attempts = { day: 2, week: 3, month: 7 };
    const data = featurePlace({
      thing: feature(8, { attempts, href: "/p/lantern/f/FEA-8?v=3" }),
      passes: [
        { ...pass(5, 0, 0, false), run: "RUN-8", result: "interrupted", tasks_left: null },
        { ...pass(6, 0), run: "RUN-9", run_href: "/p/lantern/run/RUN-9?v=3", result: "landed", tasks_left: 0,
          review: { counts: attempts, judgment: "change", text: "Isolate the slow check.", ask: null, tasks_open: 2 } },
      ],
    });
    render(<featurePage.View data={data} route={parse("/p/lantern/f/FEA-8", "?v=3&tab=runs")} again={nothing} />, root);
    const link = root.querySelector('a[href$="#attempts"]');
    expect(link?.getAttribute("href")).toBe("/p/lantern/f/FEA-8?v=3&tab=runs#attempts");
    expect(link?.textContent).toContain("2 in 24h · 3 in 7d · 7 in 30d");
    expect(text('td[data-name="Tasks remaining"]')).toEqual(["—", "0"]);
    expect(text('td[data-name="Result"]')[0]).toBe("interrupted");
    expect(root.querySelector("#attempts details")?.textContent).toContain("Isolate the slow check.");
    expect(root.querySelector("#attempts table a")?.getAttribute("href")).toBe("/p/lantern/run/RUN-9?v=3");
  });

  it("are a Section on the Feature's Runs tab: each pass with the Tasks it made; and on its Tasks tab each Task is tagged with the pass that made it", async () => {
    vi.stubGlobal("fetch", kernel(() => ({ runs: [], more: false })).fetch);
    const tasks = [
      task(6, { name: "Comments under a shared book", loop: null }),
      task(7, { name: "The comment box has no label", loop: "LOOP-4", state: "finished", result: "labelled" }),
      task(8, { name: "A rule: comments are plain text", loop: "LOOP-4", state: "ready", open: true, result: null, landed_ms: null }),
    ];
    const passes = [pass(4, 2, 1), pass(7, 0, 0, false), pass(9, 0)];
    const data = featurePlace({ thing: feature(8, { status: "building", tasks_open: 1, tasks_total: 3 }), tasks, passes });
    // Runs appears before Passes, which shows the direction.
    window.localStorage.clear();
    render(<featurePage.View data={data} route={parse("/p/lantern/f/FEA-8", "?tab=runs")} again={nothing} />, root);
    expect(text("section.sec[data-section=passes] .f")).toEqual(["· converged: 2, 0"]);
    expect(passesFact([])).toBe("none yet");
    expect(passesFact([pass(1, 0, 0, false)])).toBe("none has landed");
    expect(passesFact([pass(1, 5), pass(2, 3), pass(3, 1)])).toBe("converging: 5, 3, 1");
    expect(passesFact([pass(1, 2), pass(2, 3)])).toBe("growing: 2, 3");

    await vi.waitFor(() => expect(text("section.sec[data-section=passes] p.converge")).toEqual(["Converged to zero: the last pass made no Task. 1 Task is still open."]));
    expect(text("table.passes thead th")).toEqual(["Attempt", "Run", "Started", "Result", "Tasks remaining", "Tasks it made", "Of those, still open"]);
    expect([...root.querySelectorAll("table.passes tbody tr")].map((row) => [...row.querySelectorAll("td")].map((cell) => cell.textContent))).toEqual([
      ["LOOP-4", "—", stampOf(passes[0]!.launched_ms, "UTC"), "landed · " + stampOf(passes[0]!.landed_ms!, "UTC"), "—", "2", "1"],
      ["LOOP-7", "—", stampOf(passes[1]!.launched_ms, "UTC"), "unlanded", "—", "0", "0"],
      ["LOOP-9", "—", stampOf(passes[2]!.launched_ms, "UTC"), "landed · " + stampOf(passes[2]!.landed_ms!, "UTC"), "—", "0", "0"],
    ]);
    // The Tasks: open first, each with the pass that made it; one he made has none.
    render(<featurePage.View data={data} route={parse("/p/lantern/f/FEA-8", "?tab=tasks")} again={nothing} />, root);
    expect(root.querySelector("table.passes")).toBeNull();
    expect(text("section.sec[data-section=tasks] .secw")).toEqual(["Tasks · 1 open, 2 finished or dropped"]);
    expect(text("p.doneonly")).toEqual(["It is done only when none is open."]);
    expect([...root.querySelectorAll("table.tasks tbody tr")].map((row) => [...row.querySelectorAll("td")].slice(0, 5).map((cell) => cell.textContent))).toEqual([
      ["TSK-8", "open", "A rule: comments are plain text", "LOOP-4", ""],
      ["TSK-6", "finished", "Comments under a shared book", "", "Built."],
      ["TSK-7", "finished", "The comment box has no label", "LOOP-4", "labelled"],
    ]);
    expect(root.textContent).not.toMatch(/finding/i);
  });
});

describe("what DEV serves", () => {
  it("is put into words", () => {
    expect(devWords({ ...DEV, same_as_main: false, claimed: true }, "UTC")).toBe("999999999, not what main holds now · since 03-21 11:30 ~ claimed, not yet seen");
    expect(devWords({ ...DEV, same_as_main: null }, "UTC")).toBe("999999999 · since 03-21 11:30");
  });
});

describe("a Task's page", () => {
  const at = parse("/p/lantern/t/TSK-6", "");

  it("is a note: its text, the Features it holds, the pass that made it, how it stands and how it closed; no runs and nothing to press for it", () => {
    render(<taskPage.View data={taskPlace()} route={at} again={nothing} />, root);
    expect(text(".hd .kind")).toEqual(["Task · of FEA-8 and FEA-10"]);
    expect(text(".hd .one")).toEqual(["Finished · made in loop " + banner().pace.last!.id + ", which landed " + stampOf(banner().pace.last!.landed_ms, "UTC")]);
    expect(root.querySelector(".pbar")).toBeNull();
    expect(text("section.sec[data-section=owed] .sech .t")).toEqual(["What is owed"]);
    expect(text("section.sec[data-section=owed] .f")).toEqual(["· finished"]);
    expect(text(".result")).toEqual(["How it was finished: Built."]);
    expect(root.querySelector(".card.runs")).toBeNull();
    expect(root.querySelector(".card.tech")).toBeNull();
    expect(root.querySelector("button.haltmany")).toBeNull();
    expect(root.querySelector("button.ready")).toBeNull();
    // Nothing is pressed for a Task in the Menu either: no halt, and nothing that starts it.
    render(<div id="menu">{taskPage.menu?.(taskPlace(), at, { again: nothing, close: nothing })}</div>, root);
    expect(root.querySelector("#menu button.haltmany, #menu button.ready, #menu button.pause")).toBeNull();
    render(<taskPage.View data={taskPlace()} route={at} again={nothing} />, root);
    expect(root.textContent).not.toMatch(/finding/i);
    // Open, it says what it holds; made by him, it says it was made in no pass.
    render(<taskPage.View data={taskPlace({ thing: { ...task(6, { state: "ready", open: true, loop: null, result: null, landed_ms: null }), text: "The box has no label." }, loop: null })} route={at} again={nothing} />, root);
    expect(text(".hd .one")).toEqual(["Open · made outside a loop: by you, by Provost on your words, or before agents worked Features"]);
    // What an open Task holds is said on hover over the Features it is of.
    expect(root.querySelector(".hd .kind .in-of")!.getAttribute("title")).toBe("It holds \u201cdone\u201d on FEA-8, FEA-10, until it is finished or dropped with a reason.");
    // One of Provost's own jobs is not a note on a Feature.
    render(<taskPage.View data={taskPlace({ thing: { ...task(6, { state: "running", role: "land", loop: null, result: null, landed_ms: null }), text: null }, features: [], loop: null })} route={at} again={nothing} />, root);
    expect(text(".hd .one")).toEqual(["Running · one of Provost\u2019s own jobs, not a note on a Feature"]);
  });
});

describe("a run's page", () => {
  const at = parse("/p/lantern/run/RUN-7", "");
  const PACKAGE = 'section.sec[data-section="package"]';
  const COMMANDS = 'section.sec[data-section="commands"]';
  afterEach(() => window.localStorage.clear());

  it("reads `run` for its address", async () => {
    const k = kernel(() => runRead());
    vi.stubGlobal("fetch", k.fetch);
    await runPage.read(at);
    expect(k.asked).toEqual(["/api/run?product=lantern&run=RUN-7"]);
  });

  it("draws the head on every tab, and under it three tabs: the row's facts with the commits, the checks and DEV; the agent package with what it was made of; the events oldest first", () => {
    const data = runRead({
      events: [event(1, { kind: "start", tool: null, text: "started", seconds: null, ok: null }), event(2, { text: "cargo test", seconds: 31, ok: false }), event(3, { kind: "provost", tool: "loop start", text: "loop start --tasks TSK-8", seconds: 0 }), event(4, { kind: "result", tool: null, text: "line one\nline two", seconds: null, ok: null, cut: true })],
      events_total: 4,
      commits: [commit(1)],
      checks: [check(8)],
      dev: DEV,
    });
    render(<Whole def={runPage} data={data} route={at} again={nothing} />, root);
    expect(text(".hd .kind")).toEqual(["worker · builder"]);
    expect(text(".hd h1")).toEqual(["Invitations: the reader's name on the link"]);
    expect(text(".hd .state")).toEqual(["Running · 4 min · cargo test"]);
    expect(root.querySelectorAll(".hd-r button.stopRun").length).toBe(1);
    // No "back" link in the head: the breadcrumb goes back.
    expect(root.querySelector(".hd a.back")).toBeNull();
    // Three tabs, as links: Run is the first and has no `?tab=`.
    expect(text("#navbar .tabs [role=tab]")).toEqual(["Run", "Package", "Commands"]);
    expect(hrefs("#navbar .tabs [role=tab]")).toEqual(["/p/lantern/run/RUN-7", "/p/lantern/run/RUN-7?tab=package", "/p/lantern/run/RUN-7?tab=commands"]);
    expect(text('#navbar .tabs [aria-selected="true"]')).toEqual(["Run"]);
    const facts = text("dl.runfacts dd");
    expect(facts[1]).toBe("made 03-21 11:55 · started 03-21 11:56 · last heard 03-21 11:59");
    expect(facts[2]).toBe("none counted yet · paid by your sign-in");
    expect(facts[3]).toBe("this machine · line 1");
    expect(facts[4]).toBe("0b1e6f6e-7a0c-4f3e-9d53-1c2a4a6f0e11");

    // The Run tab: its facts, what it committed, what the checks said, what DEV serves; nothing of the other two.
    expect([...root.querySelectorAll("section.sec")].map((part) => part.getAttribute("data-section"))).toEqual(["run", "committed", "checks", "dev"]);
    expect(text("section.sec .sech .t")).toEqual(["The run", "What it committed", "What the checks said", "What DEV serves"]);
    expect(text("section.sec .sech .f")).toEqual(["· started 11:56", "· 1 commit", "· 1 passed", "· commit 999999999"]);
    expect(text("#committed table.commits tr")).toEqual(["111111111Commit 1pushed to provost/line-1 · 03-21 11:582 files, +14 −3open"]);
    expect(text("#checks li")).toEqual(["CHK-8fullThe full check: passedby checker · 03-19 10:00 · 14 min"]);
    expect(text("#dev p")).toEqual(["999999999, the same as main · since 03-21 11:30"]);

    // The Package tab: the agent package alone, under the same head with its Halt.
    const head = text(".hd");
    render(<Whole def={runPage} data={data} route={parse("/p/lantern/run/RUN-7", "?tab=package")} again={nothing} />, root);
    expect(text('#navbar .tabs [aria-selected="true"]')).toEqual(["Package"]);
    expect(text(".hd")).toEqual(head);
    expect(root.querySelectorAll(".hd-r button.stopRun").length).toBe(1);
    expect(root.querySelector("dl.runfacts")).toBeNull();
    expect([...root.querySelectorAll("section.sec")].map((part) => part.getAttribute("data-section"))).toEqual(["package"]);
    expect(text(PACKAGE + " .sech")).toEqual(["Its agent package · told 11:56"]);
    expect(text(PACKAGE + " ul.madeof li")).toEqual(["Sent 03-21 11:56 · 2140 bytes · the Task TSK-8 · nothing about DEV", "features/FEA-9/spec.md revision 3 · whole · 1200 bytes", "spec.md revision 2 · named only · 800 bytes"]);
    expect(root.querySelector(PACKAGE + " pre.told")?.textContent).toBe("# Your Task: TSK-8\n\nPut the reader's name on the link.");

    // The Commands tab: what it ran alone, under the same head with its Halt.
    render(<Whole def={runPage} data={data} route={parse("/p/lantern/run/RUN-7", "?tab=commands")} again={nothing} />, root);
    expect(text('#navbar .tabs [aria-selected="true"]')).toEqual(["Commands"]);
    expect(text(".hd")).toEqual(head);
    expect(root.querySelectorAll(".hd-r button.stopRun").length).toBe(1);
    expect([...root.querySelectorAll("section.sec")].map((part) => part.getAttribute("data-section"))).toEqual(["commands"]);
    // One live list: a header line with no fold, saying how many events and that it is live.
    expect(text(COMMANDS + " .sech")).toEqual(["What it ran · 4 events · live"]);
    expect(root.querySelector(COMMANDS + " button.secw")).toBeNull();
    const rows = [...root.querySelectorAll(COMMANDS + " table.evts tr")];
    expect(rows.map((row) => clean(row.querySelector("td.k")?.textContent))).toEqual(["start", "Bash", "loop start", "result"]);
    expect(rows.map((row) => clean(row.querySelector("td.s")?.textContent))).toEqual(["", "31 s", "0 s", ""]);
    expect(rows.map((row) => clean(row.querySelector("td.r")?.textContent))).toEqual(["", "failed", "passed", ""]);
    expect(rows.map((row) => row.className)).toEqual(["", "", "pv", ""]);
    expect(root.querySelector(COMMANDS + " details")).toBeNull();
    expect(rows.at(-1)?.querySelector("pre")?.textContent).toBe("line one\nline two (cut: it was longer)");
  });

  it("opens the tab an address asks for; an unknown one opens the first; an old address ending in #told or #ran opens the tab that part became", () => {
    const on = (address: string, hash: string) => runTab(address, hash);
    expect(on("/p/lantern/run/RUN-7", "")).toBe("run");
    expect(on("/p/lantern/run/RUN-7?tab=package", "")).toBe("package");
    expect(on("/p/lantern/run/RUN-7?v=2&tab=commands", "")).toBe("commands");
    expect(on("/p/lantern/run/RUN-7?tab=nothing", "")).toBe("run");
    expect(on("/p/lantern/run/RUN-7", "#told")).toBe("package");
    expect(on("/p/lantern/run/RUN-7", "#ran")).toBe("commands");
    // The parts that stayed on the first tab open there, and the page goes to them as before.
    expect(["#committed", "#checks", "#dev"].map((hash) => on("/p/lantern/run/RUN-7", hash))).toEqual(["run", "run", "run"]);
    // A `?tab=` in the address is what he asked for, whatever stands after "#".
    expect(on("/p/lantern/run/RUN-7?tab=run", "#ran")).toBe("run");
    expect(on("/p/lantern/run/RUN-7?tab=package", "#ran")).toBe("package");
    // The line in view is kept on each tab's link.
    render(<Whole def={runPage} data={runRead()} route={parse("/p/lantern/run/RUN-7", "?v=2&tab=commands")} again={nothing} />, root);
    expect(hrefs("#navbar .tabs [role=tab]")).toEqual(["/p/lantern/run/RUN-7?v=2", "/p/lantern/run/RUN-7?v=2&tab=package", "/p/lantern/run/RUN-7?v=2&tab=commands"]);
  });

  it("shows an agent package as what it transfers: situational awareness, your intent, the current body of work, then the tools", () => {
    const laid = "# Your Feature: FEA-9 Follow a shared shelf\n\n## Situational awareness\n\nA person is building Lantern.\n\n### Where it sits\n\n- Its Outcome: OUT-2 Sharing.\n\n## His intent\n\n- (STD-1) at the Product: Never ship a red button.\n\n## The current body of work\n\n### Its open Tasks: 1\n\n- TSK-8 Put the reader's name on the link.\n\n## The tools you answer with\n\n- `provost task finish --task <id>`\n";
    render(<Whole def={runPage} data={runRead({ package: agentPackage({ text: laid }) })} route={parse("/p/lantern/run/RUN-7", "?tab=package")} again={nothing} />, root);
    expect(text(PACKAGE + " .sech .t")).toEqual(["Its agent package"]);
    expect(text(PACKAGE + " .pkpart h4")).toEqual(["Situational awareness", "Your intent", "The current body of work", "The tools it answers with"]);
    const pieces = [...root.querySelectorAll(PACKAGE + " .pkpart pre.told")].map((piece) => piece.textContent);
    expect(pieces[0]).toBe("# Your Feature: FEA-9 Follow a shared shelf");
    expect(pieces[1]).toBe("A person is building Lantern.\n\n### Where it sits\n\n- Its Outcome: OUT-2 Sharing.");
    expect(pieces[2]).toBe("- (STD-1) at the Product: Never ship a red button.");
    expect(pieces[3]).toBe("### Its open Tasks: 1\n\n- TSK-8 Put the reader's name on the link.");
    expect(pieces[4]).toBe("- `provost task finish --task <id>`");
    // A part the package does not have is not drawn; a head out of its order is text of the part it is in.
    expect(packageParts("# Planning\n\n## Situational awareness\n\nOriented.\n\n## The tools you answer with\n\n## His intent\n\nNot a head here.").map((piece) => piece.name)).toEqual([null, "Situational awareness", "The tools it answers with"]);
    // One kept before it was laid out so is one piece, whole.
    expect(packageParts("# Your Task: TSK-8\n\n## What is to be done\n\nPut the name on the link.")).toEqual([{ name: null, text: "# Your Task: TSK-8\n\n## What is to be done\n\nPut the name on the link." }]);
  });

  it("says what there is not: no agent package before a start, no events, no commit, no check, nothing of DEV", () => {
    const waiting = run(8, { state: "waiting", waiting_for: "room", started_ms: null, in_flight: null });
    const none = runRead({ run: waiting, package: null, events: [], events_total: 0 });
    render(<Whole def={runPage} data={none} route={parse("/p/lantern/run/RUN-8", "")} again={nothing} />, root);
    expect(text("section.sec .secb p.fine")).toEqual(["It committed nothing.", "No check has run on it yet.", "Nothing is known of DEV yet."]);
    render(<Whole def={runPage} data={none} route={parse("/p/lantern/run/RUN-8", "?tab=package")} again={nothing} />, root);
    expect(text("section.sec .secb p.fine")).toEqual(["It has not started, so it has been handed nothing yet."]);
    render(<Whole def={runPage} data={none} route={parse("/p/lantern/run/RUN-8", "?tab=commands")} again={nothing} />, root);
    expect(text("section.sec .secb p.fine")).toEqual(["Nothing has come from it yet."]);
  });

  it("shows the saved exchange first, and an older read cannot erase a reply", () => {
    const route = parse("/p/lantern/run/RUN-7", "");
    const turn = { run: "RUN-7", href: route.address };
    const kind = { kind: "conversation" as const, task: null, role: null };
    const message = say(3, { text: "Why is this repeating?", focus: "Repeated work", turn: { ...turn, state: "working" } });
    const waiting = runRead({ run: run(7, kind), conversation: message });
    const drawRun = (data: typeof waiting) => render(<Whole def={runPage} data={data} route={route} again={nothing} />, root);
    drawRun(waiting);
    expect(text(".runExchange p")).toEqual([message.text, "Waiting for the Provost Agent to reply…"]);
    const notice = reply(1, { by: "program", text: "The first attempt stopped." });
    const answer = reply(2, { text: "The same <check> ran twice.\nThe second attempt passed.", will: "I’ll leave the work running." });
    const done = runRead({
      frame: { ...waiting.frame, change: 151 },
      run: ended(7, "turn", kind),
      conversation: { ...message, turn: { ...turn, state: "answered" }, replies: [notice, answer] },
    });
    drawRun(done);
    drawRun({ ...waiting });
    expect(text(".hd .kind")).toEqual(["Provost Agent"]);
    expect(text(".hd h1")[0]).toContain("About Repeated work");
    expect(root.querySelector("section.sec")?.getAttribute("data-section")).toBe("conversation");
    expect(text(".runExchange b")).toEqual(["You", "Provost Agent"]);
    expect(text(".runExchange p")).toEqual([message.text, clean(answer.text), answer.will]);
    expect(root.querySelector(".runExchange check")).toBeNull();
    expect(root.querySelector("#committed, #checks, #dev")).toBeNull();
    expect(root.querySelector("dl.runfacts")).not.toBeNull();
  });

  it("distinguishes a program notice from a recorded Agent answer", () => {
    const message = say(1, { replies: [reply(1, { by: "program", text: "The attempt stopped." })] });
    const data = runRead({ run: ended(7, "turn", { kind: "conversation", task: null, role: null }), conversation: message });
    render(<Whole def={runPage} data={data} route={parse("/p/lantern/run/RUN-7", "")} again={nothing} />, root);
    expect(text(".runExchange p")).toEqual([message.text, "The attempt stopped.", "This Run ended without an Agent reply."]);
  });

  it("says how a coordinating turn was woken and what an ended run's note was", () => {
    const turn = ended(3, "turn", { kind: "coordinating", role: null, task: null, woke: "run_ended", end: { how: "turn", turn: "nothing_ready", note: "All Tasks are finished." }, cost_cents: 3 });
    render(<Whole def={runPage} data={runRead({ run: turn })} route={parse("/p/lantern/run/RUN-3", "")} again={nothing} />, root);
    expect(text(".hd h1")).toEqual(["A session of Lantern"]);
    expect(text(".hd .state")).toEqual(["Finished · nothing was ready"]);
    expect(text("dl.runfacts dt")).toEqual(["Features", "When", "Cost", "Where", "What woke it", "Its note", "Session"]);
    expect(text("dl.runfacts dd")[4]).toBe("a run ended");
    expect(text("dl.runfacts dd")[5]).toBe("All Tasks are finished.");
    expect(text("dl.runfacts dd")[2]).toBe("$0.03 · paid by your sign-in");
    expect(root.querySelectorAll("button.stopRun").length).toBe(0);
    expect(root.querySelector(".hd a.back")).toBeNull();
    // An ended run's events are not said to be live.
    render(<Whole def={runPage} data={runRead({ run: turn })} route={parse("/p/lantern/run/RUN-3", "?tab=commands")} again={nothing} />, root);
    expect(root.querySelector(COMMANDS)).not.toBeNull();
    expect(root.querySelector(COMMANDS + " .lv")).toBeNull();
  });

  it("opens a commit's diff by `commit=` and draws it as the text it is; a second press closes it", async () => {
    const hash = commit(1).commit;
    const k = kernel(() => runRead({ diff: { commit: hash, text: "diff --git a/x b/x\n-old\n+new\n", cut: true } }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Whole def={runPage} data={runRead({ commits: [commit(1)] })} route={at} again={nothing} />, root);
    root.querySelector<HTMLButtonElement>("button.diffb")!.click();
    await vi.waitFor(() => expect(root.querySelector("pre.diff")?.textContent).toBe("diff --git a/x b/x\n-old\n+new\n"));
    expect(k.asked).toEqual(["/api/run?product=lantern&run=RUN-7&commit=" + hash + "&limit=1"]);
    expect(clean(root.querySelector("#committed")?.textContent)).toContain("it was cut at 200,000 characters");
    root.querySelector<HTMLButtonElement>("button.diffb")!.click();
    await vi.waitFor(() => expect(root.querySelector("pre.diff")).toBeNull());
  });
});

describe("the new addresses", () => {
  it("are known to the router, each drawn by its own file", () => {
    const run7 = parse("/p/lantern/run/RUN-7", "?v=2");
    expect([run7.name, run7.product, run7.thing, run7.line]).toEqual(["run", "lantern", "RUN-7", 2]);
    const terminal = parse("/p/lantern/terminal/RUN-10", "");
    expect([terminal.name, terminal.product, terminal.thing]).toEqual(["notfound", "lantern", null]);
    expect(parse("/p/lantern/leaving", "").name).toBe("leaving");
    expect(parse("/p/lantern/limits", "").name).toBe("limits");
    expect([parse("/machines", "").name, parse("/machines", "").product]).toEqual(["machines", null]);
    expect(parse("/terminals", "").name).toBe("notfound");
    expect(parse("/p/lantern/run/TSK-7", "").name).toBe("notfound");
    expect(parse("/p/lantern/run", "").name).toBe("notfound");
    expect(["run", "leaving", "limits", "machines"].map((name) => pageFile(name as never))).toEqual(["Run", "Leaving", "Limits", "Machines"]);
    // Leaving and the limits hang from the Product as the measures do; a run's page carries its own path.
    expect([hangs("leaving"), hangs("limits"), hangs("run"), hangs("machines")]).toEqual([true, true, false, false]);
  });
});
