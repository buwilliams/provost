// The live view: what the stream's `run`, `machines` and `terminals` events do to the page in view.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { RunRead } from "../src/api";
import { hearLive, startLive } from "../src/live";
import type { LiveView, Source } from "../src/live";
import { page as runPage, withEvents } from "../src/pages/Run";
import { Whole } from "./draw_support";
import { parse } from "../src/router";
import { kernel } from "./pages_made_up";
import { ended, event, run, runRead } from "./runs_made_up";

/** A stream the test drives by hand. */
class FakeSource implements Source {
  onopen: ((event: Event) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  readyState = 1;
  private heard = new Map<string, (event: MessageEvent) => void>();
  addEventListener(type: string, listener: (event: MessageEvent) => void): void {
    this.heard.set(type, listener);
  }
  close(): void {}
  say(type: string, data: unknown): void {
    this.heard.get(type)?.({ data: JSON.stringify(data) } as MessageEvent);
  }
}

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

const tick = (ms = 0) => new Promise((done) => setTimeout(done, ms));
const HELLO = { provost: "provost-dev", products: { lantern: 142, quill: 3 } };

function listening(view: LiveView) {
  const source = new FakeSource();
  const again = vi.fn();
  const live = startLive({ open: () => source, view: () => view, again, since: async () => ({ product: "lantern", change: 0, gap: false, changes: [] }), live: () => {} });
  source.say("hello", HELLO);
  return { source, again, live };
}

describe("the stream's new events and the page in view", () => {
  it("reads a page that shows run rows again when a run of its Product moved, and not when its stream only grew", async () => {
    const { source, again, live } = listening({ product: "lantern", every: false, products: false, runs: true });
    source.say("run", { product: "lantern", run: "RUN-7", seq: 31, moved: false });
    source.say("run", { product: "quill", run: "RUN-2", seq: 4, moved: true });
    await tick();
    expect(again).not.toHaveBeenCalled();
    source.say("run", { product: "lantern", run: "RUN-7", seq: 31, moved: true });
    await tick();
    expect(again).toHaveBeenCalledTimes(1);
    live.stop();
  });

  it("reads nothing for a moved run on a page that shows no run rows", async () => {
    const { source, again, live } = listening({ product: "lantern", every: false, products: false });
    source.say("run", { product: "lantern", run: "RUN-7", seq: 31, moved: true });
    source.say("machines", {});
    source.say("terminals", {});
    await tick();
    expect(again).not.toHaveBeenCalled();
    live.stop();
  });

  it("reads a page that shows machines again on `machines`, and one that shows terminals on `terminals`", async () => {
    const machines = listening({ product: null, every: false, products: false, machines: true });
    machines.source.say("terminals", {});
    await tick();
    expect(machines.again).not.toHaveBeenCalled();
    machines.source.say("machines", {});
    await tick();
    expect(machines.again).toHaveBeenCalledTimes(1);
    machines.live.stop();

    const terminals = listening({ product: null, every: false, products: false, terminals: true });
    terminals.source.say("machines", {});
    await tick();
    expect(terminals.again).not.toHaveBeenCalled();
    terminals.source.say("terminals", {});
    await tick();
    expect(terminals.again).toHaveBeenCalledTimes(1);
    terminals.live.stop();
  });

  it("tells whoever asks whether the stream is live", async () => {
    const source = new FakeSource();
    const live = startLive({ open: () => source, view: () => ({ product: null, every: true, products: true }), again: () => {}, since: async () => ({ product: "", change: 0, gap: false, changes: [] }), live: () => {} });
    const heard: boolean[] = [];
    const stop = hearLive((on) => heard.push(on));
    source.say("hello", HELLO);
    source.onerror?.(new Event("error"));
    source.say("hello", HELLO);
    await tick();
    stop();
    source.onerror?.(new Event("error"));
    expect(heard.slice(1)).toEqual([true, false, true]);
    live.stop();
    source.say("hello", HELLO);
  });
});

describe("a run's page, live", () => {
  // What it ran is the run's "Commands" tab; its facts are "Run", the first; what it was told is "Package".
  const at = parse("/p/lantern/run/RUN-7", "?tab=commands");
  const onRun = parse("/p/lantern/run/RUN-7", "");
  const onPackage = parse("/p/lantern/run/RUN-7", "?tab=package");
  const tabOn = () => root.querySelector('#navbar .tabs [aria-selected="true"]')?.textContent;
  const seqs = () => [...root.querySelectorAll("[data-section=commands] table.evts tr td:nth-child(3)")].map((cell) => cell.textContent);

  /** The page drawn over a kernel whose `run` answers what `answers` gives for the `after` asked. */
  function drawn(first: RunRead, answers: (after: number) => RunRead) {
    const k = kernel((address) => answers(Number(new URL(address, "http://x").searchParams.get("after") ?? 0)));
    vi.stubGlobal("fetch", k.fetch);
    render(<Whole def={runPage} data={first} route={at} again={() => {}} />, root);
    const { source, again, live } = listening({ product: "lantern", every: false, products: false });
    return { k, source, again, live };
  }

  it("catches up on a Run when its last event arrived while the tab was hidden", async () => {
    const { k, source, live } = drawn(runRead(), () => runRead({ run: ended(7, "finished"), events: [event(4, { text: "All done" })], events_total: 4 }));
    live.rest();
    live.wake();
    source.say("hello", HELLO);
    await vi.waitFor(() => expect(seqs().at(-1)).toBe("All done"));
    expect(k.asked).toEqual(["/api/run?product=lantern&run=RUN-7&after=3&limit=2000"]);
    live.stop();
  });

  it("adds the events after the last it holds on a `run` event for its run, in place, without reading the whole again", async () => {
    const { k, source, again, live } = drawn(runRead(), (after) => runRead({ events: [event(4), event(5)].filter((e) => e.seq > after), events_total: 5, run: run(7, { in_flight: "npm test" }) }));
    await tick();
    expect(seqs()).toEqual(["started", "step 2", "step 3"]);
    expect(k.asked).toEqual([]);
    const firstRow = root.querySelector("[data-section=commands] table.evts tr");

    source.say("run", { product: "lantern", run: "RUN-7", seq: 5, moved: false });
    await vi.waitFor(() => expect(seqs()).toEqual(["started", "step 2", "step 3", "step 4", "step 5"]));
    expect(k.asked).toEqual(["/api/run?product=lantern&run=RUN-7&after=3&limit=2000"]);
    // What was drawn stays where it was; the page's own whole read was not asked for.
    expect(root.querySelector("[data-section=commands] table.evts tr")).toBe(firstRow);
    expect(again).not.toHaveBeenCalled();
    expect(root.querySelector("[data-section=commands] .sech .n")?.textContent).toBe("5 events");
    // The same answer carries the run's row: the head follows it.
    expect(root.querySelector(".hd .state")?.textContent).toBe("Running · 4 min · npm test");
    live.stop();
  });

  it("reads nothing for another run's event, or another Product's run of the same number", async () => {
    const { k, source, again, live } = drawn(runRead(), () => runRead());
    source.say("run", { product: "lantern", run: "RUN-8", seq: 9, moved: true });
    source.say("run", { product: "quill", run: "RUN-7", seq: 9, moved: true });
    await tick(20);
    expect(k.asked).toEqual([]);
    expect(again).not.toHaveBeenCalled();
    expect(seqs()).toEqual(["started", "step 2", "step 3"]);
    live.stop();
  });

  it("draws the run's end from the same small read when it moved", async () => {
    const { k, source, live } = drawn(runRead(), (after) => runRead({ run: ended(7, "finished", { cost_cents: 37 }), events: [event(4, { kind: "end", tool: null, text: "Built." })].filter((e) => e.seq > after), events_total: 4 }));
    expect(root.querySelectorAll("button.stopRun").length).toBe(1);
    expect(root.querySelector("[data-section=commands] .lv")?.textContent).toBe("live");
    source.say("run", { product: "lantern", run: "RUN-7", seq: 4, moved: true });
    await vi.waitFor(() => expect(root.querySelector(".hd .state")?.textContent).toBe("Finished"));
    expect(k.asked).toEqual(["/api/run?product=lantern&run=RUN-7&after=3&limit=2000"]);
    expect(root.querySelectorAll("button.stopRun").length).toBe(0);
    expect(root.querySelector("[data-section=commands] .lv")).toBeNull();
    // The facts are on the first tab: opened (the frame reads the page again for the tab's address), they are the ended run's.
    render(<Whole def={runPage} data={runRead({ run: ended(7, "finished", { cost_cents: 37 }), events_total: 4 })} route={onRun} again={() => {}} />, root);
    await tick();
    expect(root.querySelector("dl.runfacts")?.textContent).toContain("$0.37");
    expect(root.querySelector(".hd .state")?.textContent).toBe("Finished");
    expect(k.asked.length).toBe(1);
    live.stop();
  });

  it("follows the run on every tab: what came while Run or Package was on view is there when Commands is opened, none twice, none lost", async () => {
    const all = Array.from({ length: 7 }, (_, i) => event(i + 1));
    let upTo = 3;
    const answer = (after: number) => runRead({ events: all.filter((e) => e.seq > after && e.seq <= upTo), events_total: upTo, run: run(7, { in_flight: "step " + upTo }) });
    const k = kernel((address) => answer(Number(new URL(address, "http://x").searchParams.get("after") ?? 0)));
    vi.stubGlobal("fetch", k.fetch);
    // He is on the first tab: no list of events is drawn, and the stream is still heard.
    render(<Whole def={runPage} data={runRead()} route={onRun} again={() => {}} />, root);
    const { source, live } = listening({ product: "lantern", every: false, products: false });
    expect(tabOn()).toBe("Run");
    expect(root.querySelector("[data-section=commands]")).toBeNull();
    upTo = 4;
    source.say("run", { product: "lantern", run: "RUN-7", seq: 4, moved: false });
    await vi.waitFor(() => expect(root.querySelector(".hd .state")?.textContent).toBe("Running · 4 min · step 4"));
    expect(k.asked).toEqual(["/api/run?product=lantern&run=RUN-7&after=3&limit=2000"]);
    // A press on a tab is a move: the frame draws the same page at the tab's address, with its own read done again
    // (the first three events only, as the kernel gives a whole read). What was held is kept.
    render(<Whole def={runPage} data={runRead({ events_total: 4 })} route={onPackage} again={() => {}} />, root);
    expect(tabOn()).toBe("Package");
    expect(root.querySelector("[data-section=package] pre.told")).not.toBeNull();
    upTo = 6;
    source.say("run", { product: "lantern", run: "RUN-7", seq: 6, moved: false });
    await vi.waitFor(() => expect(k.asked.length).toBe(2));
    expect(k.asked[1]).toBe("/api/run?product=lantern&run=RUN-7&after=4&limit=2000");
    render(<Whole def={runPage} data={runRead({ events_total: 6 })} route={at} again={() => {}} />, root);
    await tick();
    expect(tabOn()).toBe("Commands");
    expect(seqs()).toEqual(["started", "step 2", "step 3", "step 4", "step 5", "step 6"]);
    expect(root.querySelector("[data-section=commands] .sech .n")?.textContent).toBe("6 events");
    // And it goes on following there.
    upTo = 7;
    source.say("run", { product: "lantern", run: "RUN-7", seq: 7, moved: false });
    await vi.waitFor(() => expect(seqs().length).toBe(7));
    expect(k.asked[2]).toBe("/api/run?product=lantern&run=RUN-7&after=6&limit=2000");
    expect(k.asked.length).toBe(3);
    live.stop();
  });

  it("does one read at a time, and one more for what came while it was reading", async () => {
    let total = 3;
    const { k, source, live } = drawn(runRead(), (after) => runRead({ events: Array.from({ length: total }, (_, i) => event(i + 1)).filter((e) => e.seq > after), events_total: total }));
    total = 4;
    source.say("run", { product: "lantern", run: "RUN-7", seq: 4, moved: false });
    total = 6;
    source.say("run", { product: "lantern", run: "RUN-7", seq: 5, moved: false });
    source.say("run", { product: "lantern", run: "RUN-7", seq: 6, moved: false });
    await vi.waitFor(() => expect(seqs().length).toBe(6));
    await tick(20);
    expect(k.asked.length).toBe(2);
    expect(seqs().slice(3)).toEqual(["step 4", "step 5", "step 6"]);
    live.stop();
  });

  it("reads on by itself while the kernel says there are more events than one answer held", async () => {
    const all = Array.from({ length: 7 }, (_, i) => event(i + 1));
    const page = (after: number) => runRead({ events: all.filter((e) => e.seq > after).slice(0, 3), events_total: 7, events_more: all.filter((e) => e.seq > after).length > 3 });
    const { k, live } = drawn(page(0), page);
    await vi.waitFor(() => expect(seqs().length).toBe(7));
    expect(k.asked).toEqual(["/api/run?product=lantern&run=RUN-7&after=3&limit=2000", "/api/run?product=lantern&run=RUN-7&after=6&limit=2000"]);
    live.stop();
  });

  it("joins the page's own read, done again after a change to the record, to what it holds: no event twice, none lost", async () => {
    const { source, live } = drawn(runRead(), (after) => runRead({ events: [event(4), event(5)].filter((e) => e.seq > after), events_total: 5 }));
    source.say("run", { product: "lantern", run: "RUN-7", seq: 5, moved: false });
    await vi.waitFor(() => expect(seqs().length).toBe(5));
    // The whole read again, as after a `change`: it holds the first three only.
    render(<Whole def={runPage} data={runRead({ events_total: 5 })} route={at} again={() => {}} />, root);
    await tick();
    expect(seqs()).toEqual(["started", "step 2", "step 3", "step 4", "step 5"]);
    // Another run at the same page: its own events, none of the first run's.
    render(<Whole def={runPage} data={runRead({ run: run(8), events: [event(1, { text: "another run" })], events_total: 1 })} route={parse("/p/lantern/run/RUN-8", "?tab=commands")} again={() => {}} />, root);
    await tick();
    expect(seqs()).toEqual(["another run"]);
    live.stop();
  });

  it("says 'not live' beside the events when the stream has dropped, as the frame does, and 'live' again when it is back", async () => {
    const { source, live } = drawn(runRead(), () => runRead());
    expect(root.querySelector("[data-section=commands] .lv")?.textContent).toBe("live");
    source.onerror?.(new Event("error"));
    await vi.waitFor(() => expect(root.querySelector("[data-section=commands] .lv.off")?.textContent).toBe("not live"));
    source.say("hello", HELLO);
    await vi.waitFor(() => expect(root.querySelector("[data-section=commands] .lv")?.textContent).toBe("live"));
    live.stop();
  });

  it("keeps his place in the list unless he is at its end", async () => {
    let upTo = 4;
    const { source, live } = drawn(runRead({ run: ended(7, "finished") }), (after) => runRead({ run: ended(7, "finished"), events: [event(4), event(5)].filter((e) => e.seq > after && e.seq <= upTo), events_total: upTo }));
    const pane = root.querySelector<HTMLDivElement>("[data-section=commands] .ran")!;
    // A made-up window: a pane of 300 over a list that is 1000 high, and 1090 once a fifth event is drawn.
    Object.defineProperty(pane, "scrollHeight", { configurable: true, get: () => (seqs().length >= 5 ? 1090 : 1000) });
    Object.defineProperty(pane, "clientHeight", { configurable: true, get: () => 300 });
    pane.scrollTop = 120;
    pane.dispatchEvent(new Event("scroll"));
    source.say("run", { product: "lantern", run: "RUN-7", seq: 4, moved: false });
    await vi.waitFor(() => expect(seqs().length).toBe(4));
    expect(pane.scrollTop).toBe(120);
    // At the end: the list follows what is added.
    pane.scrollTop = 700;
    pane.dispatchEvent(new Event("scroll"));
    upTo = 5;
    source.say("run", { product: "lantern", run: "RUN-7", seq: 5, moved: false });
    await vi.waitFor(() => expect(seqs().length).toBe(5));
    await vi.waitFor(() => expect(pane.scrollTop).toBe(1090));
    live.stop();
  });

  it("joins events by their numbers", () => {
    const held = [event(1), event(2)];
    expect(withEvents(held, [event(2), event(3)]).map((e) => e.seq)).toEqual([1, 2, 3]);
    expect(withEvents(held, [event(1)])).toBe(held);
    expect(withEvents([], [event(5)]).map((e) => e.seq)).toEqual([5]);
  });
});
