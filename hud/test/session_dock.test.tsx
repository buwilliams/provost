import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Session } from "../src/api";
import { Shell } from "../src/frame/Shell";
import { EnterSession, belongs, runHref, sessionHref } from "../src/frame/SessionDock";
import { page as productPage } from "../src/pages/Product";
import { page as productsPage } from "../src/pages/Products";
import { current, follow, go, listen } from "../src/router";
import { bytesOfText, toBase64 } from "../src/terminal/keys";
import { screens } from "../src/terminal/screen";
import { featurePlace, productPlace } from "./pages_made_up";
import { banner, glance, productsRow } from "./frame_made_up";
import { variation } from "./lines_made_up";
import { FakeSource, FEA8_LINK, conversation, kernelOf, reply, say, type, until } from "./speak_made_up";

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
  document.addEventListener("click", follow);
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
  document.removeEventListener("click", follow);
  render(null, app);
  app.remove();
  localStorage.clear();
  sessionStorage.clear();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const feature = "/p/lantern/f/FEA-8?v=2";
const books = { id: "books", name: "Reading Log", href: "/p/books" };
const otherSession = { ...session, id: "other", product: books.id };

function draw(address = feature, opening?: Promise<void>, runLine?: number, deferPage?: () => boolean) {
  window.history.replaceState(null, "", address);
  const other = productsRow({ ...books, banner: banner({ product: { ...banner().product, ...books } }) });
  const portfolio = glance([productsRow(), other], 0);
  const calls = kernelOf({
    "GET /api/place": () => portfolio,
    "GET /api/runs": () => ({ runs: [], more: false }),
    "GET /api/sessions": () => ({ sessions: requests }),
    "GET /api/conversation": ({ query }) => conversation(query.get("thing") === "FEA-8"
      ? [say(1, { replies: Array.from({ length: replies }, (_, i) => reply(i + 1)) })] : []),
    "POST /api/session/open": async ({ body }) => {
      await opening;
      const saved = requests.find(s => s.id === body?.session);
      const entry = saved ? { ...saved, live: true } : { ...session,
        view_run: typeof body?.view_run === "string" ? body.view_run : undefined,
        thing: typeof body?.thing === "string" ? body.thing : (!body?.view_run ? session.thing : undefined) };
      requests = [...requests.filter(row => row.id !== entry.id), entry];
      return entry;
    },
    "POST /api/session/type": () => ({}),
  });
  function redraw() {
    const route = current();
    const data = route.name === "feature" ? featurePlace() : route.product ? productPlace() : portfolio;
    const { frame } = data;
    if (route.product === books.id) {
      frame.banner = other.banner;
      frame.path = frame.path.map(c => c.stop === "product" ? { ...c, ...books } : { ...c, href: c.href.replace("/p/lantern", books.href) });
    }
    const line = runLine ?? route.line ?? 1;
    const view = line === 2 ? variation(2, "A", FEA8_LINK, "Try comments") : frame.in_view;
    render(<Shell data={data} frame={{ ...frame, line, in_view: view, sessions: true }}
      route={route} live out={null} into={null}>
      <div id="content">
        {route.name === "products" && data.stop === "products" ? <productsPage.View data={data} route={route} again={() => {}} />
          : route.name === "product" && data.stop === "product" ? <productPage.View data={data} route={route} again={() => {}} />
          : "Existing page"}
      </div>
      {route.name === "run" && <EnterSession run={route.thing!} product={route.product!} />}
    </Shell>, app);
  }
  release = listen(() => { if (!deferPage?.()) redraw(); });
  redraw();
  return calls;
}

const button = (selector: string) => app.querySelector<HTMLButtonElement>(selector)!;
const shown = (selector: string) => app.querySelector(selector)?.closest("[hidden]") === null;

const choices = () => [...app.querySelectorAll<HTMLButtonElement>(".sessionChoice button:first-child")];
const openRows = () => [...app.querySelectorAll<HTMLButtonElement>(".wsSessions .wsSession")];
async function openRowFor(product: string) {
  const row = () => openRows().find(row => row.textContent?.includes(product));
  await until("session in " + product, () => !!row());
  return row()!;
}
async function toggle(section: "Nav" | "Sessions", expanded: boolean) {
  const selector = ".wsToggle" + section;
  expect(button(selector).getAttribute("aria-expanded")).toBe(String(!expanded));
  button(selector).click();
  await until("toggle " + section, () => button(selector).getAttribute("aria-expanded") === String(expanded));
  expect(shown("#" + button(selector).getAttribute("aria-controls"))).toBe(expanded);
}
async function runCommand(title: string) {
  document.dispatchEvent(new KeyboardEvent("keydown", { key: "k", ctrlKey: true, bubbles: true }));
  await until("search", () => shown("#commands [role=combobox]"));
  const input = app.querySelector<HTMLInputElement>("#commands [role=combobox]")!;
  input.value = title;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  await until(title + " selected", () => !!app.querySelector('#commands [aria-selected="true"]')?.textContent?.startsWith(title));
  input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  await until("search dismissed", () => !app.querySelector("#commands"));
}
const context = () => app.querySelector("#sessionPanel")?.getAttribute("aria-label")?.split(" · ").at(-1);
const loaded = (calls: ReturnType<typeof draw>) => until("session list", () =>
  calls.some(c => c.path === "/api/sessions") && (!!app.querySelector(".sessionStart button,.sessionMessage,.sessionStart p") || listeners.length > 0));
