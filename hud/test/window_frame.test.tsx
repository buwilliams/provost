// Provost's window on DEV, the frame's own page: it trades its code once, keeps the token in its own storage and
// sends it as a Bearer header on every call; it draws the breadcrumb, the banner and what changed on the screen;
// About follows what he points at; his words go with the screen's address and the thing pointed at; and when the
// session ends it says so, with the way to the HUD.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Conversation, PlaceAt, WindowSession } from "../src/api";
import { SINCE_MS, Window } from "../src/window/Window";
import { FEA8, LANTERN, OUT2, PRODUCTS, REL2, frame } from "./frame_made_up";
import { featurePlace, productPlace } from "./pages_made_up";
import { enter, reply, say, type, until } from "./speak_made_up";
import { FEA9_LINK, changedRead, commit, managed } from "./vet_made_up";

const DEV = "http://dev.test:8792";
const SESSION: WindowSession = { token: "tok-made-up-1", product: "lantern", line: 1, dev_origin: DEV, hud: "http://provost.test", expires_ms: 0 };

interface Called {
  method: string;
  path: string;
  query: Record<string, string>;
  body: Record<string, unknown> | null;
  bearer: string | null;
  credentials: string | undefined;
}
type Answer = unknown | { status: number; body: unknown };

let root: HTMLElement;
let calls: Called[];
let told: { message: Record<string, unknown>; to: string }[];
let handlers: Record<string, (call: Called) => Answer>;

function setAddress(address: string): void {
  (window as unknown as { happyDOM: { setURL(url: string): void } }).happyDOM.setURL(address);
}

/** The product page's script, speaking to the frame. */
function fromPage(data: unknown, origin = DEV): void {
  window.dispatchEvent(new MessageEvent("message", { data, origin, source: window.parent }));
}

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const asked = (path: string) => calls.filter((call) => call.path === path);
const toldOf = (kind: string) => told.filter((t) => t.message.type === kind);

/**
 * Changes on the made-up screen. The product itself: a commit by TSK-7 he has not seen, a commit for FEA-9 he has
 * vetted, and an older commit by TSK-7 again. The project management: a document and a Task made, which changed
 * nothing on the screen.
 */
function screenChanges() {
  return changedRead(
    [
      commit("4f2a91c07b3e", { title: "Show who wrote a comment", dev: "not_on_dev", seen_ms: null }),
      commit("9b1d3e5a0c11", { at_ms: Date.UTC(2026, 2, 21, 9, 12), tasks: [], features: [FEA9_LINK], vetted_ms: 1 }),
      commit("77aa00bb11cc", { at_ms: Date.UTC(2026, 2, 20, 9, 0) }),
    ],
    [managed("d-141", { at_ms: Date.UTC(2026, 2, 21, 9, 12), vetted_ms: 1 }), managed("e-138", { at_ms: Date.UTC(2026, 2, 20, 9, 0) })],
  );
}

const ON_SCREEN = { screen: "/shelves?sort=added", mark: null, label: null, text: null, path: null };

/** What was said on this screen, and something said elsewhere on the line, which the window leaves to the HUD. */
function conversation(
  says = [
    say(1, { text: "Why is this list so long?", pointed: ON_SCREEN, from: "window", replies: [reply(1, { text: "It lists every page.", can_take_back: true, offers: [{ label: "Pause it", command: "pause", input: { product: "lantern" }, spends: false }] })] }),
    say(2, { text: "Is the reading list on DEV yet?" }),
  ],
): Conversation {
  return { frame: frame([PRODUCTS, LANTERN]), about: null, says, more: false };
}

beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  calls = [];
  told = [];
  window.sessionStorage.clear();
  setAddress("http://provost.test/window#code=abc123");
  vi.spyOn(window, "postMessage").mockImplementation(((message: Record<string, unknown>, to: string) => void told.push({ message, to })) as typeof window.postMessage);
  handlers = {
    "POST /window/session": () => SESSION,
    "GET /api/place": (call) => {
      if (call.query.thing === "FEA-9") {
        const at = featurePlace();
        return { ...at, frame: frame([PRODUCTS, LANTERN, OUT2, REL2, { ...FEA8, id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" }]) } satisfies PlaceAt<"feature">;
      }
      if (call.query.thing !== undefined) return { status: 404, body: { error: { code: "not_found", message: "There is no " + call.query.thing + " in Lantern." } } };
      return productPlace();
    },
    "GET /api/changed": () => screenChanges(),
    "GET /api/window/progress": () => ({ feedback: "analyze" }),
    "GET /api/conversation": () => conversation(),
    "GET /api/since": () => ({ product: "lantern", change: 142, gap: false, changes: [] }),
  };
  vi.stubGlobal("fetch", async (input: RequestInfo | URL, init: RequestInit = {}) => {
    const url = new URL(String(input), "http://provost.test");
    const headers = (init.headers ?? {}) as Record<string, string>;
    const call: Called = { method: init.method ?? "GET", path: url.pathname, query: Object.fromEntries(url.searchParams), body: typeof init.body === "string" ? JSON.parse(init.body) : null, bearer: headers.Authorization ?? null, credentials: init.credentials };
    calls.push(call);
    const handler = handlers[call.method + " " + call.path];
    if (handler === undefined) return new Response(JSON.stringify({ error: { code: "not_found", message: "The test's kernel has no " + call.path + "." } }), { status: 404 });
    const answer = handler(call);
    if (answer !== null && typeof answer === "object" && "status" in answer && "body" in answer) return new Response(JSON.stringify((answer as { body: unknown }).body), { status: (answer as { status: number }).status });
    return new Response(JSON.stringify(answer), { status: 200 });
  });
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

/** The window drawn, its session traded, and the page's hello heard. */
async function opened(features = ["FEA-9", "TSK-7"]): Promise<void> {
  render(<Window />, root);
  await until("the window says it is ready", () => toldOf("ready").length === 1);
  root.querySelector<HTMLButtonElement>(".w-agent")!.click();
  fromPage({ provost: 1, type: "hello", screen: "/shelves?sort=added", title: "Reading list", features });
  await until("what changed is drawn", () => root.querySelector(".ws") !== null && root.querySelector(".wstrip") !== null && root.querySelector(".wt .me") !== null);
}

describe("the window on DEV: its session", () => {
  it("trades the code once, takes it out of the address, and keeps the token in its own sessionStorage, not a cookie", async () => {
    await opened();
    const trades = asked("/window/session");
    expect(trades.map((call) => [call.method, call.body, call.bearer])).toEqual([["POST", { code: "abc123" }, null]]);
    expect(window.location.hash).toBe("");
    expect(JSON.parse(window.sessionStorage.getItem("provost-window")!).token).toBe("tok-made-up-1");
    expect(document.cookie).toBe("");
  });

  it("sends the token as a Bearer header on every call, with no cookie, naming its own Product and line", async () => {
    await opened();
    const api = calls.filter((call) => call.path.startsWith("/api/"));
    expect(api.length).toBeGreaterThanOrEqual(3);
    for (const call of api) {
      expect([call.path, call.bearer, call.credentials]).toEqual([call.path, "Bearer tok-made-up-1", "omit"]);
      expect(call.query.product).toBe("lantern");
    }
    expect(new Set(api.map((call) => call.path))).toEqual(new Set(["/api/place", "/api/changed", "/api/conversation", "/api/window/progress"]));
  });

  it("on a later page, with no code, uses the token it holds and trades nothing", async () => {
    window.sessionStorage.setItem("provost-window", JSON.stringify(SESSION));
    setAddress("http://provost.test/window");
    await opened();
    expect(asked("/window/session")).toEqual([]);
    expect(asked("/api/place")[0]!.bearer).toBe("Bearer tok-made-up-1");
  });

  it("says the session has ended, with a link to the HUD, when the code is refused", async () => {
    handlers["POST /window/session"] = () => ({ status: 403, body: { error: { code: "not_allowed", message: "That code was used already." } } });
    render(<Window />, root);
    await until("it says so", () => root.querySelector(".ended") !== null);
    expect(text(".ended")[0]).toContain("This window's session has ended.");
    expect(root.querySelector(".ended a")?.getAttribute("href")).toBe("/");
    expect(calls.filter((call) => call.path.startsWith("/api/"))).toEqual([]);
    expect(window.sessionStorage.getItem("provost-window")).toBeNull();
  });

  it("says the session has ended when it holds no session and was given no code", async () => {
    setAddress("http://provost.test/window");
    render(<Window />, root);
    await until("it says so", () => root.querySelector(".ended") !== null);
    expect(calls).toEqual([]);
  });

  it("says the session has ended on a 401, forgets the token, and lets him take the window off the page", async () => {
    await opened();
    handlers["POST /api/say"] = () => ({ status: 401, body: { error: { code: "not_signed_in", message: "This window's session has ended." } } });
    const box = root.querySelector<HTMLTextAreaElement>(".sayrow textarea")!;
    type(box, "Is this on DEV yet?");
    enter(box);
    await until("it says so", () => root.querySelector(".ended") !== null);
    expect(text(".ended")[0]).toContain("This window's session has ended.");
    expect(window.sessionStorage.getItem("provost-window")).toBeNull();
    expect(root.querySelector(".sayrow")).toBeNull();
    root.querySelector<HTMLButtonElement>(".win.over button.fold")!.click();
    expect(told[told.length - 1]).toEqual({ to: DEV, message: { provost: 1, type: "end" } });
  });

  it("asks 'since' every five seconds while open, reads again when the number moved, and not while folded", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    await opened();
    const before = asked("/api/place").length;
    vi.advanceTimersByTime(SINCE_MS);
    await until("since is asked", () => asked("/api/since").length === 1);
    expect(asked("/api/since")[0]!.query).toEqual({ product: "lantern", after: "142" });
    await new Promise((done) => setTimeout(done, 10));
    expect(asked("/api/place").length).toBe(before);
    handlers["GET /api/since"] = () => ({ product: "lantern", change: 143, gap: false, changes: [] });
    vi.advanceTimersByTime(SINCE_MS);
    // The place is read again, and with it the lines the screen can be flipped between.
    await until("the window reads again", () => asked("/api/place").length > before && asked("/api/changed").length === 2 && asked("/api/conversation").length === 2);
    const fold = [...root.querySelectorAll<HTMLButtonElement>("button.fold")].pop()!;
    fold.click();
    await until("it is folded", () => root.querySelector(".win.folded") !== null);
    // The fold is drawn first and takes effect a moment after.
    await new Promise((done) => setTimeout(done, 30));
    const sinces = asked("/api/since").length;
    vi.advanceTimersByTime(SINCE_MS * 3);
    await new Promise((done) => setTimeout(done, 10));
    expect(asked("/api/since").length).toBe(sinces);
  });
});

describe("the window on DEV: what it draws", () => {
  it("draws the breadcrumb ending in the screen's title and 'on DEV', and the Product with whether anything runs, with none of the banner's figures", async () => {
    await opened();
    expect(text(".win-h .crumbs a")).toEqual(["Products", "Lantern"]);
    expect(text(".win-h .crumbs .here")).toEqual(["Reading list, on DEV"]);
    // The panel's one focus is the conversation about the screen: the strip is the Product's line and nothing else.
    expect([...root.querySelector(".wstrip")!.children].map((e) => e.className)).toEqual(["sj"]);
    expect(root.querySelector(".wstrip .sj")!.getAttribute("href")).toBe("/p/lantern");
    expect(text(".wstrip .sj")[0]).toMatch(/^Lantern\s*(Paused\.|Nothing is running\.|\d+ running\.)$/);
    expect(root.querySelectorAll(".wstrip .m, .wstrip .mh, .wstrip .mv").length).toBe(0);
    expect(root.querySelector(".wstrip")!.textContent).not.toMatch(/Velocity|Pace|Estimate|Needs you/);
    expect(root.querySelector("#rail")).toBeNull();
  });

  it("asks what changed for the Features and Tasks the screen names, numbers each, and sends the numbers as marks", async () => {
    await opened();
    expect(asked("/api/changed")[0]!.query).toEqual({ product: "lantern", line: "1", features: "FEA-9,TSK-7" });
    // Only the product itself is listed: what was done to the plan changed nothing on this screen.
    expect(text(".ws .sec")).toEqual(["Changed on this screen 3"]);
    // Two changes by the same Task share its one dot and its number.
    expect(text(".wl li .mk")).toEqual(["1", "2", "1"]);
    expect([...root.querySelectorAll(".wl li")].map((li) => li.getAttribute("data-change"))).toEqual(["c-4f2a91c07b3e", "c-9b1d3e5a0c11", "c-77aa00bb11cc"]);
    expect(text(".wl li:first-child small")).toEqual(["FEA-8 · TSK-7 · not on DEV yet · not seen"]);
    expect([...root.querySelectorAll(".wl button.vet")].map((b) => b.getAttribute("aria-checked"))).toEqual(["false", "true", "false"]);
    await until("the marks are sent", () => ((toldOf("marks").pop()?.message.marks as unknown[] | undefined) ?? []).length > 0);
    const marks = toldOf("marks").pop()!;
    // One dot for each thing the screen marks, however many changes are tied to it.
    expect(marks).toEqual({ to: DEV, message: { provost: 1, type: "marks", marks: [{ n: 1, mark: "TSK-7" }, { n: 2, mark: "FEA-9" }] } });
  });

  it("ticks 'vetted' and its undo, and marks one seen, each with the change's id, then reads what changed again", async () => {
    await opened();
    handlers["POST /api/vetted"] = () => ({ marked: [], counts: { total: 3, not_seen: 0, not_vetted: 0 }, change: 143 });
    handlers["POST /api/seen"] = handlers["POST /api/vetted"]!;
    root.querySelector<HTMLButtonElement>('.wl li[data-change="c-4f2a91c07b3e"] button.vet')!.click();
    await until("read again", () => asked("/api/changed").length === 2);
    root.querySelector<HTMLButtonElement>('.wl li[data-change="c-9b1d3e5a0c11"] button.vet')!.click();
    await until("read again", () => asked("/api/changed").length === 3);
    root.querySelector<HTMLButtonElement>(".wl button.ns")!.click();
    await until("read again", () => asked("/api/changed").length === 4);
    expect(calls.filter((call) => call.method === "POST" && call.path.startsWith("/api/")).map((call) => [call.path, call.body, call.bearer])).toEqual([
      ["/api/vetted", { product: "lantern", line: 1, change: "c-4f2a91c07b3e" }, "Bearer tok-made-up-1"],
      ["/api/vetted", { product: "lantern", line: 1, change: "c-9b1d3e5a0c11", undo: true }, "Bearer tok-made-up-1"],
      ["/api/seen", { product: "lantern", line: 1, change: "c-4f2a91c07b3e" }, "Bearer tok-made-up-1"],
    ]);
  });

  it("keeps the changes visible under a plain heading", async () => {
    await opened();
    expect(root.querySelector(".ws h2.sec")).not.toBeNull();
    expect(root.querySelector(".ws button.sec")).toBeNull();
    expect(root.querySelectorAll(".ws .wl li")).toHaveLength(3);
  });

  it("says so where the screen names no Feature, and lists what he has not seen on the line", async () => {
    await opened([]);
    expect(asked("/api/changed")[0]!.query).toEqual({ product: "lantern", line: "1" });
    expect(text(".ws .sub2")).toEqual(["This screen names no Feature, so what you have not seen on this line is listed."]);
    expect([...root.querySelectorAll(".wl li")].map((li) => li.getAttribute("data-change"))).toEqual(["c-4f2a91c07b3e"]);
    await new Promise((done) => setTimeout(done, 10));
    expect(toldOf("marks").pop()?.message.marks ?? []).toEqual([]);
  });

  it("draws the conversation without what is his alone in the HUD: no offer's button, no 'take it back'", async () => {
    await opened();
    expect(text(".wt .you")).toEqual(["Why is this list so long?"]);
    expect(text(".wt .pvb .said")).toEqual(["It lists every page."]);
    expect(root.querySelector(".wt .offer")).toBeNull();
    expect(root.querySelector(".wt .tb")).toBeNull();
  });

  it("folds to its head alone and tells the page its size; 'Open' brings it back", async () => {
    await opened();
    expect(toldOf("size").pop()).toEqual({ to: DEV, message: { provost: 1, type: "size", open: true } });
    [...root.querySelectorAll<HTMLButtonElement>("button.fold")].pop()!.click();
    await until("it is folded, and the page is told", () => root.querySelector(".win.folded") !== null && toldOf("size").pop()?.message.open === false);
    expect(toldOf("size").pop()).toEqual({ to: DEV, message: { provost: 1, type: "size", open: false } });
    expect(root.querySelector(".win-b")).toBeNull();
    expect(text("button.fold")).toEqual(["Open"]);
    root.querySelector<HTMLButtonElement>("button.fold")!.click();
    await until("it is open, and the page is told", () => root.querySelector(".win-b") !== null && toldOf("size").pop()?.message.open === true);
  });

  it("'Open HUD' leads to this place, and every message it sends goes to the DEV origin alone", async () => {
    await opened();
    expect(text(".win-h .openHud")).toEqual(["Open HUD"]);
    expect(root.querySelector(".win-h .openHud")?.getAttribute("href")).toBe("/p/lantern");
    expect(new Set(told.map((t) => t.to))).toEqual(new Set([DEV]));
  });
});

describe("the window on DEV: pointing and speaking", () => {
  it("About is 'this screen' until he points; his words then carry the screen's address and the Product", async () => {
    await opened();
    expect(text(".wf .lvb .l1")).toEqual(["AboutReading list"]);
    expect(text(".wf .lvb .l2")).toEqual(["this screen · selected for you"]);
    handlers["POST /api/say"] = () => ({ kind: "say", id: "SAY-2", thing: say(2), change: 143 });
    const box = root.querySelector<HTMLTextAreaElement>(".sayrow textarea")!;
    type(box, "Is the reading list on DEV yet?");
    expect(enter(box)).toBe(true);
    await until("it is sent", () => asked("/api/say").length === 1);
    expect(asked("/api/say")[0]!.body).toEqual({ product: "lantern", text: "Is the reading list on DEV yet?", about: "lantern", at: "lantern", line: 1, pointed: { screen: "/shelves?sort=added", mark: null, label: null, text: null, path: null } });
    await until("the box is emptied", () => box.value === "");
  });

  it("'Point at a thing' turns pointing on at the page; About then follows the Feature pointed at, with its path to pick from", async () => {
    await opened();
    root.querySelector<HTMLButtonElement>("button.pt")!.click();
    await until("the page is told", () => toldOf("point").length === 1);
    expect(toldOf("point")[0]).toEqual({ to: DEV, message: { provost: 1, type: "point", on: true } });
    expect(root.querySelector("button.pt")?.getAttribute("aria-pressed")).toBe("true");
    fromPage({ provost: 1, type: "pointed", screen: "/shelves?sort=added", mark: "FEA-9", label: "Add a page", text: "Add a page", path: "button#add" });
    await until("About follows, with the thing's path read", () => text(".wf .lvb .l1")[0] === "AboutFEA-9" && text(".wf .lvb .l2")[0] === "the Feature · selected for you");
    expect(text(".wf .lvb .l2")).toEqual(["the Feature · selected for you"]);
    expect(root.querySelector("button.pt")?.getAttribute("aria-pressed")).toBe("false");
    expect(text(".wf .lvm button b")).toEqual(["Lantern", "OUT-2", "REL-2", "FEA-9", "Reading list"]);
    // The breadcrumb and the conversation are the thing's own.
    expect(text(".win-h .crumbs a")).toEqual(["Products", "Lantern", "OUT-2", "REL-2", "FEA-9"]);
    expect(asked("/api/place").pop()!.query).toEqual({ product: "lantern", line: "1", thing: "FEA-9" });
    expect(asked("/api/conversation").pop()!.query).toEqual({ product: "lantern", line: "1", thing: "FEA-9" });
    expect(root.querySelector(".win-h .openHud")?.getAttribute("href")).toBe("/p/lantern/f/FEA-9");
  });

  it("sends his words word for word with what he pointed at, about that thing; Shift and Enter makes a new line", async () => {
    await opened();
    fromPage({ provost: 1, type: "pointed", screen: "/shelves?sort=added", mark: "FEA-9", label: "Add a page", text: "Add a page", path: "button#add" });
    await until("About follows, with the thing's path read", () => text(".wf .lvb .l1")[0] === "AboutFEA-9" && text(".wf .lvb .l2")[0] === "the Feature · selected for you");
    handlers["POST /api/say"] = () => ({ kind: "say", id: "SAY-2", thing: say(2, { level: FEA9_LINK }), change: 143 });
    const box = root.querySelector<HTMLTextAreaElement>(".sayrow textarea")!;
    const words = "Put the newest page first in the list,\n  not second.";
    type(box, words);
    expect(enter(box, true)).toBe(false);
    expect(asked("/api/say")).toEqual([]);
    enter(box);
    await until("it is sent", () => asked("/api/say").length === 1);
    const sent = asked("/api/say")[0]!;
    expect(sent.body).toEqual({ product: "lantern", text: words, about: "FEA-9", at: "FEA-9", line: 1, pointed: { screen: "/shelves?sort=added", mark: "FEA-9", label: "Add a page", text: "Add a page", path: "button#add" } });
    expect(sent.bearer).toBe("Bearer tok-made-up-1");
  });

  it("sends his words about the thing pointed at even before the read of its path has returned", async () => {
    await opened();
    // The read of the pointed thing's place is slow: nothing of its path has arrived when he sends.
    let slow = 0;
    vi.stubGlobal(
      "fetch",
      ((held) => async (input: RequestInfo | URL, init: RequestInit = {}) => {
        if (String(input).includes("/api/place") && String(input).includes("thing=FEA-9")) {
          slow += 1;
          await new Promise((done) => setTimeout(done, 400));
        }
        return held(input, init);
      })(globalThis.fetch),
    );
    fromPage({ provost: 1, type: "pointed", screen: "/shelves?sort=added", mark: "FEA-9", label: "Add a page", text: "Add a page", path: "button#add" });
    await until("About names what he pointed at, at once", () => text(".wf .lvb .l1")[0] === "AboutFEA-9");
    expect(text(".wf .lvb .l2")).toEqual(["what you pointed at · selected for you"]);
    handlers["POST /api/say"] = () => ({ kind: "say", id: "SAY-3", thing: say(3, { level: FEA9_LINK }), change: 143 });
    const box = root.querySelector<HTMLTextAreaElement>(".sayrow textarea")!;
    type(box, "This button should say Save a page.");
    enter(box);
    await until("it is sent", () => asked("/api/say").length === 1);
    expect(slow).toBeGreaterThan(0);
    expect(asked("/api/say")[0]!.body).toMatchObject({ about: "FEA-9", at: "FEA-9" });
    await until("the path arrives", () => text(".wf .lvb .l2")[0] === "the Feature · selected for you");
  });

  it("lets him pick a wider level above the thing pointed at, and sends that level", async () => {
    await opened();
    fromPage({ provost: 1, type: "pointed", screen: "/shelves?sort=added", mark: "FEA-9", label: null, text: "Add a page", path: "button#add" });
    await until("About follows, with the thing's path read", () => text(".wf .lvb .l1")[0] === "AboutFEA-9" && text(".wf .lvb .l2")[0] === "the Feature · selected for you");
    root.querySelector<HTMLButtonElement>(".wf .lvb")!.click();
    await until("the list opens", () => root.querySelector(".wf .lvc.open") !== null);
    root.querySelectorAll<HTMLButtonElement>(".wf .lvm button")[2]!.click();
    await until("the pick shows", () => text(".wf .lvb .l2")[0] === "the Release · picked by you");
    handlers["POST /api/say"] = () => ({ kind: "say", id: "SAY-2", thing: say(2), change: 143 });
    const box = root.querySelector<HTMLTextAreaElement>(".sayrow textarea")!;
    type(box, "Make it due 2026-03-20.");
    enter(box);
    await until("it is sent", () => asked("/api/say").length === 1);
    expect([asked("/api/say")[0]!.body!.about, asked("/api/say")[0]!.body!.at]).toEqual(["REL-2", "FEA-9"]);
  });

  it("stays 'this screen' with the thing's label shown when what he pointed at has no mark", async () => {
    await opened();
    fromPage({ provost: 1, type: "pointed", screen: "/shelves?sort=added", mark: null, label: null, text: "Shelves", path: "nav > a:nth-of-type(2)" });
    await until("the label shows", () => (text(".wf .lvm button .au")[0] ?? "").includes("Shelves"));
    expect(text(".wf .lvb .l2")).toEqual(["this screen · selected for you"]);
    handlers["POST /api/say"] = () => ({ kind: "say", id: "SAY-2", thing: say(2), change: 143 });
    const box = root.querySelector<HTMLTextAreaElement>(".sayrow textarea")!;
    type(box, "This link is hard to see.");
    enter(box);
    await until("it is sent", () => asked("/api/say").length === 1);
    expect(asked("/api/say")[0]!.body).toMatchObject({ about: "lantern", at: "lantern", pointed: { mark: null, text: "Shelves", path: "nav > a:nth-of-type(2)" } });
  });

  it("takes a mark that is not a thing of the Product as the screen, and says so", async () => {
    await opened();
    fromPage({ provost: 1, type: "pointed", screen: "/shelves?sort=added", mark: "FEA-404", label: null, text: "Old", path: "p" });
    await until("it says so", () => root.querySelector(".wt .err") !== null);
    expect(text(".wt .err")[0]).toContain("FEA-404, which is not in this Product");
    expect(text(".wf .lvb .l2")).toEqual(["this screen · selected for you"]);
  });

  it("keeps his words in the box when Provost refuses them", async () => {
    await opened();
    handlers["POST /api/say"] = () => ({ status: 503, body: { error: { code: "read_only", message: "This Product can only be read here." } } });
    const box = root.querySelector<HTMLTextAreaElement>(".sayrow textarea")!;
    type(box, "Words to keep.");
    enter(box);
    await until("the refusal shows", () => root.querySelector(".wf .err") !== null);
    expect(text(".wf .err")).toEqual(["This Product can only be read here."]);
    expect(box.value).toBe("Words to keep.");
  });

  it("ends pointing when the page tells the screen again (Escape there), and points afresh on another screen", async () => {
    await opened();
    root.querySelector<HTMLButtonElement>("button.pt")!.click();
    await until("pointing is on", () => root.querySelector("button.pt")?.getAttribute("aria-pressed") === "true");
    fromPage({ provost: 1, type: "screen", screen: "/shelves?sort=added", title: "Reading list", features: ["FEA-9", "TSK-7"] });
    await until("pointing is off", () => root.querySelector("button.pt")?.getAttribute("aria-pressed") === "false");
    fromPage({ provost: 1, type: "pointed", screen: "/shelves?sort=added", mark: "FEA-9", label: null, text: "Add a page", path: "button#add" });
    await until("About follows, with the thing's path read", () => text(".wf .lvb .l1")[0] === "AboutFEA-9" && text(".wf .lvb .l2")[0] === "the Feature · selected for you");
    fromPage({ provost: 1, type: "screen", screen: "/other", title: "Another screen", features: [] });
    await until("About is the new screen", () => text(".wf .lvb .l1")[0] === "AboutAnother screen");
    expect(text(".win-h .crumbs .here")).toEqual(["Another screen, on DEV"]);
  });

  it("ignores a message that does not come from the session's DEV origin, or is not the contract's", async () => {
    await opened();
    await new Promise((done) => setTimeout(done, 20));
    const before = text(".wf .lvb .l1");
    const reads = asked("/api/place").length;
    fromPage({ provost: 1, type: "pointed", screen: "/x", mark: "FEA-9", label: null, text: "x", path: "p" }, "http://elsewhere.test");
    fromPage({ type: "pointed", screen: "/x", mark: "FEA-9" });
    fromPage({ provost: 1, type: "pointed", mark: "FEA-9" });
    fromPage("pointed");
    await new Promise((done) => setTimeout(done, 20));
    expect(text(".wf .lvb .l1")).toEqual(before);
    expect(asked("/api/place").length).toBe(reads);
  });

  it("draws what the page sent and what an agent wrote as text", async () => {
    const EVIL = '<img src=x onerror="window.evil = 1"><script>window.evil = 1</script>';
    handlers["GET /api/changed"] = () => changedRead([commit("aaa", { title: EVIL, seen_ms: null })], []);
    render(<Window />, root);
    await until("ready", () => toldOf("ready").length === 1);
    root.querySelector<HTMLButtonElement>(".w-agent")!.click();
    fromPage({ provost: 1, type: "hello", screen: "/x", title: EVIL, features: ["FEA-8"] });
    await until("drawn", () => root.querySelector(".wl li") !== null);
    fromPage({ provost: 1, type: "pointed", screen: "/x", mark: null, label: EVIL, text: EVIL, path: EVIL });
    await until("the label shows", () => root.querySelector(".wf .lvm .au") !== null);
    expect(root.querySelector("img")).toBeNull();
    expect(root.querySelector("script")).toBeNull();
    expect((window as unknown as { evil?: number }).evil).toBeUndefined();
  });
});

describe("Feedback", () => {
  async function begin() {
    render(<Window />, root);
    await until("ready for feedback", () => toldOf("ready").length === 1);
    fromPage({ provost: 1, type: "hello", screen: "/books?secret=private", title: "Books", features: [] });
    await until("page title", () => text(".fb-target span")[0] === "Books");
    return root.querySelector<HTMLTextAreaElement>(".feedback textarea")!;
  }
  async function save(box: HTMLTextAreaElement, words: string) {
    type(box, words);
    await until("ready to save", () => !root.querySelector<HTMLButtonElement>(".fb-write button")!.disabled);
    expect(enter(box, true)).toBe(false);
    expect(enter(box)).toBe(true);
    await until("composer clear", () => box.value === "");
  }
  it("uses Product permissions automatically and offers a reload only on confirmed DEV delivery", async () => {
    const box = await begin();
    let count = 0;
    handlers["POST /api/window/feedback"] = () => ({ id: "SRC-a", number: ++count, job: count > 1 ? "JOB-" + count : undefined });
    handlers["GET /api/window/progress"] = call => call.query.note === asked("/api/window/feedback")[1]!.body!.note ?
      { state: "ready", message: "Propose a change", plan: "PLN-review" } :
      { state: "on_dev", name: "History", href: "/p/lantern/f/FEA-3" };
    await save(box, "For later.");
    expect(root.querySelector(".fb-modes")).toBeNull();
    expect(root.querySelector(".fb-policy")?.textContent).toContain("uses credits");
    await save(box, "Suggest a change.");
    await until("review", () => !!root.querySelector('.fb-progress a[href*="PLN-review"]'));
    expect(root.querySelector(".fb-progress button")).toBeNull();
    await save(box, "Add history.");
    await until("ready", () => !!root.querySelector(".fb-progress button"));
    expect(asked("/api/window/feedback").every(c => !("mode" in c.body!))).toBe(true);
    expect(asked("/api/window/progress").filter(c => c.query.note)).toHaveLength(2);
    expect(toldOf("reload")).toHaveLength(0);
    root.querySelector<HTMLButtonElement>(".fb-progress button")!.click();
    expect(toldOf("reload")).toHaveLength(1);
  });

  it("shows a single response with the range of notes the agent considered", async () => {
    const box = await begin();
    let count = 0;
    handlers["POST /api/window/feedback"] = () => ({ id: "SRC-a", number: ++count, job: "JOB-a" });
    handlers["GET /api/window/progress"] = () => ({ state: "ready", plan: "PLN-group", message: "One suggestion." });
    await save(box, "Add search.");
    await save(box, "Include authors too.");
    await until("grouped", () => root.textContent!.includes("Notes 1–2"));
    root.querySelector<HTMLButtonElement>(".fb-count")!.click();
    await until("history", () => text(".fb-history article").length === 2);
    expect(text(".fb-history .fb-progress")).toHaveLength(1);
  });

  it("checks DEV again on return before offering a previously ready change", async () => {
    const box = await begin();
    handlers["POST /api/window/feedback"] = () => ({ id: "SRC-a", number: 1, job: "JOB-a" });
    handlers["GET /api/window/progress"] = () => ({ state: "on_dev", name: "History" });
    await save(box, "Add history.");
    await until("ready", () => !!root.querySelector(".fb-progress button"));
    render(null, root);
    setAddress("http://provost.test/window");
    told = [];
    handlers["GET /api/window/progress"] = () => ({ state: "waiting_dev", name: "History" });
    await begin();
    await until("rechecked", () => root.textContent!.includes("awaiting DEV confirmation"));
    expect(root.querySelector(".fb-progress button")).toBeNull();
    expect(asked("/api/window/feedback")).toHaveLength(1);
  });

  it("keeps each draft through mode changes and lets the user cancel closing", async () => {
    const box = await begin();
    expect(asked("/api/conversation")).toHaveLength(0);
    type(box, "Not finished");
    root.querySelector<HTMLButtonElement>(".w-agent")!.click();
    await until("agent", () => !!root.querySelector(".sayrow"));
    type(root.querySelector<HTMLTextAreaElement>(".sayrow textarea")!, "Separate question");
    root.querySelector<HTMLButtonElement>(".w-mode button")!.click();
    await until("draft", () => root.querySelector<HTMLTextAreaElement>(".feedback textarea")?.value === "Not finished");
    root.querySelector<HTMLButtonElement>("button.fold")!.click();
    await until("confirm", () => text("button.fold")[0] === "Keep open");
    root.querySelector<HTMLButtonElement>("button.fold")!.click();
    await until("cancelled", () => !!root.querySelector(".w-agent"));
    expect(toldOf("end")).toHaveLength(0);
    root.querySelector<HTMLButtonElement>(".w-agent")!.click();
    await until("agent draft", () => root.querySelector<HTMLTextAreaElement>(".sayrow textarea")?.value === "Separate question");
  });

  it("keeps one walkthrough across pages and carries a saved note into an unsent Agent draft", async () => {
    let count = 0;
    handlers["POST /api/window/feedback"] = () => ({ id: "SRC-abc", number: ++count });
    const box = await begin();
    fromPage({ provost: 1, type: "pointed", screen: "/books?secret=private", text: "Share", path: "button#share" });
    await save(box, "Why twice?");
    await until("saved", () => root.textContent!.includes("Saved to Sources"));
    expect(root.querySelector(".win-b")).toBeNull();
    render(null, root);
    setAddress("http://provost.test/window");
    told = [];
    const again = await begin();
    await save(again, "Keep this.");
    await until("second", () => count === 2);
    const bodies = asked("/api/window/feedback").map(c => c.body!);
    expect(bodies[0]!.walk).toEqual(bodies[1]!.walk);
    expect(bodies[0]!.context).toMatchObject({ page: "/books", title: "Books", label: "Share" });
    expect(JSON.stringify(bodies)).not.toContain("private");
    root.querySelector<HTMLButtonElement>(".fb-count")!.click();
    await until("history", () => text(".fb-history article").length === 2);
    expect(root.querySelector<HTMLAnchorElement>(".fb-history article:last-child a")!.search).toContain("tab=sources");
    root.querySelector<HTMLButtonElement>(".fb-history article:last-child button")!.click();
    await until("draft", () => root.querySelector<HTMLTextAreaElement>(".sayrow textarea")?.value.includes("Why twice?") === true);
    expect(asked("/api/say")).toHaveLength(0);
  });
  it("accepts further notes during a failure and retries in order with the same ID", async () => {
    let count = 0;
    handlers["POST /api/window/feedback"] = () => ++count === 1 ?
      { status: 503, body: { error: { code: "busy", message: "Offline" } } } : { id: "SRC-abc", number: count - 1 };
    const box = await begin();
    await save(box, "First");
    await until("retry", () => !!root.querySelector("[role=alert] button"));
    await save(box, "Second");
    root.querySelector<HTMLButtonElement>("[role=alert] button")!.click();
    await until("both saved", () => count === 3 && root.textContent!.includes("Saved to Sources"));
    const attempts = asked("/api/window/feedback").map(c => c.body!);
    expect(attempts[0]).toEqual(attempts[1]);
    expect(attempts.every(body => !("mode" in body))).toBe(true);
    expect(attempts[2]!.text).toBe("Second");
  });
});
