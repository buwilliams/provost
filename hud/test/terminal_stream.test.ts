// The terminal's output on its way to xterm: bytes stay bytes, a character cut across two events is drawn whole,
// the kernel's screen comes first at every connection, `end` closes the stream, a refused stream asks why.

import { Terminal } from "@xterm/xterm";
import { describe, expect, it, vi } from "vitest";
import { fromBase64, startStream, terminalAddress } from "../src/terminal/stream";
import type { Screen, Source, StreamOptions } from "../src/terminal/stream";
import { toBase64 } from "../src/terminal/keys";

class FakeSource implements Source {
  listeners = new Map<string, (event: MessageEvent) => void>();
  onopen: ((event: Event) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  readyState = 1;
  closed = false;
  addEventListener(type: string, listener: (event: MessageEvent) => void): void {
    this.listeners.set(type, listener);
  }
  close(): void {
    this.closed = true;
    this.readyState = 2;
  }
  say(type: string, data: unknown): void {
    this.listeners.get(type)!({ data: typeof data === "string" ? data : JSON.stringify(data) } as MessageEvent);
  }
  drop(closed: boolean): void {
    this.readyState = closed ? 2 : 0;
    this.onerror?.({} as Event);
  }
}

const TOP = { working_copy: "/srv/provost/work/lantern/line-1", line: 1, branch: "main", pushed_only: false, runs_at_work: [], of_run: null, idle_minutes: 30, deploy_soon: false };
const b64 = (bytes: number[]) => toBase64(new Uint8Array(bytes));

function listening(over: Partial<StreamOptions> = {}) {
  const sources: FakeSource[] = [];
  const got = { screens: [] as Screen[], out: [] as Uint8Array[], tops: [] as unknown[], ends: [] as string[], live: [] as boolean[], unreadable: [] as string[] };
  const stream = startStream({
    open: () => {
      const source = new FakeSource();
      sources.push(source);
      return source;
    },
    screen: (screen) => got.screens.push(screen),
    out: (bytes) => got.out.push(bytes),
    top: (top) => got.tops.push(top),
    end: (how) => got.ends.push(how),
    live: (on) => got.live.push(on),
    refused: async () => true,
    unreadable: (what) => got.unreadable.push(what),
    ...over,
  });
  return { sources, got, stream };
}

describe("the terminal's stream", () => {
  it("is asked for at the run's address with its Product", () => {
    expect(terminalAddress("lantern", "RUN-12")).toBe("/terminal/RUN-12/stream?product=lantern");
  });

  it("gives the screen and each `out` as bytes, exactly as they were sent", () => {
    const { sources, got } = listening();
    sources[0]!.say("screen", { cols: 100, rows: 30, data: b64([0x68, 0x69, 0xe2]), ended: false, top: TOP });
    sources[0]!.say("out", { data: b64([0x9d, 0xaf, 0x00, 0xff]) });
    expect(got.screens.length).toBe(1);
    expect([got.screens[0]!.cols, got.screens[0]!.rows, got.screens[0]!.ended]).toEqual([100, 30, false]);
    expect(got.screens[0]!.bytes).toBeInstanceOf(Uint8Array);
    expect([...got.screens[0]!.bytes]).toEqual([0x68, 0x69, 0xe2]);
    expect(got.out[0]).toBeInstanceOf(Uint8Array);
    expect([...got.out[0]!]).toEqual([0x9d, 0xaf, 0x00, 0xff]);
    expect(got.live).toEqual([true]);
  });

  it("draws the whole character when its bytes come in two events (xterm puts the bytes together)", async () => {
    const terminal = new Terminal({ cols: 40, rows: 5, allowProposedApi: true });
    const { sources } = listening({ screen: (screen) => terminal.write(screen.bytes), out: (bytes) => terminal.write(bytes) });
    const whole = new TextEncoder().encode("né ❯ 語");
    // Cut inside "é", inside "❯" and inside "語".
    const cuts = [2, 5, 9];
    let from = 0;
    const parts = [...cuts, whole.length].map((to) => {
      const part = whole.subarray(from, to);
      from = to;
      return part;
    });
    sources[0]!.say("screen", { cols: 40, rows: 5, data: toBase64(parts[0]!), ended: false, top: TOP });
    for (const part of parts.slice(1)) sources[0]!.say("out", { data: toBase64(part) });
    await new Promise<void>((done) => terminal.write("", done));
    expect(terminal.buffer.active.getLine(0)!.translateToString(true)).toBe("né ❯ 語");
    terminal.dispose();
  });

  it("the same bytes read one event at a time as text would be cut: that is why bytes are passed", () => {
    const whole = new TextEncoder().encode("❯");
    const cut = new TextDecoder().decode(whole.subarray(0, 1)) + new TextDecoder().decode(whole.subarray(1));
    expect(cut).not.toBe("❯");
    const kept = new TextDecoder();
    expect(kept.decode(fromBase64(toBase64(whole.subarray(0, 1))), { stream: true }) + kept.decode(fromBase64(toBase64(whole.subarray(1))), { stream: true })).toBe("❯");
  });

  it("tells the top line when it changes", () => {
    const { sources, got } = listening();
    sources[0]!.say("top", { ...TOP, runs_at_work: ["RUN-7"] });
    expect(got.tops).toEqual([{ ...TOP, runs_at_work: ["RUN-7"] }]);
  });

  it("on `end` says how, closes the stream, and does not open it again", async () => {
    vi.useFakeTimers();
    const { sources, got } = listening();
    sources[0]!.say("end", { how: "idle" });
    expect(got.ends).toEqual(["idle"]);
    expect(sources[0]!.closed).toBe(true);
    sources[0]!.drop(true);
    await vi.advanceTimersByTimeAsync(10000);
    expect(sources.length).toBe(1);
    vi.useRealTimers();
  });

  it("when the stream drops says not live, and the screen of the new connection says live again", () => {
    const { sources, got } = listening();
    sources[0]!.say("screen", { cols: 80, rows: 24, data: "", ended: false, top: TOP });
    sources[0]!.drop(false);
    expect(got.live).toEqual([true, false]);
    // EventSource connected again by itself: the kernel sends its screen afresh.
    sources[0]!.say("screen", { cols: 80, rows: 24, data: b64([0x41]), ended: false, top: TOP });
    expect(got.live).toEqual([true, false, true]);
    expect(got.screens.length).toBe(2);
    expect(sources.length).toBe(1);
  });

  it("when the kernel refused it outright asks why, and opens a new one only if told to", async () => {
    vi.useFakeTimers();
    const refused = vi.fn(async () => true);
    const first = listening({ refused });
    first.sources[0]!.drop(true);
    await vi.advanceTimersByTimeAsync(3100);
    expect(refused).toHaveBeenCalledTimes(1);
    expect(first.sources.length).toBe(2);

    const no = vi.fn(async () => false);
    const second = listening({ refused: no });
    second.sources[0]!.drop(true);
    await vi.advanceTimersByTimeAsync(10000);
    expect(no).toHaveBeenCalledTimes(1);
    expect(second.sources.length).toBe(1);
    vi.useRealTimers();
  });

  it("opens nothing after it is stopped", async () => {
    vi.useFakeTimers();
    const { sources, stream } = listening();
    sources[0]!.drop(true);
    stream.stop();
    await vi.advanceTimersByTimeAsync(10000);
    expect(sources.length).toBe(1);
    expect(sources[0]!.closed).toBe(true);
    vi.useRealTimers();
  });

  it("says so when an event cannot be read, and writes nothing of it", () => {
    const { sources, got } = listening();
    sources[0]!.say("out", "{not json");
    sources[0]!.say("out", { data: "***not base64***" });
    sources[0]!.say("out", { data: 7 });
    expect(got.out).toEqual([]);
    expect(got.unreadable).toEqual(["out", "out", "out"]);
  });
});
