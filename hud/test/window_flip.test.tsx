// The window on DEV and the lines: its head names the variation whose deployment it is over; one row gives
// the same screen in the thing's other lines; a line that is on DEV is a button that flips to it (the kernel is
// asked, as the window's own session, for that line's address with a new one-time code, and the DEV page is told to
// go there); a line that is not on DEV is dimmed and is no button. The page's script goes only where Provost says.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LineDev, LineRow, PlaceAt, WindowSession } from "../src/api";
import { Window } from "../src/window/Window";
import { FEA8, LANTERN, OUT2, PRODUCTS, REL2, frame } from "./frame_made_up";
import { FEA9_THING, LANTERN_THING, NOT_ON_DEV, mainLine, variation } from "./lines_made_up";
import { featurePlace, productPlace } from "./pages_made_up";
import { until } from "./speak_made_up";
import { changedRead } from "./vet_made_up";

const DEV = "http://dev.test:8792";
const DEV_A = "http://dev.test:8797";
const FEA9 = { ...FEA8, id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" };
const MAIN_UP: LineDev = { ...NOT_ON_DEV, state: "behind", his: false, address: DEV };
const UP: LineDev = { ...NOT_ON_DEV, state: "on_dev", address: DEV_A, since_ms: 1 };

interface Called {
  method: string;
  path: string;
  query: Record<string, string>;
  body: Record<string, unknown> | null;
  bearer: string | null;
}
type Answer = unknown | { status: number; body: unknown };

let root: HTMLElement;
let calls: Called[];
let told: { message: Record<string, unknown>; to: string }[];
let session: WindowSession;
let lines: LineRow[];
let productLines: LineRow[];
let opening: () => Answer;

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const asked = (path: string) => calls.filter((call) => call.path === path);
const segments = () => [...root.querySelectorAll(".wv .lt > *")].map((e) => [e.tagName, e.className, e.textContent]);

function setAddress(address: string): void {
  (window as unknown as { happyDOM: { setURL(url: string): void } }).happyDOM.setURL(address);
}

/** FEA-9's lines as its page lists them: the main line, A on DEV, B not, and one set aside, which is in no switch. */
function fea9Lines(own: number): LineRow[] {
  return [
    mainLine("/p/lantern/f/FEA-9", { compare_href: "/p/lantern/variations?of=FEA-9", in_view: own === 1, dev: MAIN_UP }),
    variation(4, "A", FEA9_THING, "Fold each list to one line", { in_view: own === 4, dev: UP }),
    variation(5, "B", FEA9_THING, "One table for the whole list", { in_view: own === 5 }),
    variation(7, "C", FEA9_THING, "A list with no folds", { state: "set_aside", set_aside_ms: 1 }),
  ];
}

beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  calls = [];
  told = [];
  session = { token: "tok-made-up-1", product: "lantern", line: 1, dev_origin: DEV, hud: "http://provost.test", expires_ms: 0 };
  lines = fea9Lines(1);
  productLines = [mainLine("/p/lantern", { dev: MAIN_UP })];
  opening = () => ({ address: DEV_A + "/shelves?sort=added#provost=c0de", expires_ms: 0 });
  window.sessionStorage.clear();
  setAddress("http://provost.test/window#code=abc123");
  vi.spyOn(window, "postMessage").mockImplementation(((message: Record<string, unknown>, to: string) => void told.push({ message, to })) as typeof window.postMessage);
  vi.stubGlobal("fetch", async (input: RequestInfo | URL, init: RequestInit = {}) => {
    const url = new URL(String(input), "http://provost.test");
    const headers = (init.headers ?? {}) as Record<string, string>;
    const call: Called = { method: init.method ?? "GET", path: url.pathname, query: Object.fromEntries(url.searchParams), body: typeof init.body === "string" ? JSON.parse(init.body) : null, bearer: headers.Authorization ?? null };
    calls.push(call);
    const inView = lines.find((row) => row.n === session.line) ?? productLines.find((row) => row.n === session.line) ?? null;
    let answer: Answer;
    if (call.path === "/window/session") answer = session;
    else if (call.path === "/api/place" && call.query.thing === "FEA-9") answer = { ...featurePlace({ lines }), frame: frame([PRODUCTS, LANTERN, OUT2, REL2, FEA9], { line: session.line, in_view: inView }) } satisfies PlaceAt<"feature">;
    else if (call.path === "/api/place" && call.query.thing === "FEA-8") answer = { ...featurePlace({ lines: [lines[0]!] }), frame: frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { line: session.line, in_view: inView }) } satisfies PlaceAt<"feature">;
    else if (call.path === "/api/place") answer = { ...productPlace({ lines: productLines }), frame: frame([PRODUCTS, LANTERN], { line: session.line, in_view: inView }) };
    else if (call.path === "/api/changed") answer = changedRead([], []);
    else if (call.path === "/api/conversation") answer = { frame: frame([PRODUCTS, LANTERN]), about: null, says: [], more: false };
    else if (call.path === "/api/since") answer = { product: "lantern", change: 142, gap: false, changes: [] };
    else if (call.path === "/api/window/open") answer = opening();
    else answer = { status: 404, body: { error: { code: "not_found", message: "The test's kernel has no " + call.path + "." } } };
    if (answer !== null && typeof answer === "object" && "status" in answer && "body" in answer) return new Response(JSON.stringify((answer as { body: unknown }).body), { status: (answer as { status: number }).status });
    return new Response(JSON.stringify(answer), { status: 200 });
  });
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

