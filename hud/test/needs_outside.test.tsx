// From outside: what he pasted is listed with where Provost placed it and what it became; the box gives more.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { everySectionOpen, factOf, titles } from "./open_support";
import { TELL } from "../src/frame/TalkEdge";
import { page as outsidePage } from "../src/pages/Outside";
import { parse } from "../src/router";
import { costRead, figure } from "./figures_made_up";
import { conversation, kernelOf, LANTERN_LINK, reply, say, type, until } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  everySectionOpen();
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  vi.restoreAllMocks();
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const Outside = outsidePage.View;
const at = parse("/p/lantern/outside", "");
const FEA7 = { kind: "feature", id: "FEA-7", name: "Share one shelf", href: "/p/lantern/f/FEA-7" };
const REVIEW = 'Feedback from a reader:\n"I could not tell which of my shelves a friend can see."';
const pasted = say(5, {
  text: REVIEW,
  level: LANTERN_LINK,
  at: LANTERN_LINK,
  outside: true,
  replies: [reply(5, { intervention: "outside", placed: FEA7, will: "Something from outside: a reader's words.", text: "Kept with FEA-7.", did: [{ change: 150, command: "make", thing: { kind: "task", id: "TSK-11", name: "Say who can see a shelf", href: "/p/lantern/t/TSK-11" }, field: null, from: null, to: null }] })],
});

