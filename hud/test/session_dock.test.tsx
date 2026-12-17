import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Session } from "../src/api";
import { Shell } from "../src/frame/Shell";
import { ConversationFilter, EnterSession, belongs, runHref, sessionHref } from "../src/frame/SessionDock";
import { current, go, listen, runsSession } from "../src/router";
import { bytesOfText, toBase64 } from "../src/terminal/keys";
import { screens } from "../src/terminal/screen";
import { featurePlace, productPlace } from "./pages_made_up";
import { glance } from "./frame_made_up";
import { variation } from "./lines_made_up";
import { FakeSource, FEA8_LINK, conversation, kernelOf, reply, say, until } from "./speak_made_up";

vi.mock("../src/terminal/screen", () => ({ screens: { make: vi.fn() } }));

const session: Session = {
  id: "session-1", kind: "agent", title: "Comments", conversation_title: "Can readers edit a comment?", state: "idle", live: true,
  product: "lantern", line: 2, thing: "FEA-8", updated_ms: 100, run: "RUN-2", runs: ["RUN-1", "RUN-2"],
};

let app: HTMLElement;
let requests: Session[];
let replies: number;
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
  replies = 0;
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

function draw(address = feature, opening?: Promise<void>, runLine?: number) {
  window.history.replaceState(null, "", address);
  const calls = kernelOf({
    "GET /api/sessions": () => ({ sessions: requests }),
    "GET /api/conversation": ({ query }) => conversation(query.get("thing") === "FEA-8"
      ? [say(1, { replies: Array.from({ length: replies }, (_, i) => reply(i + 1)) })] : []),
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
    const { frame } = route.name === "feature" ? featurePlace() : route.product ? productPlace() : glance([], 0);
    const line = runLine ?? route.line ?? 1;
    const view = line === 2 ? variation(2, "A", FEA8_LINK, "Try comments") : frame.in_view;
    render(<Shell frame={{ ...frame, line, in_view: view, sessions: true }}
      route={route} live out={null} into={null}>
      <div id="content">Existing page</div>
      {runsSession(route) && <ConversationFilter clear="/p/lantern?v=2&tab=runs" />}
      {route.name === "run" && <EnterSession run={route.thing!} product={route.product!} />}
    </Shell>, app);
  }
  release = listen(redraw);
  redraw();
  return calls;
}

const button = (selector: string) => app.querySelector<HTMLButtonElement>(selector)!;
const toggle = () => button("#where .t-fold");
const choices = () => [...app.querySelectorAll<HTMLButtonElement>(".sessionChoice button:first-child")];
const context = () => app.querySelector("#agentContext strong")?.textContent;
const loaded = (calls: ReturnType<typeof draw>) => until("session list", () => calls.some(c => c.path === "/api/sessions"));
const inertPage = () => {
  const page = app.querySelector<HTMLElement>("#space")!;
  return page.hasAttribute("inert") || !!page.inert;
};
const arrow = () => button("#sessionDock .sessionPicker");
const action = (label: string) => [...app.querySelectorAll<HTMLButtonElement>(".agentMenu > button")]
  .find(b => b.textContent === label)!;
async function openMenu() {
  arrow().click();
  await until("Agent menu", () => !!app.querySelector("#sessionDock .agentMenu"));
}

describe("native agent sessions", () => {
  it("starts only on request and uses the Feature, Variation and active Run", async () => {
    const calls = draw();
    await until("sessions", () => calls.some(c => c.path === "/api/sessions"));
    expect(calls.filter(c => c.method === "POST")).toHaveLength(0);
    expect(listeners).toHaveLength(0);
    expect(app.querySelector("#sessionDock [role=tab]")).toBeNull();
    expect(toggle().getAttribute("aria-expanded")).toBe("false");
    toggle().click();
    await until("session", () => listeners.length === 1);
    expect(calls.find(c => c.path === "/api/session/open")?.body).toEqual({
      product: "lantern", thing: "FEA-8", line: 2, cols: 100, rows: 20,
    });
    expect(listeners[0]?.url).toBe("/session/session-1/stream");
    const stream = listeners[0]!;
    stream.screen();
    await until("first screen", () => output === "Hello");
    stream.tell("out", { data: toBase64(bytesOfText(" there")) });
    expect(output).toBe("Hello there");
    write(bytesOfText("hello\r"));
    await until("keystrokes", () => calls.filter(c => c.path === "/api/session/type").length === 2);
    expect(calls.filter(c => c.path === "/api/session/type").map(c => c.body)).toEqual([
      { session: session.id, cols: 101, rows: 24 },
      { session: session.id, data: toBase64(bytesOfText("hello\r")) },
    ]);
    expect(app.querySelector("#where .sessionRun, #where .sessionPicker")).toBeNull();
    expect(context()).toBe("Comments on a shared book");
    expect(app.querySelector("#agentContext small")?.textContent).toBe("Lantern · FEA-8 · variation A");
    expect(app.querySelector("#sessionDock .sessionRun")?.getAttribute("href")).toBe("/p/lantern/run/RUN-2?v=2");
    expect(app.querySelector("#sessionDock [role=tab]")).toBeNull();
    expect(app.querySelector("#sessionDock.split")).toBeTruthy();
    await openMenu();
    expect(choices()[0]?.textContent).toContain(session.conversation_title);
    expect(app.querySelector(".agentMenu")?.textContent).not.toContain("RUN-");
    expect(app.querySelector(".conversationRuns")?.getAttribute("href")).toBe("/p/lantern?v=2&tab=runs&session=session-1");
    button(".agentMenu .detach").click();
    await until("detached", () => stream.closed);
    expect(calls.filter(c => c.method === "POST")).toHaveLength(3);
    expect(app.querySelector(".agentMenu")).toBeNull();
    await openMenu();
    const detached = choices()[0]!;
    expect(detached.textContent).toContain("detached");
    detached.click();
    await until("reattached", () => listeners.length === 2);
    expect(listeners[1]?.url).toBe(stream.url);
    expect(calls.filter(c => c.method === "POST")).toHaveLength(3);
  });

  it("keeps the record visible when a session finishes opening after the user returns", async () => {
    let finish!: () => void;
    draw(feature, new Promise<void>(resolve => { finish = resolve; }));
    toggle().click();
    await until("opening", () => !!app.querySelector("#sessionDock.split"));
    toggle().click();
    await until("back", () => !inertPage());
    finish();
    await until("launch finished", () => requests.length === 1);
    expect(app.querySelector("#sessionDock.compact")).toBeTruthy();
    expect(app.querySelector(".sessionRun")).toBeNull();
    expect(inertPage()).toBe(false);
    expect(listeners).toHaveLength(0);
  });

  it("supports keyboard and pointer dismissal while keeping the picker out of the breadcrumb", async () => {
    requests = [session];
    const calls = draw();
    await loaded(calls);
    toggle().click();
    await until("connected", () => listeners.length === 1);
    const trigger = arrow();
    trigger.focus();
    trigger.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    await until("first Agent action", () => document.activeElement === action("New session here"));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await until("Agent menu closed", () => !app.querySelector(".agentMenu"));
    expect(document.activeElement).toBe(trigger);
    await openMenu();
    button(".crumbs summary").focus();
    button(".crumbs summary").click();
    await until("Products menu", () => !!app.querySelector(".crumbs .jumpPanel"));
    expect(trigger.getAttribute("aria-expanded")).toBe("false");
    trigger.focus();
    await openMenu();
    expect(app.querySelector(".crumbs .jumpPanel")).toBeNull();
    document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    await until("closed", () => !app.querySelector(".agentMenu"));
    expect(listeners).toHaveLength(1);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("leaves focus in the Agent menu when the terminal finishes connecting", async () => {
    draw();
    toggle().click();
    await until("connecting", () => listeners.length === 1);
    await openMenu();
    action("Requests").focus();
    listeners[0]!.screen();
    await until("first screen", () => output === "Hello");
    expect(output).toBe("Hello");
    expect(vi.mocked(screens.make).mock.results.at(-1)?.value.focus).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(action("Requests"));
  });

  it("attaches to the same worker from the Agent menu or its Run and keeps folding independent", async () => {
    requests = [{ ...session, kind: "work", state: "running" }];
    const calls = draw();
    await loaded(calls);
    toggle().click();
    await until("worker", () => listeners.length === 1);
    await openMenu();
    expect(choices()[0]!.textContent).toContain("Worker");
    choices()[0]!.click();
    await until("same worker", () => !app.querySelector(".agentMenu"));
    expect(current().address).toBe(feature);
    expect(app.querySelector("#sessionDock.split")).toBeTruthy();
    expect(inertPage()).toBe(false);
    toggle().click();
    await until("hidden", () => listeners[0]?.closed ?? false);
    go("/p/lantern/run/RUN-2?v=2");
    expect(inertPage()).toBe(false);
    button("#space .main button").click();
    await until("reconnected", () => listeners.length === 2);
    expect(current().address).toBe("/p/lantern/run/RUN-2?v=2");
    expect(listeners[1]?.url).toBe(listeners[0]?.url);
    expect(inertPage()).toBe(false);
    expect(calls.filter(c => c.method === "POST")).toHaveLength(0);
    expect(app.querySelector("#content")).toBeTruthy();
  });

  it("restores the selected saved conversation only on demand and offers a separate new session", async () => {
    requests = [{ ...session, live: false, id: "old" }, { ...session, thing: "FEA-9", id: "nearby" }];
    const calls = draw("/p/lantern/f/FEA-9?v=2");
    await loaded(calls);
    toggle().click();
    await until("neighbor", () => listeners.length === 1);
    go(feature);
    await until("saved", () => !!app.querySelector(".sessionStart"));
    await openMenu();
    expect(choices()[0]?.textContent).toContain("saved");
    expect(calls.every(c => c.method === "GET")).toBe(true);
    choices()[0]!.click();
    await until("open", () => listeners.length === 2);
    expect(calls.find(c => c.method === "POST")?.body).toEqual({ session: "old", cols: 100, rows: 20 });
    await openMenu();
    action("New session here").click();
    await until("new", () => listeners.length === 3);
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

  it.each([1366, 390])("opens beside the HUD and only replaces it on explicit expansion at %ipx", async width => {
    vi.spyOn(window, "innerWidth", "get").mockReturnValue(width);
    localStorage.setItem("provost.talk.folded", "0");
    requests = [session];
    const calls = draw();
    const page = app.querySelector("#content");
    await loaded(calls);
    expect(app.querySelector("#sessionDock.compact")).toBeTruthy();
    expect(inertPage()).toBe(false);
    expect(listeners).toHaveLength(0);
    expect(app.querySelector("#sessionDock [role=tab]")).toBeNull();
    toggle().click();
    await until("agent", () => listeners.length === 1);
    expect(app.querySelector("#sessionDock.split")).toBeTruthy();
    expect(inertPage()).toBe(false);
    expect(app.querySelector("#sessionDock [role=tab]")).toBeNull();
    button(".sessionExpand").click();
    await until("full terminal", inertPage);
    expect(app.querySelector("#sessionDock.full")).toBeTruthy();
    button(".sessionExpand").click();
    await until("split", () => !inertPage());
    expect(listeners.length).toBe(1);
    expect(toggle().getAttribute("aria-expanded")).toBe("true");
    toggle().click();
    await until("HUD", () => !!app.querySelector("#sessionDock.compact") && !!listeners[0]?.closed);
    expect(inertPage()).toBe(false);
    expect(app.querySelector("#content")).toBe(page);
    expect(toggle().getAttribute("aria-expanded")).toBe("false");
    expect(app.querySelector(".sessionRun, .sessionPicker")).toBeNull();
    expect(app.querySelector("#sessionDock [role=tab]")).toBeNull();
    toggle().click();
    await until("same session", () => listeners.length === 2);
    expect(listeners[1]?.url).toBe(listeners[0]?.url);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("follows the page, remembering a local selection and never launching a session by navigation", async () => {
    requests = [
      session,
      { ...session, id: "choice", title: "Review" },
      { ...session, id: "elsewhere", title: "Another Feature", thing: "FEA-9" },
      { ...session, id: "other-line", title: "Other line", line: 3 },
      { ...session, id: "product", title: "Lantern", thing: undefined },
    ];
    const calls = draw();
    await loaded(calls);
    toggle().click();
    await until("only this Feature", () => listeners.length === 1);
    await openMenu();
    expect(choices()).toHaveLength(2);
    choices()[1]!.click();
    await until("chosen", () => listeners.at(-1)?.url === "/session/choice/stream");
    await openMenu();
    expect(app.querySelectorAll(".sessionChoice")).toHaveLength(2);
    expect(app.querySelector(".agentMenu")?.textContent).not.toContain("Another Feature");
    go("/p/lantern/f/FEA-9?v=2");
    await until("follow", () => listeners.at(-1)?.url === "/session/elsewhere/stream");
    expect(app.querySelector(".agentMenu")).toBeNull();
    expect(context()).toBe("Another Feature");
    expect(app.querySelector("#sessionDock [role=tab]")).toBeNull();
    expect(listeners.filter(s => !s.closed)).toHaveLength(1);
    go("/p/lantern/f/FEA-8?v=3");
    await until("another Variation", () => listeners.at(-1)?.url === "/session/other-line/stream");
    go("/p/lantern?v=2");
    await until("Product", () => listeners.at(-1)?.url === "/session/product/stream");
    expect(context()).toBe("Lantern");
    go("/p/lantern/f/FEA-13?v=2");
    await until("no session", () => !!app.querySelector(".sessionStart"));
    expect(listeners.every(s => s.closed)).toBe(true);
    expect(toggle().getAttribute("aria-expanded")).toBe("true");
    go(feature);
    await until("remembered here", () => listeners.at(-1)?.url === "/session/choice/stream");
    expect(calls.every(c => c.method === "GET")).toBe(true);
    toggle().click();
    await until("closed", () => listeners.every(s => s.closed));
    go("/p/lantern/f/FEA-9?v=2");
    await until("remains closed", () => !!app.querySelector("#sessionDock.compact"));
    expect(listeners.filter(s => !s.closed)).toHaveLength(0);
  });

  it("names the worker's Task when it covers the Feature in view", async () => {
    requests = [{ ...session, kind: "work", thing: "TSK-3", features: ["FEA-8"], title: "Store comments" }];
    const calls = draw();
    await loaded(calls);
    toggle().click();
    await until("Task", () => context() === "Store comments");
    expect(app.querySelector("#agentContext small")?.textContent).toContain("TSK-3 for FEA-8");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("distinguishes organizing Sources from a Products conversation on Uploads", async () => {
    requests = [
      { ...session, id: "upload", kind: "sources", title: "Organizing Sources", thing: undefined },
      { ...session, id: "home", product: undefined, line: undefined, thing: undefined, run: "RUN-5" },
    ];
    const calls = draw("/uploads");
    await loaded(calls);
    toggle().click();
    await until("Sources", () => context() === "Organizing Sources");
    await openMenu();
    choices()[1]!.click();
    await until("Products", () => context() === "Products");
    expect(app.querySelector(".sessionRun")?.getAttribute("href")).toBe("/agent-runs/RUN-5");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("keeps the same Sessions control before a first Run and marks the current local choice", async () => {
    requests = ["first", "second"].map(id => ({ ...session, id, run: undefined, runs: [], conversation_title: undefined }));
    const calls = draw();
    await loaded(calls);
    toggle().click();
    await until("connected", () => listeners.length === 1);
    expect(arrow().textContent).toContain("Sessions");
    expect(app.querySelector(".sessionRun")).toBeNull();
    await openMenu();
    expect(choices()[1]?.textContent).toContain("Unsent draft");
    expect(app.querySelector(".conversationRuns")).toBeNull();
    choices()[1]!.click();
    await until("switched", () => listeners.at(-1)?.url === "/session/second/stream");
    await openMenu();
    expect(choices()[1]?.getAttribute("aria-current")).toBe("true");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("will not attach an old launch to the next record or start work there", async () => {
    let finish!: () => void;
    const calls = draw(feature, new Promise<void>(resolve => { finish = resolve; }));
    toggle().click();
    await until("opening", () => calls.some(c => c.path === "/api/session/open"));
    go("/p/lantern/f/FEA-9?v=2");
    await until("empty pane", () => !!app.querySelector(".sessionStart"));
    finish();
    await until("old launch finished", () => requests.length === 1);
    expect(calls.filter(c => c.method === "POST")).toHaveLength(1);
    expect(current().thing).toBe("FEA-9");
    expect(listeners).toHaveLength(0);
    go(feature);
    await until("follow original session", () => listeners.length === 1);
    expect(listeners[0]?.url).toBe("/session/session-1/stream");
  });

  it("keeps a Run separate from its discussion and other Variations", async () => {
    requests = [
      { ...session, id: "wrong-line", line: 4 },
      { ...session, id: "talk", thing: undefined, run: "RUN-9", runs: ["RUN-9"], view_run: "RUN-2" },
      { ...session, id: "worker", kind: "work", state: "running" },
    ];
    const calls = draw("/p/lantern/run/RUN-2?v=4", undefined, 2);
    await until("enter", () => !!app.querySelector("#space .main button"));
    toggle().click();
    await until("worker", () => listeners.length === 1);
    expect(listeners[0]?.url).toBe("/session/worker/stream");
    expect(context()).toBe("Comments");
    expect(calls.find(c => c.path === "/api/conversation")?.query.get("line")).toBe("2");
    expect(app.querySelector('.productnav a[aria-current="page"]')?.getAttribute("href")).toContain("v=2");
    await openMenu();
    expect(app.querySelector('.agentMenu a[href*="sources=add"]')?.getAttribute("href")).toContain("v=2");
    expect(choices()).toHaveLength(2);
    choices()[0]!.click();
    await until("discussion", () => listeners.length === 2);
    expect(listeners[1]?.url).toBe("/session/talk/stream");
    expect(context()).toBe("About RUN-2");
    expect(app.querySelector(".sessionRun")?.textContent).toContain("RUN-9");
    button("#space .main button").click();
    await until("worker again", () => listeners.length === 3);
    expect(listeners[2]?.url).toBe("/session/worker/stream");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("moves focus with arrow keys and switches streams only when a session is selected", async () => {
    requests = [session, { ...session, id: "session-2", title: "Review", run: "RUN-3", runs: ["RUN-3"] }];
    const calls = draw();
    await loaded(calls);
    toggle().click();
    await until("active", () => listeners.length === 1);
    await openMenu();
    const [first, next] = choices() as [HTMLButtonElement, HTMLButtonElement];
    first.focus();
    first.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    expect(document.activeElement).toBe(next);
    expect(first.getAttribute("aria-current")).toBe("true");
    expect(listeners).toHaveLength(1);
    next.click();
    await until("second session", () => listeners.length === 2);
    await openMenu();
    expect(choices()[1]?.getAttribute("aria-current")).toBe("true");
    expect(listeners[0]?.closed).toBe(true);
    expect(listeners[1]?.url).toBe("/session/session-2/stream");
    expect(app.querySelector("#sessionDock .sessionRun")?.textContent).toContain("RUN-3");
    choices()[0]!.click();
    await until("back to first", () => listeners.length === 3);
    expect(listeners[1]?.closed).toBe(true);
    expect(listeners[2]?.url).toBe(listeners[0]?.url);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("distinguishes local sessions and excludes namesakes in other Products", async () => {
    requests = [session, { ...session, id: "second", run: "RUN-3", conversation_title: "Add replies to comments" },
      { ...session, id: "third", product: "books" }];
    const calls = draw();
    await loaded(calls);
    toggle().click();
    await until("first", () => listeners.length === 1);
    await openMenu();
    expect(choices().map(c => c.querySelector(".conversationName")?.textContent))
      .toEqual(["Can readers edit a comment?", "Add replies to comments"]);
  });

  it("explains an unavailable history link without joining another session", async () => {
    requests = [{ ...session, thing: undefined }];
    const calls = draw("/p/lantern?v=2&tab=runs&session=missing");
    await loaded(calls);
    toggle().click();
    await until("missing conversation", () => !!app.querySelector(".sessionMessage")?.textContent?.includes("unavailable here"));
    expect(listeners).toHaveLength(0);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("keeps saved history on the original Feature without joining its other live conversation", async () => {
    requests = [session, { ...session, id: "saved", live: false, conversation_title: "Earlier design" }];
    const calls = draw();
    await loaded(calls);
    toggle().click();
    await until("active", () => listeners.length === 1);
    await openMenu();
    const saved = app.querySelectorAll<HTMLAnchorElement>(".conversationRuns")[1]!;
    expect(saved.getAttribute("href")).toBe("/p/lantern?v=2&tab=runs&session=saved");
    go(saved.getAttribute("href")!);
    await until("saved conversation", () => !!app.querySelector(".sessionStart"));
    expect(app.querySelector(".conversationFilter strong")?.textContent).toBe("Earlier design");
    expect(context()).toBe(session.title);
    expect(app.querySelector(".sessionRun")).toBeNull();
    expect(listeners.every(s => s.closed)).toBe(true);
    expect(calls.every(c => c.method === "GET")).toBe(true);
    button(".sessionStart button").click();
    await until("resumed", () => listeners.at(-1)?.url === "/session/saved/stream");
    expect(calls.find(c => c.method === "POST")?.body).toMatchObject({ session: "saved" });
  });

  it("offers the same history link for a one-Run home conversation", async () => {
    requests = [{ ...session, id: "home", product: undefined, thing: undefined, line: undefined, runs: ["RUN-2"] }];
    const calls = draw("/");
    await loaded(calls);
    toggle().click();
    await until("connected", () => listeners.length === 1);
    await openMenu();
    expect(app.querySelector(".conversationRuns")?.getAttribute("href")).toBe("/agent-runs?session=home");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("prefers real conversations over untouched terminals and leaves drafts accessible", async () => {
    const blank = { ...session, run: undefined, runs: [], conversation_title: undefined };
    requests = [{ ...blank, unused: true, id: "untouched" }, session, { ...blank, live: false, id: "old" },
      { ...blank, id: "typed" }];
    const calls = draw();
    await loaded(calls);
    toggle().click();
    await until("started", () => listeners.length === 1);
    expect(listeners[0]?.url).toBe("/session/session-1/stream");
    await openMenu();
    expect(choices().map(c => c.querySelector(".conversationName")?.textContent)).toEqual([session.conversation_title, "Unsent draft"]);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("can start a new session here and detach it from the picker", async () => {
    requests = [{ ...session, id: "existing" }];
    const calls = draw();
    await loaded(calls);
    toggle().click();
    await until("first session", () => listeners.length === 1);
    await openMenu();
    action("New session here").click();
    await until("new session", () => listeners.length === 2);
    expect(calls.find(c => c.path === "/api/session/open")?.body).toMatchObject({
      product: "lantern", thing: "FEA-8", line: 2, fresh: true,
    });
    await openMenu();
    expect(choices()).toHaveLength(2);
    button('.agentMenu [aria-current="true"] ~ .detach').click();
    await until("back to existing session", () => listeners.length === 3);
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
    await loaded(calls);
    toggle().click();
    await until("agent", () => !!app.querySelector("#sessionDock.split"));
    button(".sessionExpand").click();
    await until("full terminal", inertPage);
    button(".crumbs summary").click();
    await until("global stop", () => !!app.querySelector('.crumbs a[href="/emergency-stop"]'));
    go("/emergency-stop");
    await until("HUD", () => !!app.querySelector("#sessionDock.compact"));
    expect(inertPage()).toBe(false);
    expect(app.querySelector("#content")).toBeTruthy();
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("keeps unread replies with their conversation until Requests is opened there", async () => {
    requests = [session];
    const calls = draw();
    const badge = () => toggle().querySelector(".t-badge")?.textContent;
    await until("initial conversation", () => calls.some(c => c.path === "/api/conversation"));
    replies = 8;
    go(feature + "&tab=sources");
    await until("eight replies", () => badge() === "8");
    go("/p/lantern?v=2");
    await until("no Feature badge at Product", () => !badge());
    go(feature);
    await until("unread on return", () => badge() === "8");
    toggle().click();
    await until("terminal", () => listeners.length === 1);
    await openMenu();
    const count = button(".requestCount");
    expect(count.textContent).toBe("8");
    count.click();
    await until("Requests", () => !!app.querySelector("#talk:not(.folded) textarea"));
    toggle().click();
    await until("closed", () => !!app.querySelector("#sessionDock.compact"));
    expect(badge()).toBeUndefined();
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("keeps requests and Sources available while the terminal is detached", async () => {
    requests = [session];
    const calls = draw();
    await loaded(calls);
    toggle().click();
    await until("connected", () => listeners.length === 1);
    await openMenu();
    action("Requests").click();
    await until("hidden", () => listeners[0]?.closed ?? false);
    expect(app.querySelector("#talk:not(.folded) textarea")).toBeTruthy();
    expect(app.querySelector(".sessionRun")).toBeNull();
    await openMenu();
    expect(action("Requests").getAttribute("aria-pressed")).toBe("true");
    expect(app.querySelector('.agentMenu a[href*="sources=add"]')?.getAttribute("href")).toBe(feature + "&sources=add");
    expect(calls.every(c => c.method === "GET")).toBe(true);
    button(".sessionChoice button").click();
    await until("same session", () => listeners.length === 2);
    expect(listeners[1]?.url).toBe(listeners[0]?.url);
  });
});
