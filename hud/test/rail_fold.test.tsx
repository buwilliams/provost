import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Held, opened } from "./rail_made_up";
import type { Live } from "../src/live";
import { parse } from "../src/router";
import { FEA8, frame, LANTERN, OUT2, PRODUCTS, REL2 } from "./frame_made_up";
import { conversation, kernelOf, reply, say, stream, type, until } from "./speak_made_up";
import type { FakeSource } from "./speak_made_up";

// The rail stands in the frame: its width and fold are set on the element it is drawn in.
// Every test here starts from a rail he has opened; what a browser that never chose draws is in rail_default.
/** The window's size, as the test's browser is told it. */
function viewport(width: number, height: number): void {
  (window as unknown as { happyDOM: { setViewport(size: { width: number; height: number }): void } }).happyDOM.setViewport({ width, height });
}

let app: HTMLElement;
let source: FakeSource;
let live: Live;
beforeEach(() => {
  window.localStorage.clear();
  opened();
  viewport(1920, 1000);
  app = document.createElement("div");
  app.id = "app";
  document.body.appendChild(app);
  ({ source, live } = stream());
});
afterEach(() => {
  render(null, app);
  app.remove();
  live.stop();
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

const AT_FEA8 = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8]);
const grip = () => app.querySelector<HTMLElement>("#talk .t-grip");
const fold = () => app.querySelector<HTMLButtonElement>("#where button.t-fold")!;
/** What this browser keeps of the rail's width. */
const keptWidth = () => window.localStorage.getItem("provost.talk.width");
const box = () => app.querySelector<HTMLTextAreaElement>("#talk textarea")!;
const tick = () => new Promise((done) => setTimeout(done, 5));
const clean = (words: string | null | undefined) => (words ?? "").replace(/\s+/g, " ").trim();

async function draw(): Promise<void> {
  render(<Held frame={AT_FEA8} route={parse("/p/lantern/f/FEA-8", "")} />, app);
  await until("the conversation is drawn", () => app.querySelector("#talk .me, #talk .hint") !== null && !clean(app.querySelector("#talk .hint")?.textContent).startsWith("Reading"));
}

function pointer(kind: string, x: number, on: HTMLElement = grip()!): void {
  on.dispatchEvent(new PointerEvent(kind, { clientX: x, pointerId: 1, button: 0, bubbles: true, cancelable: true }));
}

function key(name: string, shift = false): boolean {
  const event = new KeyboardEvent("keydown", { key: name, shiftKey: shift, bubbles: true, cancelable: true });
  grip()!.dispatchEvent(event);
  return event.defaultPrevented;
}

