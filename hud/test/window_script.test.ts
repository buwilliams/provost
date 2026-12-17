// The plain script a Product's DEV pages load (public/dev/provost.js), run in a made-up product page:
// the code leaves the address, the frame is added with Provost's page in it, and the two speak in the contract's
// messages and in nothing else. A message from any other origin is ignored.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const SCRIPT = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "public", "dev", "provost.js"), "utf8");
const PROVOST = "http://provost.test:8791";
const DEV = "http://dev.test:8792";

type Sent = { message: Record<string, unknown>; to: string };
let sent: Sent[];
let frameWindow: { postMessage(message: Record<string, unknown>, to: string): void };
let ran: string[];

function setAddress(address: string): void {
  (window as unknown as { happyDOM: { setURL(url: string): void } }).happyDOM.setURL(address);
}

/** The made-up product page: a button that does something of its own, and two blocks, marked with what made them. */
function drawPage(): void {
  document.title = "Reading list";
  document.body.innerHTML =
    '<main><h1>Reading list</h1>' +
    '<button type="button" id="add" data-provost="FEA-9" data-provost-label="Add a page">  Add a\n page </button>' +
    '<section data-provost="TSK-7" aria-label="Comments"><h2>Comments</h2><ul><li>A good first chapter</li><li><span class="who">a reader</span></li></ul></section>' +
    '<section data-provost="FEA-7"><p>A shared shelf</p></section><section data-provost="FEA-7"><p>again</p></section>' +
    '<p data-provost="not-a-thing">x</p><input id="secret" value="typed by him"></main>';
  ran = [];
  document.getElementById("add")!.addEventListener("click", () => ran.push("the product's own click"));
}

/** Load the script as the page's own two lines would: from Provost's address. */
function load(): HTMLIFrameElement | null {
  Object.defineProperty(document, "currentScript", { value: { src: PROVOST + "/dev/provost.js" }, configurable: true });
  new Function(SCRIPT)();
  Object.defineProperty(document, "currentScript", { value: null, configurable: true });
  const frame = document.getElementById("provost-window-frame") as HTMLIFrameElement | null;
  if (frame !== null) Object.defineProperty(frame, "contentWindow", { value: frameWindow, configurable: true });
  return frame;
}

/** A message as the frame would send it, or as another page would. */
function say(data: unknown, origin = PROVOST, source: unknown = frameWindow): void {
  window.dispatchEvent(new MessageEvent("message", { data, origin, source: source as MessageEventSource }));
}

beforeEach(() => {
  sent = [];
  frameWindow = { postMessage: (message, to) => void sent.push({ message, to }) };
  window.sessionStorage.clear();
  setAddress(DEV + "/shelves?sort=added#provost=abc123");
  drawPage();
});
afterEach(() => {
  // The script takes itself off the page at "end".
  say({ provost: 1, type: "end" });
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});

describe("the script on a DEV page: coming in", () => {
  it("takes the code out of the address, sets the flag, and adds one frame with Provost's page and the code", () => {
    const frame = load()!;
    expect(window.location.href).toBe(DEV + "/shelves?sort=added");
    expect(window.sessionStorage.getItem("provost-window")).toBe("1");
    expect(frame.getAttribute("src")).toBe(PROVOST + "/window#code=abc123");
    expect(frame.style.position).toBe("fixed");
    expect(document.querySelectorAll("iframe").length).toBe(1);
  });

  it("on a later page of the same tab adds the frame with no code: the frame uses the token it holds", () => {
    window.sessionStorage.setItem("provost-window", "1");
    setAddress(DEV + "/shelves");
    expect(load()!.getAttribute("src")).toBe(PROVOST + "/window");
  });

  it("does nothing on a page Provost did not open", () => {
    setAddress(DEV + "/shelves");
    expect(load()).toBeNull();
    expect(window.sessionStorage.getItem("provost-window")).toBeNull();
  });

  it("does not pass on a code that is not a code", () => {
    setAddress(DEV + "/#provost=abc\"><script>");
    const frame = load();
    expect(frame === null || frame.getAttribute("src") === PROVOST + "/window").toBe(true);
    expect(window.location.hash).toBe("");
  });

  it("is a small tab until the frame says it is open, then 370 wide at the right edge, never taller than the page less 24", () => {
    const frame = load()!;
    expect([frame.style.width, frame.style.height, frame.style.bottom]).toEqual(["150px", "40px", "12px"]);
    say({ provost: 1, type: "size", open: true });
    expect([frame.style.width, frame.style.right, frame.style.top]).toEqual(["370px", "12px", "12px"]);
    expect(parseInt(frame.style.height, 10)).toBe(Math.min(780, window.innerHeight - 24));
    say({ provost: 1, type: "size", open: false });
    expect([frame.style.width, frame.style.height]).toEqual(["150px", "40px"]);
  });
});

