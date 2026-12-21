import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AgentTerminal } from "../src/terminal/AgentTerminal";
import { bytesOfText, toBase64 } from "../src/terminal/keys";
import { screens, type TermScreen } from "../src/terminal/screen";
import { FakeSource, kernelOf, until } from "./speak_made_up";

vi.mock("../src/terminal/screen", () => ({ screens: { make: vi.fn() } }));

class Stream extends FakeSource {
  static CLOSED = 2;
  closed = false;
  constructor(readonly url: string) {
    super();
    streams.push(this);
  }
  override close() { this.closed = true; }
  screen(text: string, cols = 80) {
    this.tell("screen", { data: toBase64(bytesOfText(text)), cols, rows: 24 });
  }
  out(text: string) { this.tell("out", { data: toBase64(bytesOfText(text)) }); }
  interrupt() { this.onerror?.(new Event("error")); }
}

class Display implements TermScreen {
  constructor(readonly box: HTMLElement) {}
  readonly decoder = new TextDecoder();
  type: (bytes: Uint8Array) => void = () => {};
  onKeys(next: typeof this.type) { this.type = next; }
  offset = 0;
  distance = () => this.offset;
  scrollTo = vi.fn();
  focus = vi.fn();
  fit = vi.fn(() => ({ cols: 80, rows: 24 }));
  dispose = vi.fn();
  write = vi.fn((bytes: Uint8Array, done?: () => void) => {
    this.box.textContent += this.decoder.decode(bytes, { stream: true });
    if (done && delayed) pending.push(done);
    else done?.();
  });
}

let app: HTMLDivElement;
let delayed: boolean;
const pending: (() => void)[] = [];
const streams: Stream[] = [];
const displays: Display[] = [];
const positions = new Map<string, number>();
const refresh = vi.fn();
const resize = vi.fn();

function show(id: string, focus = 0) {
  render(<AgentTerminal id={id} focus={focus} positions={positions} refresh={refresh} />, app);
  expect(streams.filter(s => !s.closed)).toHaveLength(1);
  const stream = streams.at(-1)!;
  expect(stream.url).toBe("/session/" + encodeURIComponent(id) + "/stream");
  return stream;
}

beforeEach(() => {
  app = document.createElement("div");
  document.body.append(app);
  delayed = false;
  positions.clear();
  streams.length = displays.length = pending.length = 0;
  vi.clearAllMocks();
  kernelOf({ "POST /api/session/type": () => ({}) });
  vi.stubGlobal("EventSource", Stream);
  vi.stubGlobal("ResizeObserver", class {
    constructor(fit: () => void) { resize.mockImplementation(fit); }
    observe() {}
    disconnect() {}
  });
  vi.mocked(screens.make).mockImplementation(box => {
    const display = new Display(box);
    displays.push(display);
    return display;
  });
});

afterEach(() => {
  render(null, app);
  app.remove();
  vi.unstubAllGlobals();
});