describe("the rail as he left it", () => {
  it("opened with no width of his own, is the stylesheet's own: nothing is set on the frame and no width is kept", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw();
    expect(window.innerWidth).toBe(1920);
    expect(app.hasAttribute("data-talk")).toBe(false);
    expect(app.style.getPropertyValue("--talk-w")).toBe("");
    expect({ ...window.localStorage }).toEqual({ "provost.talk.folded": "0" });
    // The handle stands before the conversation; the toggle is in the top bar, not in the rail.
    expect(clean(app.querySelector("#talk .t-h")?.textContent)).toBe("Provost Agent");
    expect(grip()!.getAttribute("role")).toBe("separator");
    expect(grip()!.getAttribute("aria-orientation")).toBe("vertical");
    expect(grip()!.getAttribute("aria-valuenow")).toBe("300");
    expect(grip()!.getAttribute("aria-valuemin")).toBe("240");
    expect(grip()!.getAttribute("aria-valuemax")).toBe("640");
    expect(grip()!.tabIndex).toBe(0);
    expect(app.querySelector("#talk .t-fold")).toBeNull();
    expect(app.querySelectorAll(".t-fold").length).toBe(1);
    expect(fold().textContent).toBe("Provost Agent");
    expect(fold().classList.contains("on")).toBe(true);
    expect(fold().getAttribute("aria-label")).toBe("Hide the Provost Agent");
    expect(fold().getAttribute("aria-expanded")).toBe("true");
    expect(fold().getAttribute("aria-controls")).toBe("talk");
    expect(app.querySelector("#talk-body")!.hasAttribute("hidden")).toBe(false);
  });

  it("is dragged wider and narrower by its left edge, held to its bounds, and the width is kept when he lets go", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw();
    pointer("pointerdown", 1620);
    pointer("pointermove", 1520);
    await tick();
    // The edge went 100 to the left: 100 wider. It is drawn as he drags, and kept only when he lets go.
    expect(app.getAttribute("data-talk")).toBe("set");
    expect(app.style.getPropertyValue("--talk-w")).toBe("400px");
    expect(keptWidth()).toBeNull();
    pointer("pointerup", 1500);
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("420px");
    expect(window.localStorage.getItem("provost.talk.width")).toBe("420");
    expect(grip()!.getAttribute("aria-valuenow")).toBe("420");

    // Narrower, past the least: it stops at 240.
    pointer("pointerdown", 1500);
    pointer("pointermove", 1900);
    pointer("pointerup", 1900);
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("240px");
    expect(window.localStorage.getItem("provost.talk.width")).toBe("240");
    // Wider, past the greatest: it stops at 640.
    pointer("pointerdown", 1680);
    pointer("pointermove", 100);
    pointer("pointerup", 100);
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("640px");
    // A move with no button down is not a drag.
    pointer("pointermove", 900);
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("640px");
  });

  it("a press on the handle with no move sets nothing, and a drag that is cancelled is put back", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw();
    pointer("pointerdown", 1140);
    pointer("pointerup", 1140);
    await tick();
    expect(app.hasAttribute("data-talk")).toBe(false);
    expect(keptWidth()).toBeNull();
    pointer("pointerdown", 1140);
    pointer("pointermove", 1000);
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("440px");
    pointer("pointercancel", 1000);
    await tick();
    expect(app.hasAttribute("data-talk")).toBe(false);
    expect(app.style.getPropertyValue("--talk-w")).toBe("");
    expect(keptWidth()).toBeNull();
  });

  it("is set from the keyboard with the handle in focus, and Enter or a double click puts it back", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw();
    expect(key("ArrowLeft")).toBe(true);
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("316px");
    expect(window.localStorage.getItem("provost.talk.width")).toBe("316");
    key("ArrowRight");
    key("ArrowRight", true);
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("240px");
    key("Home");
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("640px");
    key("ArrowLeft", true);
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("640px");
    key("End");
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("240px");
    // A key that is not the handle's is left to the page.
    expect(key("Tab")).toBe(false);
    expect(key("a")).toBe(false);
    key("Enter");
    await tick();
    expect(app.hasAttribute("data-talk")).toBe(false);
    expect(app.style.getPropertyValue("--talk-w")).toBe("");
    expect(window.localStorage.getItem("provost.talk.width")).toBeNull();
    key("ArrowLeft");
    await tick();
    grip()!.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    await tick();
    expect(app.hasAttribute("data-talk")).toBe(false);
    expect(keptWidth()).toBeNull();
  });

  it("folds away with one toggle, keeps his words and the conversation, and comes back with the same toggle", async () => {
    const calls = kernelOf({ "GET /api/conversation": () => conversation([say(1, { text: "Earlier words." })]) });
    await draw();
    type(box(), "Half a thought,\nnot yet sent");
    const toggle = fold();
    toggle.click();
    await tick();
    expect(app.getAttribute("data-talk")).toBe("folded");
    expect(app.querySelector("#talk")!.classList.contains("folded")).toBe(true);
    expect(app.querySelector("#talk-body")!.hasAttribute("hidden")).toBe(true);
    expect(window.localStorage.getItem("provost.talk.folded")).toBe("1");
    // The same button, in the same place, now says what it does.
    expect(fold()).toBe(toggle);
    expect(clean(fold().textContent)).toBe("Provost Agent");
    expect(fold().classList.contains("on")).toBe(false);
    expect(fold().getAttribute("aria-label")).toBe("Show the Provost Agent");
    expect(fold().getAttribute("aria-expanded")).toBe("false");
    expect(grip()).toBeNull();
    // Nothing was sent, and nothing was lost.
    expect(calls.filter((call) => call.method !== "GET")).toEqual([]);
    expect(box().value).toBe("Half a thought,\nnot yet sent");

    fold().click();
    await tick();
    expect(app.hasAttribute("data-talk")).toBe(false);
    expect(app.querySelector("#talk-body")!.hasAttribute("hidden")).toBe(false);
    // Opening is kept as his choice too, so it is open after a reload.
    expect({ ...window.localStorage }).toEqual({ "provost.talk.folded": "0" });
    expect(box().value).toBe("Half a thought,\nnot yet sent");
    expect(clean(app.querySelector("#talk .me .you")?.textContent)).toBe("Earlier words.");
    expect(fold().getAttribute("aria-label")).toBe("Hide the Provost Agent");
    expect(grip()).not.toBeNull();
  });

  it("is read back after a reload: the width he set and the fold", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw();
    key("ArrowLeft", true);
    fold().click();
    await tick();
    expect({ ...window.localStorage }).toEqual({ "provost.talk.width": "364", "provost.talk.folded": "1" });
    render(null, app);
    // Taken away, the rail leaves nothing of its own on the frame.
    expect(app.hasAttribute("data-talk")).toBe(false);
    expect(app.style.getPropertyValue("--talk-w")).toBe("");

    await draw();
    expect(app.getAttribute("data-talk")).toBe("folded");
    expect(fold().getAttribute("aria-expanded")).toBe("false");
    fold().click();
    await tick();
    expect(app.getAttribute("data-talk")).toBe("set");
    expect(app.style.getPropertyValue("--talk-w")).toBe("364px");
    expect(grip()!.getAttribute("aria-valuenow")).toBe("364");
  });

  it("holds what he set inside a narrower window's bounds, and keeps the figure he set", async () => {
    window.localStorage.setItem("provost.talk.width", "640");
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw();
    expect(app.style.getPropertyValue("--talk-w")).toBe("640px");
    // 1920 wide the page beside it has 1124: the wide window's own rules.
    expect(app.hasAttribute("data-page")).toBe(false);
    // 1440 wide: the page keeps 780, so the rail has 1440 - 156 - 780 = 504.
    viewport(1440, 900);
    window.dispatchEvent(new Event("resize"));
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("504px");
    expect(grip()!.getAttribute("aria-valuemax")).toBe("504");
    // The page is as narrow there as in a narrower window, and is drawn by that window's rules: its top strip's labels fit.
    expect(app.getAttribute("data-page")).toBe("tight");
    // Folded, the page has the room again; brought back, it has not.
    fold()!.click();
    await tick();
    expect(app.hasAttribute("data-page")).toBe(false);
    fold()!.click();
    await tick();
    expect(app.getAttribute("data-page")).toBe("tight");
    // A phone's width: the frame keeps its 1200, and the rail is no wider than it is there today.
    viewport(390, 800);
    window.dispatchEvent(new Event("resize"));
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("272px");
    expect(app.hasAttribute("data-page")).toBe(false);
    expect(window.localStorage.getItem("provost.talk.width")).toBe("640");
    viewport(1920, 1000);
    window.dispatchEvent(new Event("resize"));
    await tick();
    expect(app.style.getPropertyValue("--talk-w")).toBe("640px");
  });

  it("junk kept in this browser is no width and no choice of his: it is folded, and opened it is the usual width", async () => {
    window.localStorage.setItem("provost.talk.width", "javascript:alert(1)");
    window.localStorage.setItem("provost.talk.folded", "true");
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw();
    expect(app.getAttribute("data-talk")).toBe("folded");
    expect(app.style.getPropertyValue("--talk-w")).toBe("");
    fold().click();
    await tick();
    expect(app.hasAttribute("data-talk")).toBe(false);
    expect(grip()!.getAttribute("aria-valuenow")).toBe("300");
  });
});

