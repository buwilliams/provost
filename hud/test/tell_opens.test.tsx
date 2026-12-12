// The words "to the Provost Agent" on a page open the rail when pressed: it is folded away by default, so a sentence
// that sends him to it also takes him there, with the cursor in its box.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Shell } from "../src/frame/Shell";
import type { Live } from "../src/live";
import { Tell } from "../src/parts/tell";
import { parse } from "../src/router";
import { FEA8, frame, LANTERN, OUT2, PRODUCTS, REL2 } from "./frame_made_up";
import { conversation, kernelOf, stream, until } from "./speak_made_up";

let app: HTMLElement;
let live: Live;
beforeEach(() => {
  window.localStorage.clear();
  app = document.createElement("div");
  app.id = "app";
  document.body.appendChild(app);
  ({ live } = stream());
});
afterEach(() => {
  render(null, app);
  app.remove();
  live.stop();
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

const AT_FEA8 = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8]);
const tick = () => new Promise((done) => setTimeout(done, 5));
const inBox = () => until("the cursor is in the box", () => document.activeElement === app.querySelector("#talk textarea"));
const clean = (words: string | null | undefined) => (words ?? "").replace(/\s+/g, " ").trim();

async function draw(): Promise<void> {
  kernelOf({ "GET /api/conversation": () => conversation([]) });
  render(
    <Shell frame={AT_FEA8} live out={null} into={null} route={parse("/p/lantern/f/FEA-8", "")}>
      <p class="says">
        Say it to the <Tell />.
      </p>
      <Tell class="btn tell">Tell the Provost Agent what is wrong</Tell>
    </Shell>,
    app,
  );
  await until("the conversation is drawn", () => app.querySelector("#talk .me, #talk .hint") !== null && !clean(app.querySelector("#talk .hint")?.textContent).startsWith("Reading"));
}

describe("the words that open Provost Agent", () => {
  it("read as part of the sentence, and are a button", async () => {
    await draw();
    expect(clean(app.querySelector("p.says")!.textContent)).toBe("Say it to the Provost Agent.");
    const words = app.querySelector<HTMLButtonElement>("p.says button")!;
    expect(words.type).toBe("button");
    expect(words.className).toBe("tell-link");
    expect(clean(app.querySelector("button.btn.tell")!.textContent)).toBe("Tell the Provost Agent what is wrong");
  });

  it("pressed while the rail is folded, open it, put the cursor in its box, and keep it open as his choice", async () => {
    window.localStorage.setItem("provost.talk.folded","1");
    await draw();
    expect(app.getAttribute("data-talk")).toBe("folded");
    expect(app.querySelector("#talk-body")!.hasAttribute("hidden")).toBe(true);
    app.querySelector<HTMLButtonElement>("p.says button")!.click();
    await inBox();
    expect(app.getAttribute("data-talk")).toBeNull();
    expect(app.querySelector("#talk-body")!.hasAttribute("hidden")).toBe(false);
    expect(app.querySelector("#where button.t-fold")!.getAttribute("aria-expanded")).toBe("true");
    expect(document.activeElement).toBe(app.querySelector("#talk textarea"));
    // It is his choice like the toggle's: the next page draws it open.
    expect([...Array(window.localStorage.length).keys()].map((i) => window.localStorage.getItem(window.localStorage.key(i)!))).toContain("0");
  });

  it("pressed while the rail is open, leave it open and put the cursor in its box; pressed again, the same", async () => {
    await draw();
    app.querySelector<HTMLButtonElement>("#where button.t-fold")!.click();
    await tick();
    expect(document.activeElement).not.toBe(app.querySelector("#talk textarea"));
    app.querySelector<HTMLButtonElement>("button.btn.tell")!.click();
    await inBox();
    expect(app.getAttribute("data-talk")).toBeNull();
    expect(document.activeElement).toBe(app.querySelector("#talk textarea"));
    (document.activeElement as HTMLElement).blur();
    app.querySelector<HTMLButtonElement>("button.btn.tell")!.click();
    await inBox();
    expect(document.activeElement).toBe(app.querySelector("#talk textarea"));
  });
});