const action = (label: string) => [...app.querySelectorAll<HTMLButtonElement>(".agentMenu > button")]
  .find(b => b.textContent === label)!;
async function openMenu() {
  button(".sessionPicker").click();
  await until("Agent menu", () => !!app.querySelector(".wsWest .agentMenu"));
}

describe("native agent sessions", () => {
  it("starts only on request and uses the Feature, Variation and active Run", async () => {
    const calls = draw();
    await until("sessions", () => calls.some(c => c.path === "/api/sessions"));
    expect(calls.filter(c => c.method === "POST")).toHaveLength(0);
    expect(listeners).toHaveLength(0);
    expect(app.querySelector("#sessionDock [role=tab]")).toBeNull();
    await loaded(calls);
    button(".sessionStart button").click();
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

    expect(button("#sessionPanel").getAttribute("aria-label")).toBe("Lantern · FEA-8 · variation A · Comments on a shared book");
    expect(button(".wsTabs [aria-selected=true]").textContent).toBe(session.conversation_title);
    expect(app.querySelector("#sessionDock textarea")).toBeNull();
    await openMenu();
    expect(button('.agentMenu a[href*="/run/"]').getAttribute("href")).toBe("/p/lantern/run/RUN-2?v=2");
    expect(button(".conversationRuns").getAttribute("href")).toBe("/p/lantern?v=2&tab=runs&session=session-1");
    button(".agentMenu .detach").click();
    await until("detached", () => stream.closed);
    expect(choices()[0]?.textContent).toContain("detached");
    expect(app.querySelector(".wsSession,[role=tab]")).toBeNull();
    choices()[0]!.click();
    await until("reattached", () => listeners.length === 2);
    expect(listeners[1]?.url).toBe(stream.url);
    expect(calls.filter(c => c.method === "POST")).toHaveLength(3);
  });

  it("lists open sessions across Products, keeps tabs local and includes saved history in the picker", async () => {
    requests = [session, otherSession, { ...session, id: "saved", live: false, conversation_title: "Old discussion" },
      { ...session, id: "task", kind: "work", state: "running", title: "Write tests", thing: "TSK-2" }];
    const calls = draw();
    await loaded(calls);
    await openRowFor(books.name);
    expect(openRows()).toHaveLength(3);
    expect(button(".sessionPicker .wsCount").textContent).toBe("3");
    expect(button(".wsSessions").textContent).not.toContain("Old discussion");
    expect(button(".wsSessions").textContent).toContain("Lantern");
    expect(button(".wsSession").textContent).toContain("Ready");
    expect(app.querySelectorAll("[role=tab]")).toHaveLength(2);
    expect(app.querySelector(".wsWest canvas,.wsWest .trend,.wsWest .chart")).toBeNull();
    await openMenu();
    expect(choices()).toHaveLength(4);
    expect(choices().some(row => row.textContent?.includes("Old discussion"))).toBe(true);
    const scope = app.querySelector<HTMLInputElement>(".sessionScope input")!;
    expect(scope.checked).toBe(true);
    scope.click();
    await until("local list", () => choices().length === 3);
    expect(openRows()).toHaveLength(3);
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await until("closed", () => !app.querySelector(".agentMenu"));
    button("[role=tab]").dispatchEvent(new KeyboardEvent("keydown", { key:"ArrowRight", bubbles:true }));
    await until("task", () => listeners.at(-1)?.url === "/session/task/stream");
    expect(current().thing).toBe("TSK-2");
    expect(calls.every(c=>c.method==="GET")).toBe(true);
  });

  it.each([true, false])("selects a namesake in another Product from Open sessions with Linked set to %s", async linked => {
    requests = [session, otherSession];
    const calls = draw();
    await loaded(calls);
    const row = await openRowFor(books.name);
    expect(row.textContent).toContain(session.conversation_title);
    expect(row.textContent).toContain("Reading Log · Line 2 · FEA-8");
    if (!linked) button(".sessionLink").click();
    await toggle("Nav", false);
    row.click();
    await until("other Product", () => listeners.at(-1)?.url === "/session/other/stream");
    const destination = "/p/books/f/FEA-8?v=2";
    expect(current().address).toBe(linked ? destination : feature);
    expect(button(".wsToggleNav").getAttribute("aria-expanded")).toBe("false");
    expect(button('.wsSession[aria-current="true"]').textContent).toContain(books.name);
    expect(openRows()).toHaveLength(2);
    expect(button(".wsTabs [role=tablist]").getAttribute("aria-label")).toBe((linked ? books.name : "Lantern") + " sessions");
    expect(app.querySelectorAll(".wsTabs [role=tab]")).toHaveLength(1);
    expect(app.querySelector(".wsJump")?.getAttribute("href")).toBe(linked ? undefined : destination);
    expect(listeners[0]?.closed).toBe(true);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("detaches another Product's row without disturbing the current terminal and reopens it from history", async () => {
    requests = [session, otherSession];
    const calls = draw();
    await loaded(calls);
    const row = await openRowFor(books.name);
    const close = row.closest(".wsOpenRow")!.querySelector<HTMLButtonElement>(".wsClose")!;
    expect(close.getAttribute("aria-label")).toContain(books.name);
    close.click();
    await until("one open session", () => openRows().length === 1);
    expect(button(".sessionPicker .wsCount").textContent).toBe("1");
    expect(openRows()[0]?.textContent).toContain("Lantern");
    expect(current().address).toBe(feature);
    expect(listeners[0]?.closed).toBe(false);
    await openMenu();
    const detached = choices().find(choice => choice.textContent?.includes("detached"))!;
    detached.click();
    await until("reattached", () => listeners.at(-1)?.url === "/session/other/stream");
    expect(openRows()).toHaveLength(2);
    expect(current().address).toBe("/p/books/f/FEA-8?v=2");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("closes an inactive tab and the active sidebar row without stopping either session", async () => {
    requests = [session, { ...session, id: "task", kind: "work", thing: "TSK-2", conversation_title: "Other work" }];
    const calls = draw();
    await loaded(calls);
    await until("connected", () => listeners.length > 0);
    const stream = listeners[0]!;
    button('.wsTabs [aria-selected=false] + .wsClose').click();
    await until("tab removed", () => app.querySelectorAll(".wsOpenRow").length === 1);
    expect(stream.closed).toBe(false);
    expect(current().address).toBe(feature);
    button(".wsOpenRow .wsClose").click();
    await until("detached", () => stream.closed && !app.querySelector(".wsTab,.wsOpenRow"));
    await openMenu();
    expect(choices()).toHaveLength(2);
    expect(choices().every(row => row.textContent?.includes("detached"))).toBe(true);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("uses the next session on the same record when Delete closes a selected tab", async () => {
    requests = [session, { ...session, id: "second", conversation_title: "Second session" }];
    const calls = draw();
    await loaded(calls);
    button(".wsTabs [aria-selected=true]").dispatchEvent(new KeyboardEvent("keydown", { key: "Delete", bubbles: true }));
    await until("next session", () => listeners.at(-1)?.url === "/session/second/stream");
    expect(app.querySelectorAll(".wsOpenRow")).toHaveLength(1);
    expect(current().address).toBe(feature);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("keeps the list in place until a different session is selected, even while collapsed", async () => {
    requests = [session, { ...session, id: "second", conversation_title: "Second session" }, otherSession];
    const calls = draw();
    await loaded(calls);
    await openRowFor(books.name);
    const [first, second, other] = app.querySelectorAll<HTMLDivElement>(".wsOpenRow");
    const scroll = vi.spyOn(first!, "scrollIntoView");
    other!.querySelector<HTMLButtonElement>(".wsClose")!.click();
    await until("two sessions", () => openRows().length === 2);
    expect(scroll).not.toHaveBeenCalled();
    const follow = vi.spyOn(second!, "scrollIntoView");
    await toggle("Sessions", false);
    button(".wsTabs [aria-selected=false]").click();
    await until("second session", () => listeners.at(-1)?.url === "/session/second/stream");
    expect(follow).not.toHaveBeenCalled();
    await toggle("Sessions", true);
    expect(follow).toHaveBeenCalledOnce();
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("shows compact velocity and creation after the last Product", async () => {
    const calls = draw("/");
    await loaded(calls);
    await until("Products", () => !!app.querySelector("a.wsProducts"));
    expect(button("a.wsProducts span:nth-child(2)").textContent).toBe("+0.12");
    const create = button("a.wsProducts + .wsNewProduct");
    expect(create.textContent).toBe("+ New Product");
    create.click();
    await until("new Product", () => location.hash === "#new");
    expect(location.pathname).toBe("/");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("collapses Products and Open sessions independently and retains the record and live terminal", async () => {
    requests = [session];
    const calls = draw();
    await loaded(calls);
    expect(shown(".wsNav .wsPage")).toBe(true);
    expect(shown(".wsSessions .wsSession")).toBe(true);
    await toggle("Nav", false);
    expect(shown(".wsNav .wsPage")).toBe(false);
    expect(shown(".wsSessions .wsSession")).toBe(true);
    await toggle("Sessions", false);
    expect(shown(".wsSessions .wsSession")).toBe(false);
    expect(shown(".wsNav .wsPage")).toBe(false);
    await toggle("Nav", true);
    expect(shown(".wsNav .wsPage")).toBe(true);
    expect(shown(".wsSessions .wsSession")).toBe(false);
    await toggle("Sessions", true);
    expect(shown(".wsSessions .wsSession")).toBe(true);
    expect(current().address).toBe(feature);
    expect(listeners).toHaveLength(1);
    expect(listeners[0]?.closed).toBe(false);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("reveals collapsed navigation for the picker and logo", async () => {
    requests = [session];
    const calls = draw("/");
    await loaded(calls);
    await until("Product list", () => shown(".wsNav a.wsProducts"));
    expect(shown(".wsSessions .wsSession")).toBe(true);
    expect(app.querySelector(".wsTabs [role=tab]")).toBeNull();
    await toggle("Nav", false);
    expect(shown(".wsNav a.wsProducts")).toBe(false);
    await openMenu();
    expect(shown(".wsNav .agentMenu")).toBe(true);
    await toggle("Nav", false);
    button(".wsBrand").click();
    await until("Product list again", () => shown(".wsNav a.wsProducts"));
    expect(button(".wsToggleNav").getAttribute("aria-expanded")).toBe("true");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("reopens the current Requests view with Ctrl+K while leaving Open sessions collapsed", async () => {
    requests = [session];
    const calls = draw();
    await loaded(calls);
    await openMenu();
    action("Requests").click();
    await until("Requests", () => shown("#talk textarea"));
    type(app.querySelector<HTMLTextAreaElement>("#talk textarea")!, "Unsent notes");
    await runCommand("Collapse Products");
    await runCommand("Collapse Open sessions");
    expect(shown("#talk textarea")).toBe(false);
    await runCommand("Requests");
    await until("Requests visible", () => shown("#talk textarea"));
    expect(app.querySelector<HTMLTextAreaElement>("#talk textarea")?.value).toBe("Unsent notes");
    expect(button(".wsToggleSessions").getAttribute("aria-expanded")).toBe("false");
    await runCommand("Expand Open sessions");
    expect(shown(".wsSessions .wsSession")).toBe(true);
    expect(current().address).toBe(feature);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("opens the Provost menu in place of the Product list and keeps search and expand beside the logo", async () => {
    const calls = draw("/");
    await loaded(calls);
    await until("Products", () => shown("a.wsProducts"));
    const menu = '.wsWest nav[aria-label="Provost menu"]';
    expect(app.querySelectorAll(".workspace > aside")).toHaveLength(1);
    expect(shown(menu)).toBe(false);
    expect(button(".wsProvost").getAttribute("href")).toBe("/?rail=workspace");
    button(".wsProvost").click();
    await until("Provost menu", () => shown(menu));
    expect(shown("a.wsProducts")).toBe(false);
    expect(shown(".wsWest .sessionPicker")).toBe(true);
    expect([...app.querySelectorAll(".wsWest > header button")].map(b => b.className))
      .toEqual(["wsBrand", "wsSearch", "wsFull"]);
    const search = button(".wsWest .wsSearch");
    expect(search.getAttribute("aria-keyshortcuts")).toContain("Control+k");
    search.click();
    await until("search open", () => shown("#commands [role=combobox]"));
    button("#commands [role=combobox]").dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await until("search closed", () => !app.querySelector("#commands"));
    button(".wsBack").click();
    await until("list", () => shown("a.wsProducts"));
    expect(shown(menu)).toBe(false);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("returns to the Provost menu when New Product loads after the hash changes", async () => {
    let pending = false;
    const calls = draw("/?rail=workspace", undefined, undefined, () => pending);
    await loaded(calls);
    pending = true;
    button('.detailRow[href="/#new"]').click();
    expect(location.hash).toBe("#new");
    // The shell can redraw while the previous page is still mounted.
    button(".wsFull").click();
    await until("expanded", () => button(".workspace").dataset.full === "true");
    pending = false;
    go("/#new");
    await until("new Product", () => shown("button.new"));
    expect(button(".wsBack").title).toBe("Back to Provost");
    button(".wsBack").click();
    await until("Provost", () => shown('nav[aria-label="Provost menu"]'));
    expect(current().address).toBe("/?rail=workspace");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("drills into a Product without detaching its open session on Back or starting work", async () => {
    requests = [{ ...session, thing: undefined, line: 1 }];
    const calls = draw("/");
    await loaded(calls);
    await until("Products", () => shown("a.wsProducts"));
    button("a.wsProducts").click();
    const menu = '.wsWest nav[aria-label="Product"]';
    await until("Product menu", () => shown(menu) && listeners.length === 1);
    expect(current().address).toBe("/p/lantern");
    expect(shown("a.wsProducts")).toBe(false);
    expect(button(".wsSession").textContent).toContain(session.conversation_title);
    button('.wsWest a[href="/p/lantern?rail=manage"]').click();
    await until("Manage Product", () => shown('.wsWest nav[aria-label="Manage Product"]'));
    expect(button(".wsWest .wsSession").getAttribute("aria-current")).toBe("true");
    button(".wsBack").click();
    await until("Product home", () => shown(menu));
    expect(button(".wsBack").title).toBe("Back to Products");
    button(".wsBack").click();
    await until("Products again", () => shown("a.wsProducts"));
    expect(shown(menu)).toBe(false);
    expect(current().address).toBe("/p/lantern");
    expect(button(".wsWest .wsSession").getAttribute("aria-current")).toBe("true");
    expect(listeners).toHaveLength(1);
    expect(listeners[0]?.closed).toBe(false);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it.each([true, false])("respects Linked (%s) when selecting another session on the same record from the Product list", async linked => {
    requests = [session, { ...session, id: "second", conversation_title: "Second session" }];
    const calls = draw();
    await loaded(calls);
    if (!linked) button(".sessionLink").click();
    button(".wsBrand").click();
    await until("Product list", () => shown("a.wsProducts"));
    button('.wsSession:not([aria-current="true"])').click();
    await until("second session", () => listeners.at(-1)?.url === "/session/second/stream");
    expect(shown(".wsPage")).toBe(linked);
    expect(shown("a.wsProducts")).toBe(!linked);
    expect(current().address).toBe(feature);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("shows the same conversation's Runs again from the Product list", async () => {
    requests = [session];
    const calls = draw("/p/lantern?v=2&tab=runs&session=session-1");
    await loaded(calls);
    button(".wsBrand").click();
    await until("Product list", () => shown("a.wsProducts"));
    await openMenu();
    button(".conversationRuns").click();
    await until("history", () => shown(".conversationFilter"));
    expect(button(".conversationFilter strong").textContent).toBe(session.conversation_title);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("keeps a single terminal during full-screen browsing, rail toggles and theme changes", async () => {
    requests = [session];
    const calls = draw();
    await loaded(calls);
    const space = button(".workspace");
    expect(app.querySelectorAll(".wsPanel")).toHaveLength(1);
    button(".wsPanel").click();
    await until("collapsed", () => space.dataset.left==="false");
    button(".wsPanel").click();
    await until("open", () => space.dataset.left==="true");
    button(".wsFull").click();
    await until("full", () => space.dataset.full==="true");
    expect(shown(".wsBrand")).toBe(true);
    document.dispatchEvent(new KeyboardEvent("keydown", { key:"Escape", bubbles:true }));
    await until("restored", () => space.dataset.full==="false");
    expect(space.dataset.left).toBe("true");
    button(".wsThemes button").click();
    await until("themes", () => !!app.querySelector(".wsThemeList"));
    button(".wsThemeList button:nth-child(3)").click();
    await until("pine", () => document.documentElement.dataset.workspaceTheme==="pine");
    expect(localStorage.getItem("provost.workspace.theme")).toBe("Pine");
    expect(listeners).toHaveLength(1);
    expect(listeners[0]!.closed).toBe(false);
    expect(calls.every(c=>c.method==="GET")).toBe(true);
  });

  it("switches between just the workspace and session on a phone, keeping Product navigation in the workspace", async () => {
    vi.spyOn(window, "innerWidth", "get").mockReturnValue(390);
    const calls = draw("/");
    await loaded(calls);
    const tabs = [...app.querySelectorAll<HTMLButtonElement>(".wsMobile button:not(.wsSearch)")];
    expect(tabs.map(b => b.textContent)).toEqual(["Workspace", "Session"]);
    const selected = () => button('.wsMobile [aria-current="true"]').textContent;
    await until("Products", () => shown("a.wsProducts"));
    button("a.wsProducts").click();
    await until("Product", () => shown('.wsWest nav[aria-label="Product"]'));
    expect(selected()).toBe("Workspace");
    tabs[1]!.click();
    await until("session", () => selected() === "Session");
    tabs[0]!.click();
    await until("workspace", () => selected() === "Workspace");
    button(".wsBrand").click();
    await until("Product list", () => shown("a.wsProducts"));
    expect(current().address).toBe("/p/lantern");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("restores the selected saved conversation only on demand and offers a separate new session", async () => {
    requests = [{ ...session, live: false, id: "old" }, { ...session, thing: "FEA-9", id: "nearby" }];
    const calls = draw("/p/lantern/f/FEA-9?v=2");
    await loaded(calls);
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

  it("names the worker's Task when it covers the Feature in view", async () => {
    requests = [{ ...session, kind: "work", thing: "TSK-3", features: ["FEA-8"], title: "Store comments" }];
    const calls = draw();
    await loaded(calls);
    await until("Task", () => context() === "Store comments");
    expect(button("#sessionPanel").getAttribute("aria-label")).toContain("TSK-3 for FEA-8");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("distinguishes organizing Sources from a Products conversation on Uploads", async () => {
    requests = [
      { ...session, id: "upload", kind: "sources", title: "Organizing Sources", thing: undefined },
      { ...session, id: "home", product: undefined, line: undefined, thing: undefined, run: "RUN-5" },
    ];
    const calls = draw("/uploads");
    await loaded(calls);
    await until("Sources", () => context() === "Organizing Sources");
    expect(button(".wsSession[aria-current=true]").textContent).toContain("Organizing Sources");
    expect(button(".wsTabs [aria-selected=true]").textContent).toBe("Organizing Sources");
    await openMenu();
    choices()[1]!.click();
    await until("Products", () => context() === "Products");
    expect(current().address).toBe("/");
    await openMenu();
    expect(app.querySelector('.agentMenu a[href*="/agent-runs/"]')?.getAttribute("href")).toBe("/agent-runs/RUN-5");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("rejects start controls on the previous page during navigation", async () => {
    let pending = false;
    const calls = draw(feature, undefined, undefined, () => pending);
    await loaded(calls);
    pending = true;
    go("/p/lantern/f/FEA-9?v=2");
    button(".wsNew").click();
    button(".sessionStart button").click();
    await Promise.resolve();
    expect(calls.every(c => c.method === "GET")).toBe(true);
    expect(listeners).toHaveLength(0);
  });

  it("will not attach an old launch to the next record or start work there", async () => {
    let finish!: () => void;
    const calls = draw(feature, new Promise<void>(resolve => { finish = resolve; }));
    await loaded(calls);
    button(".sessionStart button").click();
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
    await until("enter", () => !!app.querySelector(".wsPage button"));
    await until("worker", () => listeners.length === 1);
    expect(listeners[0]?.url).toBe("/session/worker/stream");
    expect(context()).toBe("Comments");
    expect(calls.find(c => c.path === "/api/conversation")?.query.get("line")).toBe("2");
    expect(button(".wsTabs [role=tablist]").getAttribute("aria-label")).toBe("Lantern sessions");
    await openMenu();
    expect(app.querySelector('.agentMenu a[href*="sources=add"]')?.getAttribute("href")).toContain("v=2");
    expect(choices()).toHaveLength(3);
    expect(choices()[2]?.getAttribute("aria-current")).toBe("true");
    choices()[1]!.click();
    await until("discussion", () => listeners.length === 2);
    expect(listeners[1]?.url).toBe("/session/talk/stream");
    expect(context()).toBe("About RUN-2");
    expect(button(".wsTabs [aria-selected=true]").title).toContain("RUN-9");
    button(".wsPage button").click();
    await until("worker again", () => listeners.length === 3);
    expect(listeners[2]?.url).toBe("/session/worker/stream");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("moves focus with arrow keys and switches streams only when a session is selected", async () => {
    requests = [session, { ...session, id: "session-2", title: "Review", run: "RUN-3", runs: ["RUN-3"] }];
    const calls = draw();
    await loaded(calls);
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
    expect(app.querySelector('.agentMenu a[href*="/run/"]')?.textContent).toContain("RUN-3");
    choices()[0]!.click();
    await until("back to first", () => listeners.length === 3);
    expect(listeners[1]?.closed).toBe(true);
    expect(listeners[2]?.url).toBe(listeners[0]?.url);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("distinguishes namesakes in different Products without moving the current selection", async () => {
    requests = [session, { ...session, id: "second", run: "RUN-3", conversation_title: "Add replies to comments" },
      { ...session, id: "third", product: "books" }];
    const calls = draw();
    await loaded(calls);
    await until("first", () => listeners.length === 1);
    await openMenu();
    expect(choices()).toHaveLength(3);
    expect(choices().map(c => c.querySelector(".conversationName")?.textContent))
      .toEqual(["Can readers edit a comment?", "Add replies to comments", "Can readers edit a comment?"]);
    expect(choices()[0]?.textContent).toContain("Lantern · Line 2 · FEA-8");
    expect(choices()[2]?.textContent).toContain("Reading Log · Line 2 · FEA-8");
    expect(choices()[0]?.getAttribute("aria-current")).toBe("true");
    expect(choices()[2]?.getAttribute("aria-current")).toBeNull();
  });

  it("filters by earlier Runs and opens the exact session and Variation on Enter", async () => {
    requests = [session, { ...session, id: "default", line: 3 }, {
      ...session, id: "chosen", line: 3, runs: ["RUN-41", "RUN-52"], run: "RUN-52",
    }];
    const calls = draw();
    await loaded(calls);
    await until("first session", () => listeners.length === 1);
    await openMenu();
    const field = app.querySelector<HTMLInputElement>(".sessionList input")!;
    field.focus();
    field.value = "nothing matches";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    await until("no matches", () => choices().length === 0);
    expect(app.querySelector(".sessionList")?.textContent).toContain("No matching sessions");
    field.value = "run-41";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    await until("one match", () => choices().length === 1);
    expect(choices()[0]?.textContent).toContain("Line 3");
    expect(listeners).toHaveLength(1);
    field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await until("selected", () => listeners.at(-1)?.url === "/session/chosen/stream");
    expect(current().address).toBe("/p/lantern/f/FEA-8?v=3");
    expect(listeners).toHaveLength(2);
    await openMenu();
    expect(choices()).toHaveLength(3);
    expect(choices()[2]?.getAttribute("aria-current")).toBe("true");
    go(feature);
    await until("first selection", () => listeners.at(-1)?.url === "/session/session-1/stream");
    go("/p/lantern/f/FEA-8?v=3");
    await until("remembered", () => listeners.at(-1)?.url === "/session/chosen/stream");
    expect(calls.every(call => call.method === "GET")).toBe(true);
  });

  it("makes the global picker available on a page with no agent without starting work", async () => {
    requests = [session, { ...session, id: "other", live: false, thing: "FEA-9" }];
    const calls = draw("/");
    // Clicking before the global list arrives must not look like a first launch.
    await loaded(calls);
    await until("no current session", () => !!app.querySelector(".sessionStart"));
    await openMenu();
    expect(choices()).toHaveLength(2);
    expect(app.querySelector(".sessionChoice [aria-current]")).toBeNull();
    choices()[0]!.click();
    await until("existing terminal", () => listeners.at(-1)?.url === "/session/session-1/stream");
    expect(current().address).toBe(feature);
    go("/p/lantern/f/FEA-9?v=2");
    await until("saved conversation", () => !!app.querySelector(".sessionStart"));
    await openMenu();
    expect(choices()[1]?.textContent).toContain("saved");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("forgets a saved selection when Back interrupts its page load", async () => {
    let loading = false;
    requests = [session, { ...session, id: "archived", thing: "FEA-9", live: false }];
    const calls = draw(feature, undefined, undefined, () => loading);
    await loaded(calls);
    await until("first session", () => listeners.length === 1);
    await openMenu();
    loading = true;
    choices()[1]!.click();
    await until("leaving", () => current().address !== feature);
    const destination = current().address;
    expect(destination).toBe("/p/lantern/f/FEA-9?v=2");
    loading = false;
    go(feature);
    await until("back at Feature", () => current().address === feature);
    go(destination);
    await until("offer resume", () => !!app.querySelector(".sessionStart"));
    expect(calls.some(c => c.path === "/api/session/open")).toBe(false);
    expect(listeners).toHaveLength(1);
  });

  it.each([true, false])("resumes only the selected saved ID across records when linked is %s", async linked => {
    requests = [session, { ...session, id: "existing", thing: "FEA-9" },
      { ...session, id: "archived", thing: "FEA-9", live: false, conversation_title: "What changed?" }];
    const calls = draw();
    await loaded(calls);
    await until("first session", () => listeners.length === 1);
    if (!linked) button(".sessionLink").click();
    await openMenu();
    choices()[2]!.click();
    await until("resumed", () => listeners.at(-1)?.url === "/session/archived/stream");
    expect(current().address).toBe(linked ? "/p/lantern/f/FEA-9?v=2" : feature);
    expect(listeners).toHaveLength(2);
    expect(calls.filter(c => c.path === "/api/session/open").map(c => c.body)).toEqual([
      { session: "archived", cols: 100, rows: 20 },
    ]);
  });

  it("explains an unavailable history link without joining another session", async () => {
    requests = [{ ...session, thing: undefined }];
    const calls = draw("/p/lantern?v=2&tab=runs&session=missing");
    await loaded(calls);
    await until("missing conversation", () => !!app.querySelector(".sessionStart")?.textContent?.includes("unavailable here"));
    expect(listeners).toHaveLength(0);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("keeps saved history on the original Feature without joining its other live conversation", async () => {
    requests = [session, { ...session, id: "saved", live: false, conversation_title: "Earlier design" }];
    const calls = draw();
    await loaded(calls);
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
    await until("started", () => listeners.length === 1);
    expect(listeners[0]?.url).toBe("/session/session-1/stream");
    await openMenu();
    expect(choices().map(c => c.querySelector(".conversationName")?.textContent)).toEqual(["New conversation", session.conversation_title, "Unsent draft"]);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("can start a new session here and detach it from the picker", async () => {
    requests = [{ ...session, id: "existing" }];
    const calls = draw();
    await loaded(calls);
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
    expect(app.querySelector(".wsPage button")).toBeNull();
    expect(current().address).toBe("/p/lantern/run/RUN-11?v=2");
    await loaded(calls);
    button(".sessionStart button").click();
    await until("context", () => listeners.length === 1);
    const opens = calls.filter(c => c.method === "POST");
    expect(opens.map(c => c.body)).toEqual([
      { view_run: "RUN-11", product: "lantern", line: 2, cols: 100, rows: 20 },
    ]);
    expect(app.querySelector(".sessionMessage[role=alert]")).toBeNull();
    expect(sessionHref({ ...session, view_run: "RUN-11" })).toBe("/p/lantern/run/RUN-11?v=2");
  });

  it("keeps unread replies with their conversation until Requests is opened there", async () => {
    requests = [session];
    const calls = draw();
    const badge = () => app.querySelector(".wsUnread")?.textContent;
    await until("initial conversation", () => calls.some(c => c.path === "/api/conversation"));
    replies = 8;
    go(feature + "&tab=sources");
    await until("eight replies", () => badge() === "8");
    go("/p/lantern?v=2");
    await until("no Feature badge at Product", () => !badge());
    go(feature);
    await until("unread on return", () => badge() === "8");
    await openMenu();
    const count = button(".requestCount");
    expect(count.textContent).toBe("8");
    count.click();
    await until("Requests", () => !!app.querySelector("#talk:not(.folded) textarea"));
    button(".wsBack").click();
    await until("closed", () => !app.querySelector("#talk:not(.folded)"));
    expect(badge()).toBeUndefined();
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });


  it("keeps the terminal live while Requests and Add Sources use the navigation rail", async () => {
    requests = [session];
    const calls = draw();
    await loaded(calls);
    await openMenu();
    action("Requests").click();
    await until("Requests", () => !!app.querySelector(".wsWest #talk:not(.folded) textarea"));
    expect(listeners[0]?.closed).toBe(false);
    await openMenu();
    expect(button('.agentMenu a[href*="sources=add"]').getAttribute("href")).toBe(feature + "&sources=add");
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });
});

describe("unlinked Agent panel", () => {
  const product = "/p/lantern?v=2";
  const productAgent = { ...session, id: "plan", thing: undefined, title: "Lantern", conversation_title: "Review the plan" };
  const link = () => button(".sessionLink");
  const jump = () => app.querySelector(".wsJump")?.getAttribute("href");

  async function unlink(address = feature) {
    const calls = draw(address);
    await loaded(calls);
    await until("first terminal", () => listeners.length === 1);
    expect(link().getAttribute("aria-pressed")).toBe("true");
    link().click();
    await until("unlinked", () => link().getAttribute("aria-pressed") === "false");
    return calls;
  }

  it("keeps navigation and session selection independent until an explicit jump or relink", async () => {
    requests = [session, productAgent, { ...session, id: "share", thing: "FEA-9", conversation_title: "Sharing books" }];
    const calls = await unlink();
    go(product);
    await until("jump back to comments", () => jump() === feature);
    expect(listeners[0]?.closed).toBe(false);
    await openMenu();
    choices().find(choice => choice.textContent?.includes("Sharing books"))!.click();
    await until("sharing terminal", () => listeners.at(-1)?.url === "/session/share/stream");
    expect(current().address).toBe(product);
    expect(jump()).toBe("/p/lantern/f/FEA-9?v=2");
    go(jump()!);
    expect(current().thing).toBe("FEA-9");
    expect(link().getAttribute("aria-pressed")).toBe("false");
    go(product);
    await until("still watching sharing", () => jump() === "/p/lantern/f/FEA-9?v=2");
    expect(listeners.at(-1)?.closed).toBe(false);
    link().click();
    await until("relinked to the page", () => listeners.at(-1)?.url === "/session/plan/stream");
    expect(link().getAttribute("aria-pressed")).toBe("true");
    expect(current().address).toBe(product);
    expect(listeners.map(stream => stream.url)).toEqual([
      "/session/session-1/stream", "/session/share/stream", "/session/plan/stream",
    ]);
    expect(listeners.filter(stream => !stream.closed)).toHaveLength(1);
    expect(calls.some(c => c.path === "/api/session/open")).toBe(false);
  });

  it.each(["ends", "disappears"])("never switches to another live agent when the pinned session %s", async change => {
    requests = [session, productAgent];
    const calls = await unlink();
    go(product);
    await until("pinned elsewhere", () => jump() === feature);
    requests = [productAgent];
    if (change === "ends") requests.push({ ...session, live: false, state: "ended", detail: "Comments session closed." });
    window.dispatchEvent(new Event("online"));
    await until("original stream closed", () => !!listeners[0]?.closed);
    await openMenu();
    expect(listeners).toHaveLength(1);
    expect(choices().find(choice => choice.textContent?.includes("Review the plan"))?.getAttribute("aria-current")).toBeNull();
    expect(current().address).toBe(product);
    expect(calls.some(c => c.path === "/api/session/open")).toBe(false);
  });

  it("leaves Requests open when switching unlinked agent tabs", async () => {
    requests = [session, productAgent];
    const calls = await unlink();
    await openMenu();
    action("Requests").click();
    await until("Requests", () => !!app.querySelector("#talk:not(.folded) textarea"));
    button(".wsTabs .wsTab:nth-child(2) [role=tab]").click();
    await until("picked", () => listeners.at(-1)?.url === "/session/plan/stream");
    expect(app.querySelector("#talk:not(.folded) textarea")).toBeTruthy();
    expect(current().address).toBe(feature);
    expect(calls.every(c => c.method === "GET")).toBe(true);
  });

  it("targets Requests and New session here at the page while another agent is pinned", async () => {
    requests = [productAgent];
    const calls = await unlink(product);
    go(feature);
    await until("Product pinned", () => jump() === product);
    await openMenu();
    action("Requests").click();
    await until("Feature requests", () => !!app.querySelector("#talk:not(.folded) textarea"));
    expect(app.querySelector("#talk .lvb")?.textContent).toContain("FEA-8");
    expect(calls.some(c => c.path === "/api/session/open")).toBe(false);
    await openMenu();
    action("New session here").click();
    await until("new Feature terminal", () => listeners.at(-1)?.url === "/session/session-1/stream");
    expect(calls.filter(c => c.path === "/api/session/open").map(c => c.body)).toEqual([
      expect.objectContaining({ product: "lantern", line: 2, thing: "FEA-8", fresh: true }),
    ]);
    expect(current().address).toBe(feature);
  });
});
