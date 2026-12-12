// Leaving: the verdict as one sentence, what goes on, what would stop it, the bill, his open sessions and the record,
// each said from a made-up answer of `leaving` and from nothing written into the page.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { factOf, titles } from "./open_support";
import type { Leaving, LeavingStop } from "../src/api";
import { VERDICT, page as leavingPage, rateWords, sessionsWords, stopWords, thrashWords, turnWords, verdictWords } from "../src/pages/Leaving";
import { parse } from "../src/router";
import { LANTERN, PRODUCTS, banner, frame } from "./frame_made_up";
import { kernel } from "./pages_made_up";
import { STRETCH, leavingRead, machine, stop } from "./leaving_made_up";
import { ended, run, work } from "./runs_made_up";

let root: HTMLElement;
beforeEach(() => {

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
const nothing = () => {};
const View = leavingPage.View;
const at = parse("/p/lantern/leaving", "");
const draw = (over: Partial<Leaving> = {}) => render(<View data={leavingRead(over)} route={at} again={nothing} />, root);

describe("the verdict", () => {
  it("reads `leaving` for the Product in view and nothing else", async () => {
    const k = kernel(() => leavingRead());
    vi.stubGlobal("fetch", k.fetch);
    const data = await leavingPage.read(at);
    expect(k.asked).toEqual(["/api/leaving?product=lantern"]);
    expect(leavingPage.frame(data)).toEqual(data.frame);
  });

  it("starts with the verdict below one screen heading and its Settings actions", () => {
    draw();
    expect(text(".overviewHead h1")).toEqual(["Unattended work"]);
    expect(text(".overviewHead a")).toEqual(["Cost and limits", "Back to Settings"]);
    expect(root.querySelector(".overviewHead + p.verdict")).not.toBeNull();
    expect(root.querySelector("#navbar")).toBeNull();
  });

  it("shows the subscription retry time while preserving a human pause", () => {
    const waiting = work({ subscription_wait: "Retries at 14:30" });
    draw({ verdict: "nothing_runs", work: waiting });
    expect(text("p.verdict")).toEqual(["Subscription limit · Retries at 14:30"]);
    draw({ verdict: "runs_within_limits", work: { ...waiting, hold: "paused" } });
    expect(text("p.verdict")[0]).toContain("Paused by you");
  });

  it("is one sentence at the head of the page, for each of the four", () => {
    const said: Record<Leaving["verdict"], string> = {
      nothing_runs: "Nothing is running, and nothing starts without your word.",
      runs_within_limits: "The work goes on, inside the budget and your limits.",
      runs_without_limit: "No limit is set. The work goes on, and nothing stops the spending.",
      waits_on_you: "What is left needs you; nothing runs until you answer.",
    };
    expect(VERDICT).toEqual(said);
    for (const verdict of Object.keys(said) as Leaving["verdict"][]) {
      draw({ verdict });
      expect(text("p.verdict")).toEqual([said[verdict]]);
      expect(root.querySelectorAll("h1").length).toBe(1);
      render(null, root);
    }
  });

  it("does not say nothing is left where the agents paused what is left", () => {
    const parked = work({ parked_features: 2, features_left: 2 });
    expect(verdictWords({ verdict: "nothing_runs", work: parked, stops: [stop("paused_by_agents", { holds_now: true })] }, "UTC")).toBe(
      "Nothing is running: the agents parked 2 Features, and nothing starts them again by itself.",
    );
  });

  it("says what holds the work where nothing runs: a machine not heard from; ready work is Provost's to start", () => {
    const heard = Date.UTC(2026, 2, 21, 23, 26);
    const loft = work({ waiting: 1, machine: { id: "mac-1", name: "the loft", here: false, state: "not_heard" } });
    expect(verdictWords({ verdict: "nothing_runs", work: loft, stops: [stop("machine_not_heard", { holds_now: true, at_ms: heard })] }, "UTC")).toBe(
      "Nothing runs: the loft is not heard from since 23:26.",
    );
    // Ready work with no session at it is not "held" by anything: Provost starts the next session itself, and the page says so.
    const owed = work({ owed: { ready: 1, his: 0, stopped: 0, idle_sessions: 0, last_end_ms: null } });
    draw({ verdict: "runs_within_limits", work: owed, stops: [stop("product_cap")] });
    // No sentence of the work (item 262, on this page too): each fact is a small figure of its own.
    expect(root.querySelector("p.lede")).toBeNull();
    expect(text("dl.workstrip .wf")).toEqual(["Running0", "Features ready1"]);
    // Nothing is offered to start it; Pause is offered with nothing running, since the next session would start by itself.
    expect(text(".card.rather button")).toEqual(["Pause"]);
    render(null, root);
    expect(verdictWords({ verdict: "nothing_runs", work: work(), stops: [stop("nothing_left", { holds_now: true })] }, "UTC")).toBe(VERDICT.nothing_runs);
  });

  it("offers to stop the work while it goes on, and to start it while it does not", () => {
    draw({ verdict: "runs_within_limits", work: work({ running: 1 }) });
    expect(text('section.sec[data-section="rather"] .sech .t')).toEqual(["Work controls"]);
    expect(text(".card.rather button")).toEqual(["Pause", "Halt"]);
    render(null, root);
    draw({ verdict: "nothing_runs", work: work({ hold: "halted", hold_since_ms: Date.UTC(2026, 2, 21, 11, 0) }) });
    expect(text('section.sec[data-section="rather"] .sech .t')).toEqual(["Work controls"]);
    expect(text(".card.rather button")).toEqual(["Resume"]);
    expect(root.querySelector("p.lede")).toBeNull();
    expect(text('dl.workstrip .wf[data-figure="hold"]')).toEqual(["Haltedby you since 11:00 Resume"]);
    render(null, root);
    draw({ verdict: "waits_on_you" });
    expect(root.querySelector(".card.rather a.toneeds")?.getAttribute("href")).toBe("/p/lantern/needs");
  });
});

describe("what would stop it", () => {
  const words = (s: LeavingStop) => {
    const said = stopWords(s, {}, "UTC");
    return said.name + ": " + said.words;
  };

  it("says each kind of stop in words, with its room in dollars and its time", () => {
    const at_ms = Date.UTC(2026, 2, 21, 13, 26);
    expect(words(stop("pause", { holds_now: true, at_ms }))).toBe("Paused by you: The agents were stopped where they were, and nothing new starts. Resume goes on from there. Paused since 03-21 13:26.");
    expect(words(stop("halt", { at_ms }))).toBe("Paused by you: You stopped everything of this Product. Resume lifts it. Paused since 03-21 13:26.");
    // Counted from what the work really cost: nothing is set aside against a budget or a limit.
    expect(words(stop("stretch_limit", { room_cents: 258 }))).toBe("Your limit for this stretch: When what the work has really cost reaches it, the work stops where it is. $2.58 is left.");
    expect(words(stop("stretch_limit", { room_cents: 0 }))).toBe("Your limit for this stretch: When what the work has really cost reaches it, the work stops where it is. Nothing is left.");
    expect(words(stop("product_cap", { room_cents: 395800 }))).toBe("The nearest budget: When what the work has really cost reaches it, the work stops where it is. $3,958.00 is left.");
    expect(words(stop("due", { at_ms }))).toBe("The nearest due date: When it is reached, the work on that Release's Features stops where it is, until you move the date. It is due by 03-21 13:26.");
    expect(words(stop("nothing_left"))).toBe("Nothing left to do: When no Feature is left to work, the work stops by itself.");
    // Features the agents parked are not "nothing left to do": they are named, with the Features still to do and what starts them.
    const parked = stopWords(stop("paused_by_agents", { holds_now: true }), { work: work({ parked_features: 3, parked: [{ id: "FEA-9", name: "Tell a follower", href: "/p/lantern/f/FEA-9" }], features_left: 4 }) }, "UTC");
    expect(parked.name + ": " + parked.words).toBe(
      "Parked by the agents: 3 Features were parked by the agents, with no question for you: FEA-9 Tell a follower; and more. 4 Features are not done. The open Tasks on each Feature's page say why, and \"Set it building again\" there starts it.",
    );
    expect(words(stop("waits_on_you", { holds_now: true }))).toBe("It needs you: Everything that is left needs your answer first.");
    // While other work is ready or going, the sentence does not say "everything".
    expect(words(stop("waits_on_you"))).toBe("Some of it needs you: Some of what is left needs your answer; the rest goes on.");
    expect(words(stop("machine_not_heard", { holds_now: true, at_ms }))).toBe(
      "A machine is not heard from: Nothing starts on it until it is heard again; after its minutes it is lost and its line needs you. Not heard from since 03-21 13:26.",
    );
    expect(words(stop("record_full"))).toBe("The record cannot be stored: Too many changes are on this machine only; the work is paused until a push goes through.");
    expect(words(stop("disk"))).toBe("The disk: The work is paused while the disk is nearly full.");
    expect(words(stop("machine_lost", { at_ms }))).toBe(
      "A machine is not heard from: Its line is paused until it is heard again or you move the line. Not heard from since 03-21 13:26.",
    );
  });

  it("draws a row for every stop in the order given, and marks the one that holds now", () => {
    const kinds: LeavingStop["what"][] = ["pause", "halt", "due", "stretch_limit", "product_cap", "nothing_left", "waits_on_you", "record_full", "disk", "machine_lost"];
    draw({ stops: kinds.map((what, i) => stop(what, { holds_now: i === 0, room_cents: what === "product_cap" ? 29550 : null })) });
    const rows = [...root.querySelectorAll("ol.stops li")];
    expect(rows.map((li) => li.className.split(" ")[0])).toEqual(kinds.map((what) => "stop-" + what));
    expect(rows.filter((li) => li.classList.contains("holds")).length).toBe(1);
    expect(clean(rows[0]!.querySelector(".nm")?.textContent)).toBe("Paused by youpaused by this now");
    expect(clean(rows[4]!.textContent)).toContain("$295.50 is left.");
  });

  it("never says a machine that is not heard from in a word of a run that is silent", () => {
    for (const what of ["machine_lost", "machine_not_heard"] as const) expect(words(stop(what, { at_ms: 1 })).toLowerCase()).not.toContain("stall");
  });
});

describe("thrashing", () => {
  const guests = { id: "FEA-3", name: "Guest list", href: "/p/lantern/f/FEA-3" };

  it("names a Feature whose passes keep making Tasks, with what each pass made, and says the Tasks open now", () => {
    expect(thrashWords(leavingRead().thrashing, true)).toEqual({
      figure: "Not thrashing",
      words: "No Feature's passes keep making as many Tasks as before or more, or leave as many open. 1 Task is open on Features that are not done.",
    });
    // With nothing running it is said in plain words, and not as a figure in bold that reads as an alarm.
    const idle = thrashWords(leavingRead().thrashing, false);
    expect([idle.figure, idle.words.startsWith("Nothing is running now. No Feature's passes")]).toEqual(["Not thrashing", true]);
    const growing = { label: "batch", features: [{ feature: guests, passes: [2, 3, 3], open_tasks: 5 }], open_tasks: 6, idle_sessions: 0, problem: true };
    expect(thrashWords(growing, true)).toEqual({
      figure: "Thrashing",
      words: "FEA-3 Guest list is not converging: its passes made 2, then 3, then 3 Tasks, and 5 are open. 6 Tasks are open on Features that are not done.",
    });
    // Passes that land, make nothing and leave the same Tasks open: said by what they left.
    const holding = { label: "loop", features: [{ feature: guests, passes: [1, 0, 0], left: [1, 1, 1], open_tasks: 1 }], open_tasks: 1, idle_sessions: 0, problem: true };
    expect(thrashWords(holding, true).words).toBe("FEA-3 Guest list is not converging: its passes landed and left 1, then 1, then 1 Tasks open, and 1 is open. 1 Task is open on Features that are not done.");
    expect(thrashWords({ label: "loop", features: [], open_tasks: 0, idle_sessions: 0, problem: false }, true)).toEqual({
      figure: "Not thrashing",
      words: "No Feature's passes keep making as many Tasks as before or more, or leave as many open. No Task is open on a Feature that is not done.",
    });
  });

  it("says sessions that settle nothing, one after another, as thrashing", () => {
    expect(thrashWords({ label: "loop", features: [], open_tasks: 0, idle_sessions: 3, problem: true }, false)).toEqual({
      figure: "Thrashing",
      words: "The last 3 sessions ended having settled nothing; Provost starts each later than the last. No Task is open on a Feature that is not done.",
    });
  });

  it("stands beside the bill, as the second of his two fears", () => {
    draw({ verdict: "runs_within_limits", goes_on: [run(7)] });
    expect(titles(root).slice(2, 4)).toEqual(["Spending", "Repeated work"]);
    expect(factOf(root, "thrashing")).toBe("not thrashing");
    // Only trouble is in bold.
    expect(text(".card.thrash p.thr b")).toEqual([]);
    expect(clean(root.querySelector(".card.thrash p.thr")?.textContent)).toMatch(/^Not thrashing\. /);
    expect(root.querySelector(".card.thrash.loud")).toBeNull();
    render(null, root);
    draw({ thrashing: { label: "batch", features: [{ feature: guests, passes: [1, 2], open_tasks: 2 }], open_tasks: 2, idle_sessions: 0, problem: true } });
    expect(text(".card.thrash.loud p.thr b")).toEqual(["Thrashing."]);
    // The Feature is named, and one press away.
    expect([...root.querySelectorAll<HTMLAnchorElement>(".card.thrash p.thr-at a")].map((a) => [clean(a.textContent), a.getAttribute("href")])).toEqual([["FEA-3: its passes", "/p/lantern/f/FEA-3"]]);
  });
});

describe("the bill", () => {
  it("gives the rate of the last unattended stretch in dollars an hour, or says it is not known yet", () => {
    expect(rateWords(leavingRead().rate, "UTC")).toEqual({ figure: "$0.64 an hour", words: "while agents were running in the last stretch of work, 03-20 08:05 to 09:41, 3 sessions." });
    expect(rateWords({ cents_per_hour: 1234.4, from_ms: null, to_ms: null, runs: 1 }, "UTC").figure).toBe("$12.34 an hour");
    draw({ rate: { cents_per_hour: null, from_ms: null, to_ms: null, runs: 0 } });
    expect(text("dd.rate b")).toEqual(["not known yet"]);
    // A stretch too short for a rate: the kernel gives none, and the page does not say nothing was costed.
    expect(rateWords({ cents_per_hour: null, from_ms: 1000, to_ms: 2000, runs: 4 }, "UTC")).toEqual({ figure: "not known yet", words: "The last stretch of work was too short to say a rate from." });
  });

  it("gives the room under the nearest budget and the stretch limit as it stands, with nothing set aside", () => {
    draw({ limits: { ...leavingRead().limits, stretch: STRETCH } });
    expect(text("dd.room")).toEqual(["$295.50 under the nearest budget, $1,000.00 (REL-2)."]);
    expect(root.querySelector("dd.aside")).toBeNull();
    expect(root.textContent).not.toMatch(/set aside|In use|bounded/);
    expect(text("dd.stretch p.now")).toEqual(["Your limit is $20.00, set 03-21 11:50. $5.00 is spent since; $15.00 is left."]);
    expect(root.querySelector(".bill-card a.tolimits")?.getAttribute("href")).toBe("/p/lantern/limits");
    // His limit is said here and set on Limits: the bill holds no box.
    expect(root.querySelector(".bill-card form")).toBeNull();
    expect(root.querySelector(".bill-card input")).toBeNull();
    render(null, root);
    draw({ room: { nearest_cap: null } });
    expect(text("dd.room")).toEqual(["No budget is set: Lantern has none of its own, and no Release has one."]);
    expect(text("dd.stretch p.now")).toEqual(["You have set no limit for a stretch away."]);
  });
});

describe("the bill, with the Product's own budget", () => {
  const own = (cap: { cap_cents: number; room_cents: number; nearest: boolean }, over: Partial<Leaving> = {}) => draw({ frame: frame([PRODUCTS, LANTERN], { banner: banner({ product_cap: cap }) }), ...over });

  it("names the Product's own where it is the nearer, and the Release's where that is", () => {
    own({ cap_cents: 300000, room_cents: 12050, nearest: true });
    expect(text("dd.room")).toEqual(["$120.50 under the nearest budget, $3,000.00 (Lantern's own)."]);
    render(null, root);
    own({ cap_cents: 300000, room_cents: 230050, nearest: false });
    expect(text("dd.room")).toEqual(["$295.50 under the nearest budget, $1,000.00 (REL-2)."]);
  });

  it("names the Product's own where no Release has a budget, and says by how much it is over", () => {
    own({ cap_cents: 300000, room_cents: -250, nearest: true }, { room: { nearest_cap: null } });
    expect(text("dd.room")).toEqual(["over by $2.50 on the nearest budget, $3,000.00 (Lantern's own)."]);
  });
});

describe("what goes on", () => {
  it("lists the unattended runs as rows, the Features ready to be worked as links, and what the coordinating turn last said", () => {
    draw({
      verdict: "runs_within_limits",
      goes_on: [run(7), run(8, { state: "waiting", waiting_for: "room", started_ms: null, in_flight: null })],
      ready: [{ id: "FEA-9", name: "Check invitations by hand", href: "/p/lantern/f/FEA-9" }],
      work: work({ running: 1, waiting: 1, owed: { ready: 3, his: 0, stopped: 0, idle_sessions: 0, last_end_ms: null }, coordinating: { at_work: null, last: { run: "RUN-3", turn: "waiting", how: "turn", note: "Started RUN-7 for TSK-8.", ended_ms: Date.UTC(2026, 2, 21, 11, 56) }, wake_at_ms: Date.UTC(2026, 2, 21, 12, 30), wake_reason: "asked_time" } }),
    });
    expect(text(".card.goes table.runs td.id")).toEqual(["RUN-7", "RUN-8"]);
    expect(factOf(root, "goes")).toBe("2 running, every line");
    expect([...root.querySelectorAll<HTMLAnchorElement>(".card.goes p.next a")].map((a) => [clean(a.textContent), a.getAttribute("href")])).toEqual([["FEA-9 Check invitations by hand", "/p/lantern/f/FEA-9"]]);
    expect(text(".card.goes p.next .q2")).toEqual(["and 2 more"]);
    expect(text(".card.goes p.turn")).toEqual([
      "The last session (RUN-3, 03-21 11:56): ended: its agents were still at work. It said: Started RUN-7 for TSK-8. The next starts at 12:30 (asked_time).",
    ]);
  });

  it("says so when nothing goes on, and when no turn has run", () => {
    draw();
    expect(text(".card.goes .fine")).toEqual(["No session or agent is running or starting."]);
    expect(text(".card.goes p.next")).toEqual(["Ready nextNo Feature is ready to be worked."]);
    expect(turnWords(work(), "UTC")).toBe("No session has run yet.");
    expect(turnWords(work({ coordinating: { at_work: "RUN-12", last: null, wake_at_ms: null, wake_reason: null } }), "UTC")).toBe("The session is running now (RUN-12).");
  });

  it("says a session that a budget stopped is stopped, not running: it is not among what goes on", () => {
    draw({ work: work({ coordinating: { at_work: "RUN-12", last: null, wake_at_ms: null, wake_reason: null } }), goes_on: [] });
    expect(text(".card.goes .fine")).toEqual(["No session or agent is running or starting."]);
    expect(text(".card.goes p.turn")).toEqual(["The session is stopped where it was (RUN-12)."]);
  });

  it("says where it works, and a machine not heard from loudly and never as stalled", () => {
    draw({ machines: [machine(0), machine(2, { name: "the loft", state: "not_heard", heard_ms: Date.UTC(2026, 2, 21, 10, 2) })] });
    expect(text(".card.goes p.where")).toEqual(["It works on this machine (the kernel's own); the loft (not heard from since 10:02). Machines"]);
    expect(text(".card.goes p.where .loud")).toEqual(["the loft (not heard from since 10:02)"]);
    expect(clean(root.querySelector(".card.goes p.where")?.textContent).toLowerCase()).not.toContain("stall");
  });
});

describe("his sessions, the record, and the rule", () => {
  it("counts the open Claude Code sessions, links each, and gives the idle limit", () => {
    const terminal = run(10, { kind: "terminal", href: "/p/lantern/terminal/RUN-10", task: null, at: { id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" }, cost_cents: null, started_ms: Date.UTC(2026, 2, 21, 11, 40), in_flight: null });
    draw({ terminals: [terminal, run(11, { kind: "terminal", href: "/p/lantern/terminal/RUN-11", task: null, at: null, of_run: "RUN-5" })] });
    // One line, linking to the Product's Runs tab, where each session is listed and can be opened or ended.
    expect(text("p.elsewhere a.sessions")).toEqual(["2 open Claude Code sessions. They are yours: their cost is not counted by run. Each is closed after 30 idle minutes. ›"]);
    expect(root.querySelector("p.elsewhere a.sessions")?.getAttribute("href")).toBe("/p/lantern?tab=runs");
    expect(root.querySelector(".card.term")).toBeNull();
    expect(sessionsWords(1, 30)).toBe("1 open coding agent session. It is yours: its cost is not counted by run. It is closed after 30 idle minutes.");
    expect(sessionsWords(1, 30, "Claude Code")).toBe("1 open Claude Code session. It is yours: its cost is not counted by run. It is closed after 30 idle minutes.");
    render(null, root);
    draw();
    expect(text("p.elsewhere .sessions")).toEqual(["No Claude Code session of yours is open."]);
    expect(root.querySelector("p.elsewhere a.sessions")).toBeNull();
  });

  it("says the record as the banner's record line does, and no remote in one quiet line", () => {
    draw();
    // One line, the record's sentence, linking to History, where the record's own card is.
    expect(text("p.elsewhere a.rec")).toEqual(["Record stored on the remote up to change 142, 11:58. ›"]);
    expect(root.querySelector("p.elsewhere a.rec")?.getAttribute("href")).toBe("/p/lantern/history#record");
    expect(root.querySelector("p.elsewhere a.rec.loud")).toBeNull();
    expect(root.querySelector(".recordc")).toBeNull();
    render(null, root);
    draw({ record: { ...banner().record, state: "no_remote", pushed_change: null, pushed_ms: null } });
    expect(text("p.elsewhere a.rec")).toEqual(["On this machine only: no remote is attached. ›"]);
    expect(root.querySelector("p.elsewhere a.rec.loud")).toBeNull();
    // A record in trouble keeps its sentence loud.
    render(null, root);
    draw({ record: { ...banner().record, state: "remote_moved" } });
    expect(text("p.elsewhere a.rec.loud")[0]).toMatch(/^The record on the remote moved on without this machine\./);
  });

  it("says nothing of a careless agent, a rule or a wall: runs use the machine as he does", () => {
    draw({});
    expect(root.querySelector("p.local")).toBeNull();
    expect(root.textContent).not.toMatch(/careless|not a wall|a rule holds/);
  });

  it("keeps an agent's words as text: a note, a Task's name and a machine's name with a script tag", () => {
    const bad = '<script>window.hit=1</script><img src=x onerror="window.hit=1">';
    draw({
      goes_on: [ended(4, "parked", { end: { how: "parked", turn: null, note: bad }, task: { id: "TSK-8", name: bad, href: "/p/lantern/t/TSK-8" } })],
      ready: [{ id: "TSK-9", name: bad, href: "/p/lantern/t/TSK-9" }],
      work: work({ coordinating: { at_work: null, last: { run: "RUN-3", turn: null, how: "turn", note: bad, ended_ms: 0 }, wake_at_ms: 1, wake_reason: bad } }),
      machines: [machine(2, { name: bad })],
      terminals: [run(10, { kind: "terminal", at: { id: "FEA-9", name: bad, href: "/p/lantern/f/FEA-9" } })],
    });
    expect(root.querySelector("script")).toBeNull();
    expect(root.querySelector("img")).toBeNull();
    expect((window as unknown as { hit?: number }).hit).toBeUndefined();
    expect(root.textContent).toContain(bad);
  });
});
