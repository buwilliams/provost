// "Provost Agent" is folded away until he opens it, and his choice is remembered (item 247). Its one toggle is
// in the top bar, to the left of the Menu, and nowhere else; folded, the rail takes no room.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Shell } from "../src/frame/Shell";
import type { Live } from "../src/live";
import { parse } from "../src/router";
import { FEA8, frame, LANTERN, OUT2, PRODUCTS, REL2 } from "./frame_made_up";
import { conversation, kernelOf, reply, say, stream, type, until } from "./speak_made_up";
import type { FakeSource } from "./speak_made_up";

let app: HTMLElement;
let source: FakeSource;
let live: Live;
beforeEach(() => {
  window.localStorage.clear();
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
const fold = () => app.querySelector<HTMLButtonElement>("#where button.t-fold")!;
const box = () => app.querySelector<HTMLTextAreaElement>("#talk textarea")!;
const tick = () => new Promise((done) => setTimeout(done, 5));
const clean = (words: string | null | undefined) => (words ?? "").replace(/\s+/g, " ").trim();

/** The whole frame, as the page draws it. */
async function draw(): Promise<void> {
  render(
    <Shell frame={AT_FEA8} live out={null} into={null} route={parse("/p/lantern/f/FEA-8", "")}>
      <p>the page</p>
    </Shell>,
    app,
  );
  await until("the conversation is drawn", () => app.querySelector("#talk .me, #talk .hint") !== null && !clean(app.querySelector("#talk .hint")?.textContent).startsWith("Reading"));
}

describe("the rail by default", () => {
  it("a browser that never chose draws it folded, and keeps nothing until he chooses", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw();
    expect(app.getAttribute("data-talk")).toBe("folded");
    expect(app.querySelector("#talk")!.classList.contains("folded")).toBe(true);
    expect(app.querySelector("#talk-body")!.hasAttribute("hidden")).toBe(true);
    expect(window.localStorage.length).toBe(0);
    expect(fold().getAttribute("aria-expanded")).toBe("false");
    expect(fold().getAttribute("aria-label")).toBe("Show the Provost Agent");
    expect(clean(fold().textContent)).toBe("Provost Agent");
  });

  it("has one toggle, in the top bar, just left of the Menu; nothing in the rail folds it", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw();
    expect(app.querySelectorAll(".t-fold").length).toBe(1);
    expect(app.querySelector("#talk button.t-fold, #talk .t-show")).toBeNull();
    const right = [...app.querySelector("#where .right")!.children].filter((e) => !e.classList.contains("t-live"));
    expect(right.map((e) => e.className).slice(-2)).toEqual(["t-fold", "menuw"]);
    // Open, it is the same one button in the same place.
    const toggle = fold();
    toggle.click();
    await tick();
    expect(fold()).toBe(toggle);
    expect(app.querySelectorAll(".t-fold").length).toBe(1);
    expect(app.querySelector("#talk button.t-fold")).toBeNull();
    expect(fold().getAttribute("aria-expanded")).toBe("true");
  });

  it("opened, it stays open after a reload; folded again, it stays folded", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw();
    fold().click();
    await tick();
    expect(app.hasAttribute("data-talk")).toBe(false);
    expect(window.localStorage.getItem("provost.talk.folded")).toBe("0");
    render(null, app);
    await draw();
    expect(app.hasAttribute("data-talk")).toBe(false);
    expect(app.querySelector("#talk-body")!.hasAttribute("hidden")).toBe(false);
    expect(fold().getAttribute("aria-expanded")).toBe("true");

    fold().click();
    await tick();
    expect(window.localStorage.getItem("provost.talk.folded")).toBe("1");
    render(null, app);
    await draw();
    expect(app.getAttribute("data-talk")).toBe("folded");
    expect(fold().getAttribute("aria-expanded")).toBe("false");
  });

  it("folded, it stays drawn: his words in the box are there when it is opened", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([say(1, { text: "Earlier words." })]) });
    await draw();
    type(box(), "Half a thought");
    fold().click();
    await tick();
    fold().click();
    await tick();
    fold().click();
    await tick();
    expect(box().value).toBe("Half a thought");
    expect(clean(app.querySelector("#talk .me .you")?.textContent)).toBe("Earlier words.");
  });

  it("a reply while it is folded is marked on the toggle and does not open the rail", async () => {
    let answered = false;
    const turn = (state: "working" | "answered") => ({ state, run: "RUN-12", href: "/p/lantern/run/RUN-12" });
    kernelOf({
      "GET /api/conversation": () => conversation([say(2, { text: "Put the newest first.", turn: turn(answered ? "answered" : "working"), replies: answered ? [reply(2, { text: "Kept at FEA-8." })] : [] })]),
    });
    await draw();
    // The rail tells the frame what waits a moment after it has read.
    await until("the toggle says a turn is at work", () => clean(app.querySelector("#where .t-fold .t-waits")?.textContent) === "Provost is answering");
    expect(fold().classList.contains("new")).toBe(false);
    answered = true;
    source.tell("run", { product: "lantern", run: "RUN-12", seq: 9, moved: true });
    await until("the reply is marked", () => clean(app.querySelector("#where .t-fold .t-waits")?.textContent) === "1 new reply");
    expect(fold().classList.contains("new")).toBe(true);
    expect(fold().getAttribute("aria-label")).toBe("Show the Provost Agent, 1 new reply");
    expect(clean(app.querySelector("#where .t-live")?.textContent)).toBe("1 new reply");
    // It is still folded, and nothing was kept as a choice of his.
    expect(app.getAttribute("data-talk")).toBe("folded");
    expect(fold().getAttribute("aria-expanded")).toBe("false");
    expect(window.localStorage.length).toBe(0);
    fold().click();
    await tick();
    expect(app.querySelector(".t-waits")).toBeNull();
    expect(app.querySelectorAll("#talk .pvb .said").length).toBe(1);
  });
});

describe("the rail folded, in the stylesheet", () => {
  const src = join(dirname(fileURLToPath(import.meta.url)), "..", "src");
  const css = readFileSync(join(src, "frame", "rail.css"), "utf8");
  const sheet = readFileSync(join(src, "style.css"), "utf8");

  it("takes no room: no slim tab is left, and the rail is not drawn", () => {
    expect(css).toContain('#app[data-talk="folded"]{grid-template-columns:156px minmax(0,1fr) 0;min-width:936px}');
    expect(css).toContain('#app[data-talk="folded"]{grid-template-columns:148px minmax(0,1fr) 0;min-width:928px}');
    expect(css).toContain("#talk.folded{display:none}");
    expect(css).not.toContain("34px");
    expect(css).not.toContain("writing-mode");
  });

  it("lets the frame be narrower than with the rail open: the left rail and the page's 780", () => {
    expect(sheet).toMatch(/#app\{[^}]*min-width:1200px/);
    expect(156 + 780).toBe(936);
    expect(148 + 780).toBe(928);
  });
});