describe("what arrives while the rail is folded", () => {
  it("is said on the toggle in the top bar: Provost answering, then the reply counted, and opening it clears the count", async () => {
    let answered = 0;
    const working = say(2, { text: "Put the newest first.", turn: { state: "working", run: "RUN-12", href: "/p/lantern/run/RUN-12" } });
    const done = () => say(2, { text: "Put the newest first.", turn: { state: "answered", run: "RUN-12", href: "/p/lantern/run/RUN-12" }, replies: Array.from({ length: answered }, (_, i) => reply(2 + i, { text: "Kept at FEA-8." })) });
    kernelOf({ "GET /api/conversation": () => conversation([say(1, { replies: [reply(1)] }), answered > 0 ? done() : working]) });
    await draw();
    // Open, nothing is counted: he can see it.
    expect(app.querySelector(".t-waits")).toBeNull();
    fold().click();
    await tick();
    // The reply that was there before he folded is not new.
    expect(clean(app.querySelector(".t-waits")?.textContent)).toBe("Provost is answering");
    expect(fold().getAttribute("aria-label")).toBe("Show the Provost Agent, Provost is answering");
    expect(fold().classList.contains("new")).toBe(false);
    expect(clean(app.querySelector(".t-live")?.textContent)).toBe("");

    answered = 1;
    source.tell("run", { product: "lantern", run: "RUN-12", seq: 9, moved: true });
    await until("the reply is counted", () => clean(app.querySelector(".t-waits")?.textContent) === "1 new reply");
    expect(fold().getAttribute("aria-label")).toBe("Show the Provost Agent, 1 new reply");
    expect(fold().classList.contains("new")).toBe(true);
    // It is said once to a screen reader, politely.
    const told = app.querySelector(".t-live")!;
    expect(told.getAttribute("aria-live")).toBe("polite");
    expect(clean(told.textContent)).toBe("1 new reply");

    // The same reply read again is not counted again; another is.
    source.tell("change", { product: "lantern", change: 150, command: "reply" });
    await tick();
    await tick();
    expect(clean(app.querySelector(".t-waits")?.textContent)).toBe("1 new reply");
    answered = 2;
    source.tell("change", { product: "lantern", change: 151, command: "reply" });
    await until("the second reply is counted", () => clean(app.querySelector(".t-waits")?.textContent) === "2 new replies");
    expect(window.localStorage.getItem("provost.talk.folded")).toBe("1");

    fold().click();
    await tick();
    expect(app.querySelector(".t-waits")).toBeNull();
    expect(clean(app.querySelector(".t-live")?.textContent)).toBe("");
    expect(app.querySelectorAll("#talk .pvb .said").length).toBe(3);
    // Folded again, it starts from none.
    fold().click();
    await tick();
    expect(app.querySelector(".t-waits")).toBeNull();
    expect(fold().getAttribute("aria-label")).toBe("Show the Provost Agent");
  });

  it("a conversation first read while it is folded counts nothing as new", async () => {
    window.localStorage.setItem("provost.talk.folded", "1");
    kernelOf({ "GET /api/conversation": () => conversation([say(1, { replies: [reply(1), reply(2)] })]) });
    await draw();
    await tick();
    expect(app.querySelector(".t-waits")).toBeNull();
    expect(fold().getAttribute("aria-label")).toBe("Show the Provost Agent");
  });
});
