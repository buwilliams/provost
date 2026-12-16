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

function draw(address = feature, opening?: Promise<void>) {
  window.history.replaceState(null, "", address);
  const calls = kernelOf({
    "GET /api/sessions": () => ({ sessions: requests }),
    "GET /api/conversation": () => conversation([]),
    "POST /api/session/open": async ({ body }) => {
      await opening;
      const entry = { ...session, id: String(body?.session ?? session.id),
        view_run: typeof body?.view_run === "string" ? body.view_run : undefined,
        thing: typeof body?.thing === "string" ? body.thing : (!body?.view_run ? session.thing : undefined) };
      requests = [...requests.filter(row => row.id !== entry.id), entry];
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
const toggle = () => button("#where .t-fold");
const tabs = () => [...app.querySelectorAll<HTMLButtonElement>('.sessionTabs [role="tab"]')];
const inertPage = () => {
  const page = app.querySelector<HTMLElement>("#space")!;
  return page.hasAttribute("inert") || !!page.inert;
};
const arrow = () => app.querySelector<HTMLElement>("#where .agentJump summary")!;
const action = (label: string) => [...app.querySelectorAll<HTMLButtonElement>(".agentMenu > button")]
  .find(b => b.textContent === label)!;
async function openMenu() {
  arrow().click();
  await until("Agent menu", () => !!app.querySelector("#where .agentMenu"));
}

describe("native agent sessions", () => {
  it("starts only on request and uses the Feature, Variation and active Run", async () => {
    const calls = draw();
    await until("sessions", () => calls.some(c => c.path === "/api/sessions"));
    expect(calls.filter(c => c.method === "POST")).toHaveLength(0);
    expect(listeners).toHaveLength(0);
    expect(tabs()).toHaveLength(0);
    expect(toggle().getAttribute("aria-expanded")).toBe("false");
    toggle().click();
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
    expect(app.querySelector("#where .sessionRun")?.getAttribute("href")).toBe("/p/lantern/run/RUN-2?v=2");
    expect(tabs()).toHaveLength(1);
    expect(tabs()[0]?.getAttribute("aria-selected")).toBe("true");
    await openMenu();
    expect([...app.querySelectorAll('.agentMenu [aria-label="Runs in this session"] a')].map(a => a.getAttribute("href")))
      .toEqual(["/p/lantern/run/RUN-2?v=2", "/p/lantern/run/RUN-1?v=2"]);
    button(".agentMenu .detach").click();
    await until("detached", () => stream.closed);
    expect(calls.filter(c => c.method === "POST")).toHaveLength(3);
    expect(app.querySelector(".agentMenu")).toBeNull();
    await openMenu();
    const detached = button('.agentMenu [aria-label="Other sessions"] button');
    expect(detached.textContent).toContain(session.title);
    detached.click();
    await until("reattached", () => listeners.length === 2);
    expect(listeners[1]?.url).toBe(stream.url);
    expect(calls.filter(c => c.method === "POST")).toHaveLength(3);
  });

  it("keeps the record visible when a session finishes opening after the user returns", async () => {
    let finish!: () => void;
    draw(feature, new Promise<void>(resolve => { finish = resolve; }));
    toggle().click();
    await until("opening", () => !!app.querySelector("#sessionDock.full"));
    toggle().click();
    await until("back", () => !inertPage());
    finish();
    await until("available in the header", () => !!app.querySelector("#where .sessionRun"));
    expect(inertPage()).toBe(false);
    expect(listeners).toHaveLength(0);
  });

  it("uses the breadcrumb menu's keyboard controls and opens only one header menu at a time", async () => {
    const calls = draw();
    const trigger = arrow();
    trigger.focus();
    trigger.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    await until("first Agent action", () => document.activeElement === action("New session here"));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await until("Agent menu closed", () => !app.querySelector(".agentMenu"));
    expect(document.activeElement).toBe(trigger);
    await openMenu();
    button(".crumbs summary").click();
    await until("Products menu", () => !!app.querySelector(".crumbs .jumpPanel"));
    expect(trigger.getAttribute("aria-expanded")).toBe("false");
    await openMenu();
    expect(app.querySelector(".crumbs .jumpPanel")).toBeNull();
    expect(listeners).toHaveLength(0);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("leaves focus in the Agent menu when the terminal finishes connecting", async () => {
    draw();
    toggle().click();
    await until("connecting", () => listeners.length === 1);
    await openMenu();
    action("Requests").focus();
    listeners[0]!.screen();
    expect(output).toBe("Hello");
    expect(vi.mocked(screens.make).mock.results.at(-1)?.value.focus).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(action("Requests"));
  });

  it("attaches to the same worker from the Agent menu or its Run and keeps folding independent", async () => {
    requests = [{ ...session, kind: "work", state: "running" }];
    const calls = draw("/p/lantern");
    await openMenu();
    await until("worker listed", () => !!app.querySelector(".sessionChoice"));
    expect(listeners).toHaveLength(0);
    button(".sessionChoice button").click();
    await until("worker", () => listeners.length === 1);
    expect(current().address).toBe(feature);
    expect(app.querySelector("#sessionDock.full")).toBeTruthy();
    expect(inertPage()).toBe(true);
    toggle().click();
    await until("hidden", () => listeners[0]?.closed ?? false);
    go("/p/lantern/run/RUN-2?v=2");
    expect(inertPage()).toBe(false);
    button("#space .main button").click();
    await until("reconnected", () => listeners.length === 2);
    expect(current().address).toBe("/p/lantern/run/RUN-2?v=2");
    expect(listeners[1]?.url).toBe(listeners[0]?.url);
    expect(inertPage()).toBe(true);
    expect(calls.filter(c => c.method === "POST")).toHaveLength(0);
    expect(app.querySelector("#content")).toBeTruthy();
  });

  it("restores the selected saved conversation only on demand and offers a separate new session", async () => {
    requests = [{ ...session, live: false, id: "old" }];
    const calls = draw();
    await openMenu();
    const selector = '.agentMenu [aria-label="Other sessions"] button';
    await until("saved session", () => !!app.querySelector(selector));
    expect(listeners.length).toBe(0);
    button(selector).click();
    await until("open", () => listeners.length === 1);
    expect(calls.find(c => c.method === "POST")?.body).toEqual({ session: "old", cols: 100, rows: 20 });
    await openMenu();
    action("New session here").click();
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

  it.each([1366, 390])("only replaces the HUD on request and restores it at %ipx", async width => {
    vi.spyOn(window, "innerWidth", "get").mockReturnValue(width);
    localStorage.setItem("provost.talk.folded", "0");
    requests = [session];
    const calls = draw();
    const page = app.querySelector("#content");
    await until("current Run", () => !!app.querySelector("#where .sessionRun"));
    expect(app.querySelector("#sessionDock.compact")).toBeTruthy();
    expect(inertPage()).toBe(false);
    expect(listeners).toHaveLength(0);
    expect(tabs()).toHaveLength(0);
    toggle().click();
    await until("agent", () => listeners.length === 1);
    expect(app.querySelector("#sessionDock.full")).toBeTruthy();
    expect(inertPage()).toBe(true);
    expect(app.querySelector(".sessionExpand, .sessionGrip, #sessionDock.split")).toBeNull();
    expect(tabs()).toHaveLength(1);
    expect(toggle().getAttribute("aria-expanded")).toBe("true");
    toggle().click();
    await until("HUD", () => !!app.querySelector("#sessionDock.compact") && !!listeners[0]?.closed);
    expect(inertPage()).toBe(false);
    expect(app.querySelector("#content")).toBe(page);
    expect(toggle().getAttribute("aria-expanded")).toBe("false");
    expect(app.querySelector("#where .sessionRun")?.textContent).toContain("RUN-2");
    expect(tabs()).toHaveLength(0);
    toggle().click();
    await until("same session", () => listeners.length === 2);
    expect(listeners[1]?.url).toBe(listeners[0]?.url);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("moves focus with arrow keys and switches streams only when a session tab is activated", async () => {
    requests = [session, { ...session, id: "session-2", title: "Review", run: "RUN-3", runs: ["RUN-3"] }];
    const calls = draw();
    await until("current Run", () => !!app.querySelector("#where .sessionRun"));
    toggle().click();
    await until("two live sessions", () => tabs().length === 2 && listeners.length === 1);
    const first = tabs().find(t => t.getAttribute("aria-selected") === "true")!;
    const next = tabs().find(t => t.getAttribute("aria-selected") === "false")!;
    first.focus();
    first.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
    expect(document.activeElement).toBe(next);
    expect(first.getAttribute("aria-selected")).toBe("true");
    expect(listeners).toHaveLength(1);
    next.click();
    await until("second session", () => listeners.length === 2);
    expect(next.getAttribute("aria-selected")).toBe("true");
    expect(listeners[0]?.closed).toBe(true);
    expect(listeners[1]?.url).toBe("/session/session-2/stream");
    expect(app.querySelector("#where .sessionRun")?.textContent).toContain("RUN-3");
    first.click();
    await until("back to first", () => listeners.length === 3);
    expect(listeners[1]?.closed).toBe(true);
    expect(listeners[2]?.url).toBe(listeners[0]?.url);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("distinguishes sessions with the same name even when Products share a Run number", async () => {
    requests = [session, { ...session, id: "second", run: "RUN-3" },
      { ...session, id: "third", product: "books" }];
    draw();
    await until("current Run", () => !!app.querySelector("#where .sessionRun"));
    toggle().click();
    await until("same names", () => tabs().length === 3);
    expect(new Set(tabs().map(t => t.getAttribute("aria-label"))).size).toBe(3);
    expect(tabs()[1]?.querySelector(".sessionSuffix")?.textContent).toBe("RUN-3");
  });

  it("can start a new session here and detach it from the Agent tabs", async () => {
    requests = [{ ...session, id: "existing" }];
    const calls = draw();
    await until("current Run", () => !!app.querySelector("#where .sessionRun"));
    toggle().click();
    await until("first session", () => listeners.length === 1);
    button('#sessionDock [aria-label="New session here"]').click();
    await until("new session", () => listeners.length === 2);
    expect(calls.find(c => c.path === "/api/session/open")?.body).toMatchObject({
      product: "lantern", thing: "FEA-8", line: 2, fresh: true,
    });
    expect(tabs()).toHaveLength(2);
    button('.sessionTabs [aria-selected="true"] + .detach').click();
    await until("back to existing session", () => tabs().length === 1 && listeners.length === 3);
    expect(listeners[2]?.url).toBe("/session/existing/stream");
    expect(calls.filter(c => c.method === "POST")).toHaveLength(1);
  });

  it("offers a contextual agent on a Run without a live terminal and never retries its work", async () => {
    requests = [{ ...session, kind: "work", run: "RUN-11", live: false }];
    const calls = draw("/p/lantern/run/RUN-11?v=2");
    await until("sessions", () => calls.some(c => c.path === "/api/sessions"));
    expect(app.querySelector("#space .main button")).toBeNull();
    expect(current().address).toBe("/p/lantern/run/RUN-11?v=2");
    toggle().click();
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
    await until("current Run", () => !!app.querySelector("#where .sessionRun"));
    toggle().click();
    await until("agent", () => !!app.querySelector("#sessionDock.full"));
    button(".crumbs summary").click();
    await until("global stop", () => !!app.querySelector('.crumbs a[href="/emergency-stop"]'));
    go("/emergency-stop");
    await until("HUD", () => !!app.querySelector("#sessionDock.compact"));
    expect(inertPage()).toBe(false);
    expect(app.querySelector("#content")).toBeTruthy();
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("keeps requests and Sources available while the terminal is detached", async () => {
    requests = [session];
    const calls = draw();
    await until("current Run", () => !!app.querySelector("#where .sessionRun"));
    toggle().click();
    await until("connected", () => listeners.length === 1);
    await openMenu();
    action("Requests").click();
    await until("hidden", () => listeners[0]?.closed ?? false);
    expect(app.querySelector("#talk:not(.folded) textarea")).toBeTruthy();
    expect(tabs().find(t => t.getAttribute("aria-selected") === "true")?.textContent).toBe("Requests");
    await openMenu();
    expect(app.querySelector('.agentMenu a[href*="sources=add"]')?.getAttribute("href")).toBe(feature + "&sources=add");
    expect(calls.every(c => c.method === "GET")).toBe(true);
    button(".sessionChoice button").click();
    await until("same session", () => listeners.length === 2);
    expect(listeners[1]?.url).toBe(listeners[0]?.url);
  });
});