/** The window drawn, and the page's hello heard: a screen that FEA-9 and a Task made. */
async function opened(features = ["TSK-7", "FEA-9", "FEA-8"]): Promise<void> {
  render(<Window />, root);
  await until("the window says it is ready", () => told.some((t) => t.message.type === "ready"));
  root.querySelector<HTMLButtonElement>(".w-agent")!.click();
  window.dispatchEvent(new MessageEvent("message", { data: { provost: 1, type: "hello", screen: "/shelves?sort=added", title: "Reading list", features }, origin: session.dev_origin, source: window.parent }));
  await until("the banner is drawn", () => root.querySelector(".wstrip") !== null);
}

describe("the window on DEV: whose deployment it is over", () => {
  it("names the main line in its head, and reads the lines of the screen's first Feature on its own line", async () => {
    await opened();
    await until("the switch is drawn", () => root.querySelector(".wv") !== null);
    expect(text(".win-h .whose")).toEqual(["DEV of Lantern · main line"]);
    const read = asked("/api/place").filter((call) => call.query.thing === "FEA-9");
    expect(read.map((call) => [call.query, call.bearer])).toEqual([[{ product: "lantern", line: "1", thing: "FEA-9" }, "Bearer tok-made-up-1"]]);
  });

  it("names the variation when the DEV is a variation's own, and marks its segment", async () => {
    session = { ...session, line: 4, dev_origin: DEV_A };
    lines = fea9Lines(4);
    await opened();
    await until("the switch is drawn", () => root.querySelector(".wv") !== null);
    expect(text(".win-h .whose")).toEqual(["DEV of Lantern · variation A of FEA-9"]);
    expect(segments()).toEqual([["BUTTON", "", "main"], ["SPAN", "on", "A"], ["SPAN", "off", "B"]]);
    expect(text(".wv .w2")).toEqual(["Variation A tries: “Fold each list to one line” Choose this one ›"]);
  });
});

describe("the window on DEV: the same screen in the other lines", () => {
  it("draws the switch from the page's live lines: its own marked, one on DEV a button, one not on DEV dimmed and no button", async () => {
    await opened();
    await until("the switch is drawn", () => root.querySelector(".wv") !== null);
    expect(text(".wv .r > span:first-child, .wv .r > b")).toEqual(["This screen in", "FEA-9"]);
    expect(segments()).toEqual([["SPAN", "on", "main"], ["BUTTON", "", "A"], ["SPAN", "off", "B"]]);
    expect(root.querySelector(".wv .lt .off")?.getAttribute("aria-disabled")).toBe("true");
    // One line under the switch says so, and leads to that line's page in the HUD with the confirm open.
    expect(text(".wv .nd")).toEqual(["B is not on DEV. Put it there ›"]);
    expect(root.querySelector(".wv .nd a")?.getAttribute("href")).toBe("/p/lantern/f/FEA-9?v=5&put=5");
    expect(root.querySelector(".wv a.sbs")?.getAttribute("href")).toBe("/p/lantern/variations?of=FEA-9");
    // There is no deployment act in the window.
    expect([...root.querySelectorAll(".wv button")].map((b) => b.textContent)).toEqual(["A"]);
    expect(asked("/api/dev")).toEqual([]);
  });

  it("with several lines not on DEV leads to the side-by-side view, and says which are being put there", async () => {
    lines = [lines[0]!, { ...lines[1]!, dev: NOT_ON_DEV }, lines[2]!, variation(8, "D", FEA9_THING, "Cards", { dev: { ...NOT_ON_DEV, state: "putting" } })];
    await opened();
    await until("the switch is drawn", () => root.querySelector(".wv") !== null);
    expect(segments().map((s) => s[1])).toEqual(["on", "off", "off", "off"]);
    expect(text(".wv .nd")).toEqual(["A and B are not on DEV. Put one there ›", "D is being put on DEV, at your word."]);
    expect(root.querySelector(".wv .nd a")?.getAttribute("href")).toBe("/p/lantern/variations?of=FEA-9");
    expect(root.querySelector(".wv button")).toBeNull();
  });

  it("falls back to the Product's lines where the screen's Feature has one line only, and draws no switch with nothing to flip between", async () => {
    productLines = [mainLine("/p/lantern", { dev: MAIN_UP }), variation(2, "A", LANTERN_THING, "Try the reading list as a week planner.")];
    await opened(["FEA-8"]);
    await until("the switch is drawn", () => root.querySelector(".wv") !== null);
    expect(text(".wv .r > b")).toEqual(["Lantern"]);
    expect(root.querySelector(".wv a.sbs")?.getAttribute("href")).toBe("/p/lantern/variations");
    render(null, root);
    productLines = [mainLine("/p/lantern", { dev: MAIN_UP })];
    calls = [];
    told = [];
    await opened(["FEA-8"]);
    await until("both were read", () => asked("/api/place").filter((call) => call.query.thing === undefined).length >= 2);
    await new Promise((done) => setTimeout(done, 20));
    expect(root.querySelector(".wv")).toBeNull();
  });

  it("on the press asks the kernel as the window's own session and tells the DEV page, and only it, to go there", async () => {
    await opened();
    await until("the switch is drawn", () => root.querySelector(".wv button") !== null);
    told = [];
    root.querySelector<HTMLButtonElement>(".wv .lt button")!.click();
    await until("the page is told", () => told.some((t) => t.message.type === "go"));
    const posts = asked("/api/window/open");
    expect(posts.map((call) => [call.method, call.bearer, call.body])).toEqual([["POST", "Bearer tok-made-up-1", { product: "lantern", line: 4, path: "/shelves?sort=added" }]]);
    expect(told.filter((t) => t.message.type === "go")).toEqual([{ to: DEV, message: { provost: 1, type: "go", address: DEV_A + "/shelves?sort=added#provost=c0de" } }]);
    expect(root.querySelector(".wv .err")).toBeNull();
  });

  it("shows a refusal in the kernel's plain words, tells the page nothing, and reads the switch again", async () => {
    await opened();
    await until("the switch is drawn", () => root.querySelector(".wv button") !== null);
    opening = () => ({ status: 400, body: { error: { code: "invalid", message: "That line is not on DEV. Put it there first, from its page.", detail: { field: "line", reason: "not_on_dev" } } } });
    // It went off DEV meanwhile: the next read says so.
    lines = [lines[0]!, { ...lines[1]!, dev: NOT_ON_DEV }, lines[2]!];
    told = [];
    root.querySelector<HTMLButtonElement>(".wv .lt button")!.click();
    await until("the refusal is shown", () => root.querySelector(".wv .err") !== null);
    expect(text(".wv .err")).toEqual(["That line is not on DEV. Put it there first, from its page."]);
    expect(told.filter((t) => t.message.type === "go")).toEqual([]);
    await until("the switch is read again", () => root.querySelector(".wv button") === null);
    expect(segments()).toEqual([["SPAN", "on", "main"], ["SPAN", "off", "A"], ["SPAN", "off", "B"]]);
  });
});