describe("the agent terminal", () => {
  it("stops watching on an empty page and safely reuses the screen on return", async () => {
    const old = show("a");
    old.screen("start");
    await until("first screen", () => app.textContent === "start");
    render(<AgentTerminal focus={0} positions={positions} refresh={refresh} />, app);
    expect(old.closed).toBe(true);
    expect(app.textContent).toBe("");
    expect(streams).toHaveLength(1);
    old.out("stale");
    show("a").screen("start safely");
    await until("reattached", () => app.textContent === "start safely");
    expect(displays).toHaveLength(1);
  });

  it("starts streaming immediately, reuses only matching screens and appends the unseen suffix", async () => {
    const calls = kernelOf({ "POST /api/session/type": () => ({}) });
    const first = show("A");
    first.screen("first ");
    first.out("answer");
    await until("first output", () => app.textContent === "first answer");
    const a = displays[0]!;
    expect(screens.make).toHaveBeenCalledWith(a.box, 80, 24);
    a.offset = 6;
    const b = show("B");
    expect(first.closed).toBe(true);
    expect(a.box.isConnected).toBe(false);
    expect(app.textContent).not.toContain("first answer");
    b.screen("other");
    expect(displays).toHaveLength(2);
    first.out("stale");
    first.interrupt();
    first.tell("end", {});
    expect(app.textContent).toContain("other");
    const again = show("A");
    again.screen("first answer");
    expect(a.write).toHaveBeenCalledTimes(2);
    expect(a.scrollTo).toHaveBeenCalledWith(6);
    expect(a.focus).not.toHaveBeenCalled();
    expect(a.box.isConnected).toBe(true);
    expect(app.textContent).not.toContain("other");
    show("B").screen("other results");
    expect(new TextDecoder().decode(displays[1]!.write.mock.calls[1]![0])).toBe(" results");
    expect(displays).toHaveLength(2);
    expect(app.textContent).toContain("other results");
    a.type(bytesOfText("hidden key"));
    displays[1]!.type(bytesOfText("hello"));
    expect(calls.map(c => c.body)).toEqual([{ session: "B", data: toBase64(bytesOfText("hello")) }]);
    expect(refresh).not.toHaveBeenCalled();
  });

  it("retires partial writes, stale input, resize events and delayed focus across switches", async () => {
    const calls = kernelOf({ "POST /api/session/type": () => ({}) });
    delayed = true;
    show("A", 1).screen("still drawing");
    await until("pending screen", () => pending.length === 1);
    const a = displays[0]!;
    const send = a.type;
    const oldResize = resize.getMockImplementation()!;
    delayed = false;
    show("B").screen("current");
    send(bytesOfText("ignored"));
    oldResize();
    pending.shift()!();
    expect(a.focus).not.toHaveBeenCalled();
    expect(a.fit).not.toHaveBeenCalled();
    expect(a.dispose).toHaveBeenCalledOnce();
    expect(displays[1]!.focus).not.toHaveBeenCalled();
    expect(calls).toHaveLength(0);
    show("A", 2).screen("still drawing");
    expect(displays).toHaveLength(3);
    expect(displays[2]!.focus).toHaveBeenCalledOnce();
    expect(app.textContent).not.toContain("current");
  });

  it("drops queued keys and ignores old input failures after moving to another session", async () => {
    let reject!: () => void;
    const calls = kernelOf({ "POST /api/session/type": () => new Promise(resolve => {
      reject = () => resolve({ status: 409, body: { error: { code: "busy", message: "old session" } } });
    }) });
    show("A").screen("type here");
    await until("input enabled", () => !app.querySelector('[role="status"]'));
    const send = displays[0]!.type;
    send(bytesOfText("one"));
    send(bytesOfText("queued"));
    show("B").screen("fresh");
    reject();
    await new Promise(resolve => setTimeout(resolve, 0));
    expect(calls.map(c => c.body)).toEqual([{ session: "A", data: toBase64(bytesOfText("one")) }]);
    expect(refresh).not.toHaveBeenCalled();
    expect(app.textContent).toBe("fresh");
  });

  it("focuses a newly chosen session even when the focus counter is the same", async () => {
    show("A", 1).screen("first");
    await until("first session", () => app.textContent === "first");
    expect(displays[0]!.focus).toHaveBeenCalledOnce();
    show("B", 1).screen("second");
    expect(displays[1]!.focus).toHaveBeenCalledOnce();
  });

  it("does not take focus back after moving to the page while the first screen loads", async () => {
    delayed = true;
    show("A", 1).screen("drawn");
    await until("pending draw", () => pending.length === 1);
    show("A", 0);
    pending.shift()!();
    expect(displays[0]!.focus).not.toHaveBeenCalled();
    expect(streams).toHaveLength(1);
    show("A", 2);
    expect(displays[0]!.focus).toHaveBeenCalledOnce();
  });

  it("skips a full replay until the runner's byte history rolls over", async () => {
    const full = "x".repeat(256 * 1024);
    show("A").screen(full);
    await until("first draw", () => displays.length === 1);
    show("B").screen("second");
    const a = show("A");
    a.screen(full);
    expect(displays).toHaveLength(2);
    expect(displays[0]!.write).toHaveBeenCalledOnce();
    a.out("!");
    show("B").screen("second");
    expect(displays[0]!.dispose).toHaveBeenCalledOnce();
    show("A").screen(full.slice(1) + "!");
    expect(displays).toHaveLength(3);
    expect(displays[2]!.box.textContent).toHaveLength(full.length);
  });

  it("preserves a split character only for an exact continuation of the same session", async () => {
    const first = bytesOfText("A✓").subarray(0, 2);
    const partial = { data: toBase64(first), cols: 80, rows: 24 };
    show("A").tell("screen", partial);
    await until("partial draw", () => app.textContent === "A");
    show("B").screen("other");
    expect(displays[1]!.box.textContent).toBe("other");
    const again = show("A");
    again.screen("A✓");
    expect(displays[0]!.box.textContent).toBe("A✓");
    again.interrupt();
    again.tell("screen", partial);
    expect(displays[0]!.dispose).toHaveBeenCalledOnce();
    again.interrupt();
    again.screen("reset");
    expect(displays[2]!.dispose).toHaveBeenCalledOnce();
    expect(displays[3]!.box.textContent).toBe("reset");
  });

  it("starts a clean parser on truncation or a geometry change and bounds parked terminals", async () => {
    show("A").screen("original");
    await until("first terminal", () => displays.length === 1);
    show("B").screen("second");
    show("A").screen("replacement");
    expect(displays[0]!.dispose).toHaveBeenCalledOnce();
    expect(displays[2]!.box.textContent).toBe("replacement");
    show("B").screen("second", 99);
    expect(displays[1]!.dispose).toHaveBeenCalledOnce();
    show("C").screen("third");
    show("D").screen("fourth");
    expect(displays[2]!.dispose).toHaveBeenCalledOnce();
    render(null, app);
    expect(streams.every(s => s.closed)).toBe(true);
    for (const display of displays) expect(display.dispose).toHaveBeenCalledOnce();
  });

  it("reconnects from a fresh screen and reports unreadable output until an explicit retry", async () => {
    const calls = kernelOf({ "POST /api/session/type": () => ({}) });
    const stream = show("A");
    stream.screen("here");
    await until("ready", () => !app.querySelector('[role="status"]'));
    const view = displays[0]!;
    view.fit.mockReturnValue({ cols: 100, rows: 24 });
    resize();
    resize();
    expect(calls.map(c => c.body)).toEqual([{ session: "A", cols: 100, rows: 24 }]);
    stream.interrupt();
    view.type(bytesOfText("ignored"));
    stream.out("not a screen");
    stream.screen("here again", 100);
    expect(view.box.textContent).toBe("here again");
    expect(displays).toHaveLength(1);
    expect(calls).toHaveLength(1);
    stream.tell("out", { data: "*" });
    await until("read error", () => !!app.querySelector('[role="alert"]'));
    expect(stream.closed).toBe(true);
    expect(refresh).toHaveBeenCalledOnce();
    app.querySelector("button")!.click();
    await until("new stream", () => streams.length === 2);
    streams[1]!.screen("back");
    await until("reattached", () => app.textContent === "back");
    expect(app.querySelector('[role="alert"]')).toBeNull();
  });

  it("allows a retry after the browser refuses a stream", async () => {
    vi.stubGlobal("EventSource", class { constructor() { throw new Error(); } });
    render(<AgentTerminal id="A" positions={positions} focus={0} refresh={refresh} />, app);
    await until("attach error", () => !!app.querySelector('[role="alert"]'));
    vi.stubGlobal("EventSource", Stream);
    app.querySelector("button")!.click();
    await until("stream", () => streams.length === 1);
    streams[0]!.screen("working");
    await until("attached", () => app.textContent === "working");
  });
});
