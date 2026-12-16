import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Session } from "../src/api";
import { Shell } from "../src/frame/Shell";
import { EnterSession, belongs, runHref, sessionHref } from "../src/frame/SessionDock";
import { current, go, listen } from "../src/router";
import { bytesOfText, toBase64 } from "../src/terminal/keys";
import { screens } from "../src/terminal/screen";
import { featurePlace, productPlace } from "./pages_made_up";
import { FakeSource, conversation, kernelOf, until } from "./speak_made_up";

vi.mock("../src/terminal/screen", () => ({ screens: { make: vi.fn() } }));

const session: Session = {
  id: "session-1", kind: "agent", title: "Comments", state: "idle", live: true,
  product: "lantern", line: 2, thing: "FEA-8", updated_ms: 100, run: "RUN-2", runs: ["RUN-1", "RUN-2"],
};

let app: HTMLElement;
let requests: Session[];
let release: () => void;
let write: (bytes: Uint8Array) => void;
let output: string;
const listeners: Stream[] = [];
class Stream extends FakeSource {
  static CLOSED = 2;
  closed = false;
  constructor(readonly url: string) {
    super();
    listeners.push(this);
  }
  override close() { this.closed = true; }
  screen() {
    this.tell("screen", { cols: 99, rows: 10, data: toBase64(bytesOfText("Hello")) });
  }
}

beforeEach(() => {
  app = document.createElement("div");
  document.body.append(app);
  requests = [];
  output = "";
  listeners.length = 0;
  vi.stubGlobal("EventSource", Stream);
  vi.mocked(screens.make).mockImplementation(() => ({
    reset: () => { output = ""; },
    resize: vi.fn(),
    write: (bytes, done) => { output += new TextDecoder().decode(bytes); done?.(); },
    fit: () => ({ cols: 101, rows: 24 }),
    onKeys: listener => { write = listener; },
    focus: vi.fn(), dispose: vi.fn(), scrollTo: vi.fn(), distance: () => 0,
  }));
});