describe("the script on a DEV page: 'go'", () => {
  const SCRIPT = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "public", "dev", "provost.js"), "utf8");
  const PROVOST = "http://provost.test:8791";
  const frameWindow = { postMessage: () => {} };
  let went: string[];

  function say(data: unknown, origin = PROVOST, source: unknown = frameWindow): void {
    window.dispatchEvent(new MessageEvent("message", { data, origin, source: source as MessageEventSource }));
  }

  beforeEach(() => {
    vi.restoreAllMocks();
    went = [];
    setAddress(DEV + "/shelves?sort=added#provost=abc123");
    vi.spyOn(window.location, "assign").mockImplementation((address: string | URL) => void went.push(String(address)));
    Object.defineProperty(document, "currentScript", { value: { src: PROVOST + "/dev/provost.js" }, configurable: true });
    new Function(SCRIPT)();
    Object.defineProperty(document, "currentScript", { value: null, configurable: true });
    Object.defineProperty(document.getElementById("provost-window-frame")!, "contentWindow", { value: frameWindow, configurable: true });
  });
  afterEach(() => {
    say({ provost: 1, type: "end" });
    document.body.innerHTML = "";
  });

  it("goes to the address Provost's frame gives: the same screen on another line's DEV, with its one-time code", () => {
    say({ provost: 1, type: "go", address: DEV_A + "/shelves?sort=added#provost=c0de" });
    expect(went).toEqual([DEV_A + "/shelves?sort=added#provost=c0de"]);
  });

  it("goes nowhere for a message from another origin or another window", () => {
    say({ provost: 1, type: "go", address: DEV_A + "/#provost=c0de" }, "http://elsewhere.test");
    say({ provost: 1, type: "go", address: DEV_A + "/#provost=c0de" }, DEV);
    say({ provost: 1, type: "go", address: DEV_A + "/#provost=c0de" }, PROVOST, { postMessage: () => {} });
    say({ type: "go", address: DEV_A + "/#provost=c0de" });
    expect(went).toEqual([]);
  });

  it("goes nowhere for what is not an http address carrying a code", () => {
    say({ provost: 1, type: "go", address: "javascript:alert(1)//#provost=c0de" });
    say({ provost: 1, type: "go", address: DEV_A + "/shelves" });
    say({ provost: 1, type: "go", address: "not an address" });
    say({ provost: 1, type: "go", address: 7 });
    say({ provost: 1, type: "go" });
    expect(went).toEqual([]);
  });
});