describe("the script on a DEV page: what it tells the frame", () => {
  it("answers 'ready' with hello: the screen's path and query, its title, and the Feature and Task ids the page marks", () => {
    load();
    say({ provost: 1, type: "ready" });
    expect(sent).toEqual([{ to: PROVOST, message: { provost: 1, type: "hello", screen: "/shelves?sort=added", title: "Reading list", features: ["FEA-9", "TSK-7", "FEA-7"] } }]);
  });

  it("updates on client-side navigation and sizes Feedback to its content", async () => {
    const frame = load()!;
    say({ provost: 1, type: "size", open: true, height: 190 });
    expect(frame.style.height).toBe("190px");
    expect(frame.style.bottom).toBe("12px");
    history.pushState({}, "", "/orders");
    document.title = "Orders";
    document.body.appendChild(document.createElement("main"));
    await vi.waitFor(() => expect(sent.at(-1)?.message).toMatchObject({ type: "screen", screen: "/orders", title: "Orders" }));
  });

  it("tells the screen again when the address moves", () => {
    load();
    window.dispatchEvent(new Event("popstate"));
    window.dispatchEvent(new Event("hashchange"));
    expect(sent.map((s) => [s.to, s.message.type, s.message.screen])).toEqual([[PROVOST, "screen", "/shelves?sort=added"], [PROVOST, "screen", "/shelves?sort=added"]]);
  });

  it("ignores a message from another origin, from another window, or that is not Provost's", () => {
    const frame = load()!;
    say({ provost: 1, type: "ready" }, "http://elsewhere.test");
    say({ provost: 1, type: "ready" }, DEV);
    say({ provost: 1, type: "ready" }, PROVOST, { postMessage: () => {} });
    say({ type: "ready" });
    say("ready");
    say({ provost: 1, type: "end" }, "http://elsewhere.test");
    say({ provost: 1, type: "size", open: true }, "http://elsewhere.test");
    expect(sent).toEqual([]);
    expect(document.getElementById("provost-window-frame")).toBe(frame);
    expect(frame.style.width).toBe("150px");
  });
});

