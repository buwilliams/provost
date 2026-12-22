import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Since } from "../src/api";
import { hearLive, startLive, holdPageRefresh } from "../src/live";
import type { LiveView, Source } from "../src/live";

/** A stream a test drives by hand. */
class FakeSource implements Source {
  onopen: ((event: Event) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  readyState = 1;
  closed = false;
  private heard = new Map<string, (event: MessageEvent) => void>();
  addEventListener(type: string, listener: (event: MessageEvent) => void): void {
    this.heard.set(type, listener);
  }
  close(): void {
    this.closed = true;
  }
  say(type: string, data: unknown): void {
    this.heard.get(type)?.({ data: typeof data === "string" ? data : JSON.stringify(data) } as MessageEvent);
  }
  drop(forGood = false): void {
    this.readyState = forGood ? 2 : 0;
    this.onerror?.(new Event("error"));
  }
}

interface Rig {
  sources: FakeSource[];
  again: ReturnType<typeof vi.fn>;
  since: ReturnType<typeof vi.fn>;
  live: boolean[];
  view: LiveView;
  stop(): void;
  rest(): void;
  wake(): void;
}

function rig(view: LiveView, sinceAnswer: Since | Error = { product: "lantern", change: 0, gap: false, changes: [] }): Rig {
  const sources: FakeSource[] = [];
  const again = vi.fn();
  const since = vi.fn(async () => {
    if (sinceAnswer instanceof Error) throw sinceAnswer;
    return sinceAnswer;
  });
  const live: boolean[] = [];
  const r: Rig = { sources, again, since, live, view, stop: () => {}, rest: () => {}, wake: () => {} };
  const started = startLive({
    open: () => {
      const source = new FakeSource();
      sources.push(source);
      return source;
    },
    view: () => r.view,
    again,
    since,
    live: (on) => live.push(on),
  });
  r.stop = () => started.stop();
  r.rest = () => started.rest();
  r.wake = () => started.wake();
  return r;
}

const AT_LANTERN: LiveView = { product: "lantern", every: false, products: false };
const AT_GLANCE: LiveView = { product: null, every: true, products: true };
const change = (product: string, n: number) => ({ product, n, line: 1, command: "feature status", things: ["FEA-9"] });
const settle = () => vi.advanceTimersByTimeAsync(0);

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date(Date.UTC(2026, 2, 21, 12, 0)));
});
afterEach(() => {
  vi.useRealTimers();
});