afterEach(() => {
  release?.();
  render(null, app);
  app.remove();
  localStorage.clear();
  sessionStorage.clear();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const feature = "/p/lantern/f/FEA-8?v=2";

function draw(address = feature) {
  window.history.replaceState(null, "", address);
  const calls = kernelOf({
    "GET /api/sessions": () => ({ sessions: requests }),
    "GET /api/conversation": () => conversation([]),
    "POST /api/session/open": ({ body }) => {
      const entry = { ...session, id: String(body?.session ?? session.id),
        view_run: typeof body?.view_run === "string" ? body.view_run : undefined,
        thing: typeof body?.thing === "string" ? body.thing : (!body?.view_run ? session.thing : undefined) };
      requests = [entry];
      return entry;
    },
    "POST /api/session/type": () => ({}),
  });
  function redraw() {
    const route = current();
    const { frame } = route.name === "feature" ? featurePlace() : productPlace();
    render(<Shell frame={{ ...frame, line: route.line ?? 1, sessions: true }}
      route={route} live out={null} into={null}>
      <div id="content">Existing page</div>
      {route.name === "run" && <EnterSession run={route.thing!} product={route.product!} />}
    </Shell>, app);
  }
  release = listen(redraw);
  redraw();
  return calls;
}

const button = (selector: string) => app.querySelector<HTMLButtonElement>(selector)!;

describe("native agent sessions", () => {
  it("starts only on request and uses the Feature, Variation and active Run", async () => {
    const calls = draw();
    await until("sessions", () => calls.some(c => c.path === "/api/sessions"));
    expect(calls.filter(c => c.method === "POST")).toHaveLength(0);
    expect(listeners).toHaveLength(0);
    button(".sessionTab button").click();
    await until("session", () => listeners.length === 1);
    expect(calls.find(c => c.path === "/api/session/open")?.body).toEqual({
      product: "lantern", thing: "FEA-8", line: 2, cols: 100, rows: 20,
    });
    expect(listeners[0]?.url).toBe("/session/session-1/stream");
    const stream = listeners[0]!;
    stream.screen();
    stream.tell("out", { data: toBase64(bytesOfText(" there")) });
    expect(output).toBe("Hello there");
    write(bytesOfText("hello\r"));
    await until("keystrokes", () => calls.filter(c => c.path === "/api/session/type").length === 2);
    expect(calls.filter(c => c.path === "/api/session/type").map(c => c.body)).toEqual([
      { session: session.id, cols: 101, rows: 24 },
      { session: session.id, data: toBase64(bytesOfText("hello\r")) },
    ]);
    expect(app.querySelector(".sessionRun")?.getAttribute("href")).toBe("/p/lantern/run/RUN-2?v=2");
    button(".detach").click();
    await until("detached", () => stream.closed);
    expect(calls.filter(c => c.method === "POST")).toHaveLength(3);
    expect(app.querySelector(".allSessions option:last-child")?.getAttribute("value")).toBe(session.id);
  });

  it("attaches to the same worker when selecting a tab or entering its Run and keeps folding independent", async () => {
    requests = [{ ...session, kind: "work", state: "running" }];
    const calls = draw("/p/lantern");
    await until("tabs", () => app.querySelectorAll(".sessionTab").length === 2);
    expect(listeners).toHaveLength(0);
    button(".sessionTab:nth-child(2) button").click();
    await until("worker", () => listeners.length === 1);
    expect(current().address).toBe(feature);
    button('[aria-label="Show HUD"]').click();
    await until("hidden", () => listeners[0]?.closed ?? false);
    go("/p/lantern/run/RUN-2?v=2");
    button("#space .main button").click();
    await until("reconnected", () => listeners.length === 2);
    expect(current().address).toBe("/p/lantern/run/RUN-2?v=2");
    expect(listeners[1]?.url).toBe(listeners[0]?.url);
    expect(calls.filter(c => c.method === "POST")).toHaveLength(0);
    expect(app.querySelector("#content")).toBeTruthy();
  });

  it("restores the selected saved conversation only on demand and requests a new one with +", async () => {
    requests = [{ ...session, live: false, id: "old" }];
    const calls = draw();
    await until("saved session", () => !!app.querySelector(".allSessions"));
    expect(listeners.length).toBe(0);
    const select = app.querySelector<HTMLSelectElement>(".allSessions")!;
    select.value = "old";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    await until("open", () => listeners.length === 1);
    expect(calls.find(c => c.method === "POST")?.body).toEqual({ session: "old", cols: 100, rows: 20 });
    button(".newSession").click();
    await until("new", () => listeners.length === 2);
    expect(calls.filter(c => c.method === "POST").at(-1)?.body?.fresh).toBe(true);
  });

  it("matches Runs in the same Product and line only, including older requests", () => {
    expect(belongs(session, { product: "lantern", line: 2, run: "RUN-1" })).toBe(true);
    expect(belongs(session, { product: "lantern", line: 3, run: "RUN-2" })).toBe(false);
    const worker: Session = { ...session, kind: "work", thing: "TSK-2", features: ["FEA-8", "FEA-13"] };
    expect(belongs(worker, { product: "lantern", thing: "FEA-13", line: 2 })).toBe(true);
    expect(belongs(worker, { product: "lantern", thing: "FEA-13", line: 3 })).toBe(false);
    expect(belongs(session, { product: "other", line: 2, run: "RUN-2" })).toBe(false);
    expect(sessionHref(session)).toBe(feature);
    expect(runHref({ ...session, product: undefined }, "RUN-1")).toBe("/agent-runs/RUN-1");
  });

  it("supports keyboard resize, focus and a mobile HUD switch with the same session", async () => {
    requests = [session];
    draw();
    await until("split", () => !!app.querySelector(".sessionGrip"));
    const grip = button(".sessionGrip");
    const before = Number(grip.getAttribute("aria-valuenow"));
    grip.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }));
    await until("resize", () => Number(grip.getAttribute("aria-valuenow")) > before);
    expect(app.querySelector<HTMLElement>("#sessionDock")?.style.height).toBe((before + 16) + "px");
    button('[aria-label="Expand session"]').click();
    await until("full", () => !!app.querySelector("#sessionDock.full"));
    button('[aria-label="Show both"]').click();
    await until("split again", () => !!app.querySelector("#sessionDock.split"));
    vi.spyOn(window, "innerWidth", "get").mockReturnValue(390);
    window.dispatchEvent(new Event("resize"));
    await until("small", () => !!app.querySelector("#sessionDock.full"));
    button('[aria-label="Show HUD"]').click();
    await until("HUD", () => !!app.querySelector("#sessionDock.compact"));
    expect(app.querySelector(".sessionTab button")).toBeTruthy();
  });

  it("offers a contextual agent on a Run without a live terminal and never retries its work", async () => {
    requests = [{ ...session, kind: "work", run: "RUN-11", live: false }];
    const calls = draw("/p/lantern/run/RUN-11?v=2");
    await until("sessions", () => calls.some(c => c.path === "/api/sessions"));
    expect(app.querySelector("#space .main button")).toBeNull();
    expect(current().address).toBe("/p/lantern/run/RUN-11?v=2");
    button(".sessionTab button").click();
    await until("context", () => listeners.length === 1);
    const opens = calls.filter(c => c.method === "POST");
    expect(opens.map(c => c.body)).toEqual([
      { view_run: "RUN-11", product: "lantern", line: 2, cols: 100, rows: 20 },
    ]);
    expect(app.querySelector(".sessionMessage[role=alert]")).toBeNull();
    expect(sessionHref({ ...session, view_run: "RUN-11" })).toBe("/p/lantern/run/RUN-11?v=2");
  });

  it("keeps Emergency stop in the breadcrumb and exposes its page even when the agent filled the window", async () => {
    requests = [session];
    const calls = draw();
    await until("split", () => !!app.querySelector(".sessionGrip"));
    button('[aria-label="Expand session"]').click();
    await until("expanded", () => !!app.querySelector("#sessionDock.full"));
    button(".crumbs summary").click();
    await until("global stop", () => !!app.querySelector('.crumbs a[href="/emergency-stop"]'));
    go("/emergency-stop");
    await until("HUD", () => !!app.querySelector("#sessionDock.compact"));
    expect(app.querySelector("#content")).toBeTruthy();
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("keeps requests and Sources available while the terminal is detached", async () => {
    requests = [session];
    const calls = draw();
    await until("connected", () => listeners.length === 1);
    button(".sessionActions button").click();
    await until("hidden", () => listeners[0]?.closed ?? false);
    expect(app.querySelector("#talk:not(.folded) textarea")).toBeTruthy();
    expect(app.querySelector('.sessionActions a[href*="sources=add"]')?.getAttribute("href")).toBe(feature + "&sources=add");
    expect(calls.every(c => c.method === "GET")).toBe(true);
    button(".sessionTab button").click();
    await until("same session", () => listeners.length === 2);
    expect(listeners[1]?.url).toBe(listeners[0]?.url);
  });
});