describe("the script on a DEV page: pointing", () => {
  const click = (element: Element) => {
    const event = new MouseEvent("click", { bubbles: true, cancelable: true });
    element.dispatchEvent(event);
    return event;
  };

  it("passes a click to the product as itself while pointing is off", () => {
    load();
    const event = click(document.getElementById("add")!);
    expect(ran).toEqual(["the product's own click"]);
    expect(event.defaultPrevented).toBe(false);
    expect(sent).toEqual([]);
  });

  it("while pointing, stops the next click and sends what was pointed at: mark, label, text and path", () => {
    load();
    say({ provost: 1, type: "point", on: true });
    expect(document.documentElement.style.cursor).toBe("crosshair");
    const event = click(document.getElementById("add")!);
    expect(ran).toEqual([]);
    expect(event.defaultPrevented).toBe(true);
    expect(sent).toEqual([{ to: PROVOST, message: { provost: 1, type: "pointed", screen: "/shelves?sort=added", mark: "FEA-9", label: "Add a page", text: "Add a page", path: "button#add" } }]);
    // One click is one pointing: the next click is the product's again.
    expect(document.documentElement.style.cursor).toBe("");
    click(document.getElementById("add")!);
    expect(ran).toEqual(["the product's own click"]);
    expect(sent.length).toBe(1);
  });

  it("takes the mark of the nearest marked ancestor, and a short path to the thing itself", () => {
    load();
    say({ provost: 1, type: "point", on: true });
    click(document.querySelector(".who")!);
    const message = sent[0]!.message;
    expect([message.mark, message.label, message.text]).toEqual(["TSK-7", null, "a reader"]);
    expect(message.path).toBe("main > section:nth-of-type(1) > ul > li:nth-of-type(2) > span");
    expect(String(message.path).length).toBeLessThanOrEqual(200);
  });

  it("sends no mark for a thing no Feature made, at most 120 characters of its text, and never a field's value", () => {
    load();
    document.querySelector("h1")!.textContent = "x".repeat(300);
    say({ provost: 1, type: "point", on: true });
    click(document.querySelector("h1")!);
    expect([sent[0]!.message.mark, (sent[0]!.message.text as string).length]).toEqual([null, 120]);
    say({ provost: 1, type: "point", on: true });
    click(document.getElementById("secret")!);
    expect(JSON.stringify(sent)).not.toContain("typed by him");
  });

  it("omits editable text, fields inside a selection and marked private content", () => {
    load();
    const region = document.createElement("section");
    region.innerHTML = '<textarea>do not share</textarea><div contenteditable>do not share</div><div data-provost-private><button aria-label="do not share">do not share</button></div>';
    document.body.appendChild(region);
    for (const element of [region, ...region.querySelectorAll("textarea, [contenteditable], button")]) {
      say({ provost: 1, type: "point", on: true });
      click(element);
    }
    expect(sent).toHaveLength(4);
    expect(JSON.stringify(sent)).not.toContain("do not share");
  });

  it("ends pointing on Escape and tells the screen again, so the frame knows", () => {
    load();
    say({ provost: 1, type: "point", on: true });
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(document.documentElement.style.cursor).toBe("");
    expect(sent.map((s) => s.message.type)).toEqual(["screen"]);
    click(document.getElementById("add")!);
    expect(ran).toEqual(["the product's own click"]);
  });
});

describe("the script on a DEV page: marks, and the end", () => {
  const dots = () => [...document.querySelectorAll("[data-provost-dot]")].map((dot) => dot.textContent);

  it("draws a numbered dot beside the first element of each mark while open, and none while folded", () => {
    load();
    say({ provost: 1, type: "size", open: true });
    say({ provost: 1, type: "marks", marks: [{ n: 1, mark: "TSK-7" }, { n: 2, mark: "FEA-7" }, { n: 3, mark: "FEA-404" }, { n: "x", mark: "FEA-9" }] });
    expect(dots()).toEqual(["1", "2"]);
    say({ provost: 1, type: "size", open: false });
    expect(dots()).toEqual([]);
    say({ provost: 1, type: "size", open: true });
    expect(dots()).toEqual(["1", "2"]);
    say({ provost: 1, type: "marks", marks: [] });
    expect(dots()).toEqual([]);
  });

  it("a dot is not a thing to point at, and takes no click from the product", () => {
    load();
    say({ provost: 1, type: "size", open: true });
    say({ provost: 1, type: "marks", marks: [{ n: 1, mark: "FEA-9" }] });
    expect((document.querySelector("[data-provost-dot]") as HTMLElement).style.pointerEvents).toBe("none");
  });

  it("at 'end' removes the frame, the marks and the flag, and hears nothing more", () => {
    load();
    say({ provost: 1, type: "size", open: true });
    say({ provost: 1, type: "marks", marks: [{ n: 1, mark: "FEA-9" }] });
    say({ provost: 1, type: "end" });
    expect(document.getElementById("provost-window-frame")).toBeNull();
    expect(dots()).toEqual([]);
    expect(window.sessionStorage.getItem("provost-window")).toBeNull();
    say({ provost: 1, type: "ready" });
    expect(sent).toEqual([]);
  });
});