describe("the live stream", () => {
  it("is live once the kernel says hello", () => {
    const r = rig(AT_LANTERN);
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    expect(r.live).toEqual([true]);
    expect(r.again).not.toHaveBeenCalled();
    r.stop();
    expect(r.sources[0]!.closed).toBe(true);
  });

  it("reads the page again, once, when hello says a newer Provost is ready", () => {
    const r = rig(AT_LANTERN);
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 }, update: "0.2.0" });
    expect(r.again).toHaveBeenCalledTimes(1);
    expect(r.live).toEqual([true]);
    // The stream opened again says the same version: nothing more is read for it.
    vi.advanceTimersByTime(1000);
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 }, update: "0.2.0" });
    expect(r.again).toHaveBeenCalledTimes(1);
    r.stop();
  });

  it("reads the page again on a change for the Product in view, and not for another", () => {
    const r = rig(AT_LANTERN);
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142, quill: 1 } });
    r.sources[0]!.say("change", change("quill", 2));
    expect(r.again).not.toHaveBeenCalled();
    r.sources[0]!.say("change", change("lantern", 143));
    expect(r.again).toHaveBeenCalledTimes(1);
    r.stop();
  });

  it("does not re-read the page being removed when deletion reaches the stream first", () => {
    const r = rig(AT_LANTERN);
    const source = r.sources[0]!;
    source.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    const release = holdPageRefresh();
    try {
      source.say("change", change("lantern", 143));
      expect(r.again).not.toHaveBeenCalled();
    } finally {
      release();
    }
    source.say("change", change("lantern", 144));
    vi.advanceTimersByTime(250);
    expect(r.again).toHaveBeenCalledTimes(1);
    r.stop();
  });

  it("reads again on a change to any Product at the glance", () => {
    const r = rig(AT_GLANCE);
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142, quill: 1 } });
    r.sources[0]!.say("change", change("quill", 2));
    expect(r.again).toHaveBeenCalledTimes(1);
    r.stop();
  });

  it("reads again at most once every 250 ms, and never loses the last change", async () => {
    const r = rig(AT_LANTERN);
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    r.sources[0]!.say("change", change("lantern", 143));
    r.sources[0]!.say("change", change("lantern", 144));
    r.sources[0]!.say("change", change("lantern", 145));
    expect(r.again).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(249);
    expect(r.again).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1);
    expect(r.again).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(1000);
    expect(r.again).toHaveBeenCalledTimes(2);
    r.stop();
  });

  it("reads again when the record of the Product in view changes, and not another's", () => {
    const r = rig(AT_LANTERN);
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142, quill: 1 } });
    r.sources[0]!.say("record", { product: "quill" });
    expect(r.again).not.toHaveBeenCalled();
    r.sources[0]!.say("record", { product: "lantern" });
    expect(r.again).toHaveBeenCalledTimes(1);
    r.stop();
  });

  it("reads again on 'products' at the glance and the tokens page only", () => {
    const below = rig(AT_LANTERN);
    below.sources[0]!.say("products", {});
    expect(below.again).not.toHaveBeenCalled();
    below.stop();
    const tokens = rig({ product: null, every: false, products: true });
    tokens.sources[0]!.say("products", {});
    expect(tokens.again).toHaveBeenCalledTimes(1);
    tokens.stop();
  });

  it("says 'not live' when the stream drops, then catches up by `since` from the newest change it had seen", async () => {
    const r = rig(AT_LANTERN, { product: "lantern", change: 146, gap: false, changes: [{ n: 146, line: 1, command: "feature status", things: ["FEA-9"] }] });
    const stream = r.sources[0]!;
    stream.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    stream.say("change", change("lantern", 143));
    await vi.advanceTimersByTimeAsync(1000);
    expect(r.again).toHaveBeenCalledTimes(1);

    stream.drop();
    expect(r.live).toEqual([true, false]);
    expect(r.sources.length).toBe(1); // EventSource connects again by itself

    stream.say("hello", { provost: "provost-dev", products: { lantern: 146 } });
    await settle();
    expect(r.since).toHaveBeenCalledWith("lantern", 143);
    expect(r.again).toHaveBeenCalledTimes(2);
    expect(r.live).toEqual([true, false, true]);
    r.stop();
  });

  it("reads nothing again after a drop when nothing changed meanwhile, or only another Product did", async () => {
    const r = rig(AT_LANTERN);
    const stream = r.sources[0]!;
    stream.say("hello", { provost: "provost-dev", products: { lantern: 142, quill: 1 } });
    stream.drop();
    stream.say("hello", { provost: "provost-dev", products: { lantern: 142, quill: 5 } });
    await settle();
    expect(r.since).not.toHaveBeenCalled();
    expect(r.again).not.toHaveBeenCalled();
    expect(r.live).toEqual([true, false, true]);
    r.stop();
  });

  it("reads everything again when `since` says the numbers jumped, or cannot be asked", async () => {
    const gap = rig(AT_LANTERN, { product: "lantern", change: 9, gap: true, changes: [] });
    gap.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    gap.sources[0]!.drop();
    gap.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 9 } });
    await settle();
    expect(gap.again).toHaveBeenCalledTimes(1);
    gap.stop();

    const failed = rig(AT_LANTERN, new Error("the kernel could not be reached"));
    failed.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    failed.sources[0]!.drop();
    failed.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 150 } });
    await settle();
    expect(failed.again).toHaveBeenCalledTimes(1);
    expect(failed.live).toEqual([true, false, true]);
    failed.stop();
  });

  it("does not read again after a drop when `since` holds no change for him", async () => {
    const r = rig(AT_LANTERN, { product: "lantern", change: 143, gap: false, changes: [] });
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    r.sources[0]!.drop();
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 143 } });
    await settle();
    expect(r.since).toHaveBeenCalledWith("lantern", 142);
    expect(r.again).not.toHaveBeenCalled();
    r.stop();
  });

  it("at the glance, reads again after a drop when any Product moved or one was made or deleted", async () => {
    const moved = rig(AT_GLANCE);
    moved.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142, quill: 1 } });
    moved.sources[0]!.drop();
    moved.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142, quill: 2 } });
    await settle();
    expect(moved.again).toHaveBeenCalledTimes(1);
    expect(moved.since).not.toHaveBeenCalled();
    moved.stop();

    const deleted = rig(AT_GLANCE);
    deleted.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142, quill: 1 } });
    deleted.sources[0]!.drop();
    deleted.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    await settle();
    expect(deleted.again).toHaveBeenCalledTimes(1);
    deleted.stop();
  });

  it("opens a new stream when the kernel closed this one for good, and does the page's read so a sign-in is asked for", async () => {
    const r = rig(AT_LANTERN);
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    r.sources[0]!.drop(true);
    expect(r.live).toEqual([true, false]);
    expect(r.again).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(3000);
    expect(r.sources.length).toBe(2);
    r.sources[1]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    await settle();
    expect(r.live).toEqual([true, false, true]);
    r.stop();
  });

  it("treats an event it cannot read as a change, and reads again", () => {
    const r = rig(AT_LANTERN);
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    r.sources[0]!.say("change", "{not json");
    expect(r.again).toHaveBeenCalledTimes(1);
    r.stop();
  });

  it("closes the stream while the page is hidden and catches up when it is shown again", async () => {
    const r = rig(AT_LANTERN, { product: "lantern", change: 144, gap: false, changes: [{ n: 143, line: 1, command: "reply", things: ["SAY-9"] }] });
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    const heard: boolean[] = [];
    const unlisten = hearLive((on) => heard.push(on));
    // Hidden: the one connection is given back, and nothing is opened or read meanwhile.
    r.rest();
    expect(r.sources[0]!.closed).toBe(true);
    r.rest();
    await vi.advanceTimersByTimeAsync(10000);
    expect(r.sources.length).toBe(1);
    expect(r.again).not.toHaveBeenCalled();
    // Shown: one new stream; its hello is compared with what is held, and what was missed is read.
    r.wake();
    r.wake();
    expect(r.sources.length).toBe(2);
    r.sources[1]!.say("hello", { provost: "provost-dev", products: { lantern: 144 } });
    await settle();
    expect(r.since).toHaveBeenCalledWith("lantern", 142);
    expect(r.again).toHaveBeenCalledTimes(1);
    // The conversation refreshes on a reconnect. Hiding the tab is not a connection error.
    expect(heard).toEqual([true, false, true]);
    expect(r.live).not.toContain(false);
    unlisten();
    r.stop();
  });

  it("keeps listeners offline when an earlier catch-up finishes while the page is hidden again", async () => {
    const r = rig(AT_LANTERN);
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    const heard: boolean[] = [];
    const unlisten = hearLive((on) => heard.push(on));
    r.rest();
    r.wake();
    r.sources[1]!.say("hello", { provost: "provost-dev", products: { lantern: 143 } });
    r.rest();
    await settle();
    expect(heard.at(-1)).toBe(false);
    r.wake();
    r.sources[2]!.say("hello", { provost: "provost-dev", products: { lantern: 144 } });
    await settle();
    expect(heard.slice(-2)).toEqual([false, true]);
    unlisten();
    r.stop();
  });

  it("opens no second stream when the page is hidden while one was to be opened again", async () => {
    const r = rig(AT_LANTERN);
    r.sources[0]!.say("hello", { provost: "provost-dev", products: { lantern: 142 } });
    r.sources[0]!.drop(true);
    r.rest();
    await vi.advanceTimersByTimeAsync(5000);
    expect(r.sources.length).toBe(1);
    r.wake();
    expect(r.sources.length).toBe(2);
    r.stop();
  });
});
