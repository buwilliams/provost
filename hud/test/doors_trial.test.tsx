// What the readers of the runbook and a trial with real agents showed on the pages, each held here: Resume and
// Wake are one press, with no confirm; a stand-in agent is said on every page in one quiet line and its costs are
// marked; "Attach a remote" goes to the ask itself; a parked Feature is set building again at one press; Limits
// gives no run a sum of its own; and the words that were wrong. Everything is made up.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { sectionsOpenHere } from "./open_support";
import { minutes, standardWords } from "../src/format";
import { TopBar } from "../src/frame/TopBar";
import { page as leavingPage, verdictWords } from "../src/pages/Leaving";
import { page as limitsPage } from "../src/pages/Limits";
import { page as productsPage } from "../src/pages/Products";
import { page as featurePage } from "../src/pages/Feature";
import { page as taskPage } from "../src/pages/Task";
import { Bars } from "../src/parts/charts";
import { costWords } from "../src/parts/runs";
import { Say } from "../src/parts/says";
import { WorkButtons } from "../src/parts/work";
import { parse } from "../src/router";
import { LANTERN, PRODUCTS, banner, frame, glance, productsRow, velocity } from "./frame_made_up";
import { leavingRead } from "./leaving_made_up";
import { feature, featurePlace, task, taskPlace } from "./pages_made_up";
import { ended, run, work } from "./runs_made_up";
import { kernelOf, reply, say, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const button = (label: string) => [...root.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label);
const tick = () => new Promise((done) => setTimeout(done, 0));
const sent = (calls: Called[]) => calls.map((call) => [call.path, call.body]);

describe("Resume", () => {
  it("is one press, with no confirm, with a cap or a limit set or with none", async () => {
    const calls = kernelOf({ "POST /api/resume": () => ({ change: 9 }) });
    const again = vi.fn();
    render(<WorkButtons product="lantern" work={work({ hold: "halted", hold_from_start: true })} again={again} />, root);
    button("Resume")!.click();
    await until("the page is read again", () => again.mock.calls.length === 1);
    expect(sent(calls)).toEqual([["/api/resume", { product: "lantern" }]]);
    expect(root.querySelector("[role=alertdialog]")).toBeNull();

    // With nothing held there is nothing for him to press to start the work: it goes on by itself.
    render(null, root);
    render(<WorkButtons product="lantern" work={work({ owed: { ready: 2, his: 0, stopped: 0, idle_sessions: 0, last_end_ms: null } })} again={again} />, root);
    expect(text("button")).toEqual(["Pause"]);
  });

  it("a Resume that Provost's reply offers is sent at the press, and nothing is read first", async () => {
    const offer = { label: "Resume the work", command: "resume", input: { product: "lantern" }, spends: true };
    const halted = say(1, { replies: [reply(1, { text: "Provost's turn could not be started: the work is halted.", offers: [offer] })] });
    const calls = kernelOf({});
    const press = vi.fn(async () => {});
    const acts = { takeBack: () => Promise.reject(new Error("not here")), press };
    render(<Say say={halted} zone="UTC" inAsk={false} acts={acts} />, root);
    button("Resume the work")!.click();
    await until("the offer is sent", () => press.mock.calls.length === 1);
    expect(press.mock.calls[0]).toEqual([offer]);
    expect(calls).toEqual([]);
    await until("it says so", () => text(".placed").includes("Done at your word: Resume the work"));
  });

  it("is offered only where he holds the work", () => {
    render(<WorkButtons product="lantern" work={work({ nothing_left: true })} again={() => {}} />, root);
    expect(text("button")).toEqual(["Pause"]);
    render(null, root);
    render(<WorkButtons product="lantern" work={work({ nothing_left: true, hold: "halted" })} again={() => {}} />, root);
    expect(text("button")).toEqual(["Resume"]);
  });
});

describe("a stand-in agent", () => {
  it("is said in the frame in one quiet line, and not where the real agent plays", () => {
    render(<TopBar frame={frame([PRODUCTS, LANTERN], { stand_in: true })} live />, root);
    expect(text("#where .standin")).toEqual(["A stand-in agent is playing"]);
    expect(root.querySelector("#where .standin")!.getAttribute("role")).toBe("status");
    render(null, root);
    render(<TopBar frame={frame([PRODUCTS, LANTERN])} live />, root);
    expect(root.querySelector("#where .standin")).toBeNull();
  });

  it("has the cost of each run it worked marked made up, and no other run's", () => {
    expect(costWords(ended(3, "finished", { cost_cents: 12, model: "stand-in" }))).toBe("$0.12 (made up)");
    expect(costWords(ended(3, "finished", { cost_cents: 12, model: "a-made-up-model" }))).toBe("$0.12");
    // No run is given a sum of its own: one that has said no cost yet says nothing.
    expect(costWords(run(4, { cost_cents: null, model: "stand-in" }))).toBe("");
  });
});

describe("words that were wrong", () => {
  it("writes a loop of under a minute in seconds", () => {
    expect([minutes(0.5), minutes(0.99), minutes(0.02), minutes(1), minutes(54.6), minutes(0)]).toEqual(["30 sec", "59 sec", "1 sec", "1 min", "55 min", "0 sec"]);
  });

  it("says the standard with its unit beside a Pace that may read in seconds", () => {
    expect(standardWords(60)).toBe("standard 60 min");
    const b = banner();
    b.pace.last = { ...b.pace.last!, minutes: 0 };
    render(<productsPage.View data={glance([productsRow({ banner: b })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".strip .mv")[1]).toBe("0 sec");
    expect(text(".strip .mw")).toContain("standard 60 min");
  });

  it("keeps the standard's label inside the chart when the loops are far under the standard", () => {
    const loops = banner().pace.loops.map((loop) => ({ ...loop, minutes: 0.5 }));
    render(<Bars loops={loops} standard={60} />, root);
    const line = Number(root.querySelector("svg line")!.getAttribute("y1"));
    expect(line).toBeLessThan(6);
    // 11px type: a baseline under 10 is cut off by the svg's top edge.
    expect(Number(root.querySelector("svg text")!.getAttribute("y"))).toBeGreaterThanOrEqual(10);
    // With a loop over the standard the label sits at the line, as it did.
    render(null, root);
    render(<Bars loops={loops.map((loop) => ({ ...loop, minutes: 120 }))} standard={60} />, root);
    const lower = Number(root.querySelector("svg line")!.getAttribute("y1"));
    expect(Number(root.querySelector("svg text")!.getAttribute("y"))).toBe(lower + 4);
  });

  it("does not say work goes on while he has it paused", () => {
    const paused = work({ hold: "paused", running: 1 });
    for (const verdict of ["runs_within_limits", "runs_without_limit"] as const) {
      expect(verdictWords({ verdict, work: paused, stops: [] }, "UTC")).toBe("Safe to leave. Paused by you: what runs on another machine finishes, and nothing new starts until you press Resume.");
    }
    render(<leavingPage.View data={leavingRead({ verdict: "runs_without_limit", work: paused })} route={parse("/p/lantern/leaving", "")} again={() => {}} />, root);
    expect(root.querySelector("h1.verdict")!.className).toBe("verdict paused");
    // Not paused, the four sentences stand as they were.
    expect(verdictWords({ verdict: "runs_without_limit", work: work({ running: 1 }), stops: [] }, "UTC")).toBe("No limit is set. The work goes on, and nothing stops the spending.");
  });

  it("shows a Pace that is there though Velocity has no figure yet", () => {
    const b = banner({ velocity: velocity({ value: null, standing: "none", approx: false }) });
    render(<productsPage.View data={glance([productsRow({ banner: b })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(text(".strip .mh").slice(0, 3)).toEqual(["Velocity", "Pace", "Estimate for completion"]);
    expect(text(".strip .mv").slice(0, 2)).toEqual(["no figures yet", "55 min"]);
    expect(root.querySelector(".strip .wide")).toBeNull();
  });
});

describe("Attach a remote, from the glance", () => {
  it("where a remote is asked for, Needs you counts it and leads to it; else the row says so quietly and leads to the Product's Remote part", () => {
    const record = { ...banner().record, state: "no_remote" as const, pushed_change: null, pushed_ms: null };
    const withAsk = banner({ record, needs: { open: 1, holding: 0, href: "/p/lantern", remote: "/p/lantern/ASK-2" } });
    render(<productsPage.View data={glance([productsRow({ banner: withAsk })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(root.querySelector(".strip .onemachine")).toBeNull();
    expect([root.querySelector(".strip .m.need a.mv")!.textContent, root.querySelector(".strip .m.need a.mv")!.getAttribute("href")]).toEqual(["1", "/p/lantern"]);
    render(null, root);
    const without = banner({ record, needs: { open: 0, holding: 0, href: "/p/lantern" } });
    render(<productsPage.View data={glance([productsRow({ banner: without })], 0)} route={parse("/", "")} again={() => {}} />, root);
    expect(root.querySelector(".strip a.onemachine")!.getAttribute("href")).toBe("/p/lantern#remote");
    expect(root.querySelector(".strip .name a")!.getAttribute("href")).toBe("/p/lantern");
  });
});

describe("a parked Feature", () => {
  it("is set building again at one press on its own page; a Task has no such press, and a Feature that is not parked has none", async () => {
    const calls = kernelOf({ "POST /api/change": () => ({ change: 12 }) });
    const again = vi.fn();
    const why = task(9, { name: "Cannot go on with FEA-8", state: "ready", open: true, landed_ms: null, result: null });
    const parked = featurePlace({ thing: feature(8, { status: "parked", tasks_open: 1, tasks_total: 1 }), tasks: [why] });
    render(<featurePage.View data={parked} route={parse("/p/lantern/f/FEA-8", "")} again={again} />, root);
    expect(text("p.atwork.parked")).toEqual(["ParkedNo agent works it: you halted it, or its open Tasks say why.Set it building again"]);
    button("Set it building again")!.click();
    await until("the page is read again", () => again.mock.calls.length === 1);
    expect(sent(calls)).toEqual([["/api/change", { product: "lantern", thing: "FEA-8", state: "building" }]]);

    render(null, root);
    render(<featurePage.View data={featurePlace()} route={parse("/p/lantern/f/FEA-8", "")} again={again} />, root);
    expect(button("Set it building again")).toBeUndefined();
    // A Task is a note: an old one kept as parked reads as open, and its page has nothing to press for it.
    render(null, root);
    const note = taskPlace({ thing: { ...task(6, { state: "parked", open: true, landed_ms: null, result: "it cannot be done here" }), text: "A reader who has the link can write a comment." } });
    render(<taskPage.View data={note} route={parse("/p/lantern/t/TSK-6", "")} again={again} />, root);
    expect(text(".hd .one")[0]).toMatch(/^Open/);
    expect(text(".result")).toEqual(["Said of it before: it cannot be done here"]);
    expect(button("Make it ready again")).toBeUndefined();
  });
});

describe("Limits", () => {
  it("gives no session or agent a sum or a time of its own: one box, the minutes of silence", async () => {
    sectionsOpenHere();
    const calls = kernelOf({ "POST /api/limit": () => ({ change: 4 }) });
    render(<limitsPage.View data={leavingRead()} route={parse("/p/lantern/limits", "")} again={() => {}} />, root);
    expect(root.querySelector(".card.lmt.other")).toBeNull();
    expect(text(".card.lmt label span")).not.toContain("Dollars a session");
    expect(root.textContent).toMatch(/No session or agent is given a sum or a time of its own/);
    expect(root.textContent).not.toMatch(/set aside|bounded/);
    const box = [...root.querySelectorAll<HTMLLabelElement>(".card.lmt label")].find((label) => label.textContent!.includes("Silent before stalled"))!.querySelector("input")!;
    expect(box.value).toBe("15");
    box.value = "20";
    box.dispatchEvent(new Event("input", { bubbles: true }));
    await tick();
    [...root.querySelectorAll("button")].find((b) => b.textContent === "Change it")!.click();
    await until("it is sent", () => calls.length === 1);
    expect(sent(calls)).toEqual([["/api/limit", { product: "lantern", stall_minutes: 20 }]]);
  });
});