describe("from outside", () => {
  it("reads only what came from outside, and the cost page's read", async () => {
    const calls = kernelOf({ "GET /api/conversation": () => conversation([pasted]), "GET /api/cost": () => costRead() });
    const data = await outsidePage.read(at);
    expect(calls.map((call) => call.path + "?" + call.query.toString()).sort()).toEqual(["/api/conversation?product=lantern&outside=true&limit=100", "/api/cost?product=lantern"]);
    expect(outsidePage.frame(data)).toBe(data.talk.frame);
  });

  it("lists a pasted review word for word, with where it was placed and what it became", () => {
    const waiting = say(6, { text: "A date from the printer: 2026-04-02.", level: LANTERN_LINK, outside: true, turn: { state: "working", run: "RUN-12", href: "/p/lantern/run/RUN-12" } });
    render(<Outside data={{ talk: conversation([pasted, waiting]), cost: costRead() }} route={at} again={() => {}} />, root);
    expect(titles(root)).toEqual(["Give something from outside", "What you gave", "The bill"]);
    expect(factOf(root, "gave")).toBe("2");
    // Newest first.
    expect(text(".card.from .fh span")).toEqual(["you, 03-21 12:06 · SAY-6", "you, 03-21 12:05 · SAY-5"]);
    expect(root.querySelectorAll(".card.from .quote")[1]!.textContent).toBe(REVIEW);
    const review = root.querySelectorAll(".card.from")[1]!;
    expect([...review.querySelectorAll("dt")].map((dt) => dt.textContent)).toEqual(["Placed at", "It became", "To confirm"]);
    expect(review.querySelector("dd:last-child a")?.getAttribute("href")).toBe("/p/lantern/changed");
    expect(root.textContent).not.toContain("The turn");
    expect(review.querySelector("dd.placed")?.textContent).toBe("FEA-7 Share one shelf");
    expect(review.querySelector("dd.placed a")?.getAttribute("href")).toBe("/p/lantern/f/FEA-7");
    expect(review.querySelector("dd.became")?.textContent).toBe("Something from outside: a reader's words. Kept with FEA-7.Made TSK-11 Say who can see a shelf");
    expect(review.querySelector("dd.became a")?.getAttribute("href")).toBe("/p/lantern/t/TSK-11");
    const first = root.querySelectorAll(".card.from")[0]!;
    expect(first.querySelector("dd.placed")?.textContent).toBe("Provost is reading it.");
    // No run's number is shown to him here: while Provost reads it, the card says so and links nowhere.
    expect(first.querySelector("dd a")).toBeNull();
    expect(root.querySelectorAll("[style]").length).toBe(0);
  });

  it("draws the bill: his last figure, and the link to give a new one", () => {
    render(<Outside data={{ talk: conversation([]), cost: costRead({ figures: [figure(2, { total_cents: 59600 })] }) }} route={at} again={() => {}} />, root);
    expect(factOf(root, "bill")).toMatch(/^you, \d\d-\d\d /);
    expect(text(".card.bill .sub2")[0]).toContain("$596.00, as of ");
    expect(root.querySelector(".card.bill a.go")?.getAttribute("href")).toBe("/p/lantern/cost");
    expect(text("p.fine")).toEqual(["Nothing from outside has been given for Lantern yet."]);

    render(<Outside data={{ talk: conversation([]), cost: costRead({ figures: [] }) }} route={at} again={() => {}} />, root);
    expect(text(".card.bill .sub2")).toEqual(["You have given no cost figure yet. Until you do, Spent holds only what is estimated."]);
  });

  it("gives what he pastes to Provost as words from outside, at the Product, and reads again", async () => {
    const calls = kernelOf({ "POST /api/say": (call) => ({ kind: "say", id: "SAY-7", thing: say(7, { text: String(call.body?.text), outside: true }), change: 151 }) });
    const again = vi.fn();
    render(<Outside data={{ talk: conversation([]), cost: costRead() }} route={parse("/p/lantern/outside", "?v=2")} again={again} />, root);
    const box = root.querySelector<HTMLTextAreaElement>("form.out textarea")!;
    expect(root.querySelector<HTMLButtonElement>("form.out button")!.disabled).toBe(true);
    type(box, REVIEW);
    await until("the button wakes", () => !root.querySelector<HTMLButtonElement>("form.out button")!.disabled);
    root.querySelector<HTMLFormElement>("form.out")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("the page reads again", () => again.mock.calls.length === 1);
    expect(calls.map((call) => [call.path, call.body])).toEqual([["/api/say", { product: "lantern", text: REVIEW, about: "lantern", at: "lantern", outside: true, line: 2 }]]);
    expect(root.querySelector<HTMLTextAreaElement>("form.out textarea")!.value).toBe("");
    expect(text("form.out .kept")).toEqual(["Kept word for word as SAY-7. Provost's reply follows here and in the Provost Agent."]);
  });

  it("keeps his words in the box when the kernel refuses them, and shows why", async () => {
    kernelOf({ "POST /api/say": () => ({ status: 503, body: { error: { code: "read_only", message: "This Product can only be read here." } } }) });
    render(<Outside data={{ talk: conversation([]), cost: costRead() }} route={at} again={() => {}} />, root);
    type(root.querySelector<HTMLTextAreaElement>("form.out textarea")!, REVIEW);
    await until("the button wakes", () => !root.querySelector<HTMLButtonElement>("form.out button")!.disabled);
    root.querySelector<HTMLFormElement>("form.out")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("the refusal is shown", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["Provost did not take it: This Product can only be read here."]);
    expect(root.querySelector<HTMLTextAreaElement>("form.out textarea")!.value).toBe(REVIEW);
  });

  it("has one way in, the box: no 'back' link (the breadcrumb goes back), and the cost figure is linked once, in the bill", () => {
    render(<Outside data={{ talk: conversation([pasted]), cost: costRead() }} route={at} again={() => {}} />, root);
    expect(root.querySelector("a.back")).toBeNull();
    expect(root.querySelector("form.out a")).toBeNull();
    expect([...root.querySelectorAll('a[href="/p/lantern/cost"]')].map((a) => a.textContent?.trim())).toEqual(["A new cost figure"]);
  });

  it("says 'the Provost Agent', never 'on the right'; where the rest of the conversation is, the words open it", () => {
    const failed = say(6, { text: "A date.", outside: true, replies: [], turn: { state: "failed" } as never });
    render(<Outside data={{ talk: conversation([pasted, failed], { more: true }), cost: costRead() }} route={at} again={() => {}} />, root);
    expect(factOf(root, "give")).toBe("a reviewer's words, the bill, a date");
    expect(text("form.drop.out > span")[0]).toBe("Paste it here, or say it to the Provost Agent from any page. Provost works out what it is, places it, and says where it went.");
    expect(factOf(root, "gave")).toBe("2, the newest");
    expect(text(".placed")).toContain("Provost's turn failed before it placed this. Say it again, to the Provost Agent.");
    expect(text("p.fine")).toEqual(["Only the newest 100 are listed here; the rest are in the conversation, in the Provost Agent."]);
    expect(root.textContent).not.toContain("on the right");
    let asked = 0;
    const heard = () => asked++;
    window.addEventListener(TELL, heard);
    [...root.querySelectorAll<HTMLButtonElement>("p.fine button")].find((b) => b.textContent === "Provost Agent")!.click();
    window.removeEventListener(TELL, heard);
    expect(asked).toBe(1);
  });

  it("draws pasted words and a reply as text", () => {
    const evil = '<img src=x onerror="window.struck=true"><script>window.struck=true</script>';
    render(<Outside data={{ talk: conversation([say(5, { text: evil, outside: true, replies: [reply(5, { text: evil, will: evil, placed: { ...FEA7, name: evil } })] })]), cost: costRead() }} route={at} again={() => {}} />, root);
    expect(root.querySelectorAll("script, img, [onerror]").length).toBe(0);
    expect(root.textContent!.split("<script>").length - 1).toBe(4);
  });
});
