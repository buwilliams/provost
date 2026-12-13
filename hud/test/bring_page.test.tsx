// /p/<product>/brought: what Provost is doing with a Product started from a spec or brought in, and what it made of
// it for him to confirm: his answer appears first; what he reads to give it is
// in the Sections under it. Every state is drawn from made-up data; nothing on the page is a figure of its own.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Bring } from "../src/api";
import { TELL } from "../src/frame/TalkEdge";
import { page as broughtPage } from "../src/pages/Brought";
import { parse } from "../src/router";
import { bring, REMOTE, thimblePlace, WORDS } from "./bring_made_up";
import { T0 } from "./frame_made_up";
import { kernelOf, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";
import { Whole, expectSectionsVisible, sections } from "./draw_support";

let root: HTMLElement;
beforeEach(() => {
  window.localStorage.clear();
  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.replaceState(null, "", "/p/thimble/brought");
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const Brought = broughtPage.View;
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const button = (label: string) => [...root.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label)!;
const sent = (calls: Called[]) => calls.filter((call) => call.method === "POST").map((call) => [call.path, call.body]);
const DOCS = { docs: [{ name: "way/working.md", revision: 1, bytes: 446, changed_ms: T0 }, { name: "way/numbering.md", revision: 1, bytes: 255, changed_ms: T0 }] };

function draw(with_: Bring | null, again: () => void = () => {}, stored = false): void {
  render(<Brought data={thimblePlace(with_, stored)} route={parse("/p/thimble/brought", "")} again={again} />, root);
}

/** The page on arriving in a clean browser, with the navigation bar the frame draws over it. */
function arrive(with_: Bring | null): void {
  window.localStorage.clear();
  render(<Whole def={broughtPage} data={thimblePlace(with_, false)} route={parse("/p/thimble/brought", "")} />, root);
}

describe("what Provost is doing with it", () => {
  it("is read from the Product's place, with no line", async () => {
    const calls = kernelOf({ "GET /api/place": () => thimblePlace(bring()) });
    await broughtPage.read(parse("/p/thimble/brought", ""));
    expect(calls[0]!.query.toString()).toBe("product=thimble");
  });

  it("studying: he has done his part, his words are quoted, and the first step is the one at work, with its run", () => {
    draw(bring({ state: "studying", study: { run: "RUN-1", href: "/p/thimble/run/RUN-1", state: "running" }, formalize: null, brought: null, judged_doc: null, counts: [], found: [] }));
    expect(text(".hd .kind")).toEqual(["Product · being brought in"]);
    expect(text(".hd h1")).toEqual(["Provost is studying Thimble"]);
    expect(text(".hd .one")).toEqual(["You have done your part: you said where it is and what you want. Nothing is asked of you meanwhile, and nothing in the product itself is changed."]);
    expect(text(".quote")).toEqual(["You said: “" + WORDS + "”"]);
    expect(text(".steps3 > div b")).toEqual(["Studies it", "Formalizes it", "Configures it"]);
    expect(text(".steps3 > div .k")).toEqual(["now", "then", "then"]);
    expect(root.querySelectorAll(".steps3 > div.now").length).toBe(1);
    expect(root.querySelector(".steps3 > div.now")?.getAttribute("data-step")).toBe("study");
    expect([...root.querySelectorAll(".steps3 a.run")].map((a) => [a.textContent, a.getAttribute("href")])).toEqual([["RUN-1 · Running", "/p/thimble/run/RUN-1"]]);
    expect(text(".btns span")).toEqual(["It is a row among your Products meanwhile."]);
    expect(root.querySelector("button.right")).toBeNull();
  });

  it("formalizing: the second step is the one at work, and both runs are linked", () => {
    draw(bring({ state: "formalizing", formalize: { run: "RUN-2", href: "/p/thimble/run/RUN-2", state: "running" }, brought: null }));
    expect(text(".hd h1")).toEqual(["Provost is formalizing Thimble"]);
    expect(text(".steps3 > div .k")).toEqual(["done", "now", "then"]);
    expect(root.querySelector(".steps3 > div.now")?.getAttribute("data-step")).toBe("formalize");
    expect(text(".steps3 a.run")).toEqual(["RUN-1 · Finished", "RUN-2 · Running"]);
  });

  it("a Product from a spec: the first box reads 'Reads your spec', and nothing is said of a product being changed", () => {
    draw(bring({ from: "spec", where: null, words: "Pebble: a tide table.", state: "formalizing", study: null, formalize: { run: "RUN-1", href: "/p/thimble/run/RUN-1", state: "waiting" }, brought: null }));
    expect(text(".hd .kind")).toEqual(["Product · being started"]);
    expect(text(".hd .one")).toEqual(["You have done your part: you said what it is. Nothing is asked of you meanwhile."]);
    expect(text(".steps3 > div b")).toEqual(["Reads your spec", "Formalizes it", "Configures it"]);
    expect(text(".steps3 a.run")).toEqual(["RUN-1 · Waiting"]);
  });

  it("could not: the reason in plain words, loud, and what is asked of him", () => {
    draw(bring({ state: "could_not", reason: "The study ended at its cap before it had read the repository.", brought: null, judged_doc: null, counts: [], found: [] }));
    expect(text(".hd h1")).toEqual(["Provost could not finish bringing in Thimble"]);
    expect(text(".cannot .why")).toEqual(["The study ended at its cap before it had read the repository."]);
    expect(root.querySelector(".cannot .why")?.getAttribute("role")).toBe("alert");
    expect([...root.querySelectorAll(".asks .vdr a")].map((a) => a.getAttribute("href"))).toEqual(["/p/thimble/needs/ASK-2"]);
  });

  it("a Product that was not brought in says so, and links to it", () => {
    draw(null);
    expect(text(".hd .one")).toEqual(["Thimble was not started from a spec or brought in: there is nothing here to confirm."]);
    expect(root.querySelector(".btns a")?.getAttribute("href")).toBe("/p/thimble");
  });
});

describe("what Provost made of it, for him to vet", () => {
  it("says where it was brought in from and counts what was made, each linking where it is", () => {
    kernelOf({ "GET /api/spec/read": () => DOCS });
    draw(bring());
    expect(text(".hd .kind")).toEqual(["Product · brought in"]);
    expect(text(".hd h1")).toEqual(["What Provost made of Thimble, for you to confirm"]);
    expect(text(".made .lead")).toEqual(["Brought in from commit 4c1d9e0: 4 Features as its files had them."]);
    expect([...root.querySelectorAll(".made .vdr")].map((row) => [row.querySelector("b")!.textContent, row.querySelector("span")!.textContent, row.querySelector("a")!.getAttribute("href")])).toEqual([
      ["Outcomes", "1", "/p/thimble?tab=outcomes"],
      ["Releases", "1", "/p/thimble?tab=releases"],
      ["Features", "4", "/p/thimble?tab=features"],
      ["Tasks", "2", "/p/thimble?tab=tasks"],
      ["Documents", "2", "/p/thimble/configure?tab=documents"],
    ]);
    expect(text(".dec span").pop()).toBe("Nothing waits on this. You can ask the Provost Agent for changes later.");
    expect(root.querySelectorAll(".brought [style]").length).toBe(0);
  });

  it("links directly to each document without reading the files first", () => {
    const calls = kernelOf({});
    draw(bring());
    expect(text('section.sec[data-section="wrote"] .sech')).toEqual(["What Provost wrote · 2 documents"]);
    expect(text(".found > p.fine")).toEqual(["How it works today, as Provost wrote it down."]);
    expect(text(".found a b")).toEqual(["Working", "Numbering"]);
    expect(text(".found a .file")).toEqual(["way/working.md", "way/numbering.md"]);
    expect(root.querySelector(".found a")!.getAttribute("href")).toBe("/p/thimble/configure?tab=documents&doc=way%2Fworking.md");
    expect(calls).toHaveLength(0);
  });

  it("says where the one list of what was judged is, with no ask and no tick for each", () => {
    kernelOf({ "GET /api/spec/read": () => DOCS });
    draw(bring());
    expect(root.querySelector("p.judged")!.textContent).toContain("What the agents had to judge is one list");
    expect(root.querySelector("p.judged a")!.textContent).toBe("way/how-it-works-today.md");
    expect(root.querySelectorAll(".judged button").length).toBe(0);
    // With no such document there is nothing to say of it.
    draw(bring({ judged_doc: null }));
    expect(root.querySelector("p.judged")).toBeNull();
  });

  it("sets its own counts beside Provost's, and marks the one that differs", () => {
    kernelOf({ "GET /api/spec/read": () => DOCS });
    draw(bring());
    expect([...root.querySelectorAll(".counts .vdr")].map((row) => [...row.children].map((cell) => cell.textContent))).toEqual([
      ["Features done", "its files say 3 · Provost counts 2", "differs"],
      ["Features with a number", "its files say 4 · Provost counts 4", "the same"],
    ]);
    expect([...root.querySelectorAll(".counts .vdr")].map((row) => row.className)).toEqual(["vdr differs", "vdr"]);
    expect(text(".counts .vdr .mark")).toEqual(["differs"]);
    // A count Provost has no figure for is not called the same: nothing was compared.
    draw(bring({ counts: [{ what: "pages printed", its: 12, provosts: null, differs: false }] }));
    expect([...root.querySelectorAll(".counts .vdr")].map((row) => [...row.children].map((cell) => cell.textContent))).toEqual([["Pages printed", "its files say 12 · Provost has no figure for this", "not compared"]]);
  });

  it("lists what only he can give, each linking its row in what needs him", () => {
    kernelOf({ "GET /api/spec/read": () => DOCS });
    draw(bring({ asks: [REMOTE, { ...REMOTE, id: "ASK-4", href: "/p/thimble/needs/ASK-4", kind: "dates", question: "REL-1 has no dates.", holds: true }] }));
    expect([...root.querySelectorAll(".asks .vdr")].map((row) => [row.querySelector("a")!.textContent, row.querySelector("a")!.getAttribute("href"), row.querySelector(".ok")!.textContent])).toEqual([
      ["Thimble is on this machine only. Where is its remote?", "/p/thimble/needs/ASK-2", "pauses nothing"],
      ["REL-1 has no dates.", "/p/thimble/needs/ASK-4", "pauses work"],
    ]);
    // That it is on this machine only is said once here, by its ask in this list; the loud notice is the Product page's.
    expect(root.querySelector(".onemachine")).toBeNull();
  });

  it("'It reads right' posts vetted with brought, and the page is read again", async () => {
    const calls = kernelOf({ "GET /api/spec/read": () => DOCS, "POST /api/vetted": () => ({ change: 10, bring: bring({ state: "vetted", vetted_ms: T0 }) }) });
    const again = vi.fn();
    draw(bring(), again);
    expect(text(".dec > b")).toEqual(["Your answer:"]);
    button("It reads right").click();
    await until("the page is read again", () => again.mock.calls.length === 1);
    expect(sent(calls)).toEqual([["/api/vetted", { product: "thimble", brought: true }]]);
  });

  it("vetted: says when, and 'take it back' posts the undo", async () => {
    const calls = kernelOf({ "GET /api/spec/read": () => DOCS, "POST /api/vetted": () => ({ change: 11, bring: bring() }) });
    const again = vi.fn();
    draw(bring({ state: "vetted", vetted_ms: T0, one_machine: false }), again, true);
    expect(text(".dec > b")).toEqual(["It reads right to you."]);
    expect(text(".dec .was")).toEqual(["confirmed 03-21 12:00"]);
    expect(root.querySelector("button.right")).toBeNull();
    expect(root.querySelector(".onemachine")).toBeNull();
    button("take it back").click();
    await until("the page is read again", () => again.mock.calls.length === 1);
    expect(sent(calls)).toEqual([["/api/vetted", { product: "thimble", brought: true, undo: true }]]);
  });

  it("shows the kernel's refusal of a vetting in its words", async () => {
    kernelOf({ "GET /api/spec/read": () => DOCS, "POST /api/vetted": () => ({ status: 400, body: { error: { code: "invalid", message: "It is not ready to vet yet.", detail: { field: "brought", reason: "not_ready" } } } }) });
    draw(bring());
    button("It reads right").click();
    await until("the refusal is shown", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["Provost did not take it: It is not ready to vet yet."]);
  });

  it("'Tell the Provost Agent what is wrong' asks the frame to open Provost Agent with the cursor in its box, and posts nothing", () => {
    const calls = kernelOf({ "GET /api/spec/read": () => DOCS });
    let asked = 0;
    const heard = () => asked++;
    window.addEventListener(TELL, heard);
    draw(bring());
    button("Tell the Provost Agent what is wrong").click();
    window.removeEventListener(TELL, heard);
    expect(asked).toBe(1);
    expect(sent(calls)).toEqual([]);
    expect(root.textContent).not.toContain("on the right");
  });

  it("his answer is the page's one focus: it stands directly under the head, before everything he reads to give it", async () => {
    kernelOf({ "GET /api/spec/read": () => DOCS, "POST /api/vetted": () => ({ status: 400, body: { error: { code: "invalid", message: "It is not ready to vet yet.", detail: {} } } }) });
    draw(bring({ branch: "side-work", apart_from: "main", branch_made: true, asks: [REMOTE] }));
    // Under the head stand the Sections and nothing else; the first is his answer.
    expect([...root.querySelector(".brought")!.children].map((part) => part.getAttribute("data-section") ?? part.className)).toEqual(["hd", "reads-right", "made", "only-you", "wrote", "counts"]);
    const order = () => [...root.querySelector('section.sec[data-section="reads-right"] .secb')!.children].map((part) => part.className.split(" ").filter((c) => ["dec", "err", "standing"].includes(c)).join(" "));
    expect(order()).toEqual(["dec", "standing"]);
    expect(text(".hd .one")).toEqual(["Studied, formalized and configured. Read each part; say what is wrong to the Provost Agent and it is changed."]);
    // No "back" link in the head: the breadcrumb goes back.
    expect(root.querySelector("a.back")).toBeNull();
    // A refusal of his answer is said beside the answer, not at the foot of the page.
    button("It reads right").click();
    await until("the refusal is shown", () => root.querySelector(".err") !== null);
    expect(order()).toEqual(["dec", "err", "standing"]);
  });

  it("says the branch it is worked on and that it is halted, only where that is so", () => {
    draw(bring());
    expect(root.querySelector(".standing")).toBeNull();
    draw(bring({ branch: "side-work", apart_from: "main", branch_made: true, halted: true }));
    expect(root.querySelector(".standing")!.textContent!.replace(/\s+/g, " ").trim()).toBe("Worked on the branch side-work, which Provost made from main; main is left as it is. Paused by you: no work starts until you press Resume.");
    draw(bring({ state: "studying", brought: null, halted: true }));
    expect(root.querySelector(".standing")!.textContent!.trim()).toBe("Paused by you: no work starts until you press Resume.");
  });

  it("a Product made halted says so, and that no work has started", () => {
    draw(bring({ halted: true, halted_from_start: true }));
    expect(root.querySelector(".standing")!.textContent!.trim()).toBe("Paused from the start, as you asked: no work has started. Resume starts it.");
  });

  it("lists each document without folding large groups", () => {
    kernelOf({ "GET /api/spec/read": () => DOCS });
    const features = Array.from({ length: 9 }, (_, n) => ({ name: "features/FEA-" + (n + 1) + ".md", revision: 1, bytes: 100 }));
    const found = [{ name: "way/how-it-works-today.md", revision: 1, bytes: 446 }, { name: "study.md", revision: 1, bytes: 300 }, { name: "outcomes/OUT-1.md", revision: 1, bytes: 90 }, ...features];
    draw(bring({ found }));
    expect(text(".found h3")).toEqual(["1 Outcome", "9 Features"]);
    expect(text(".found a b")).toEqual(["How it works today", "The study", "OUT-1", ...features.map((_, n) => "FEA-" + (n + 1))]);
    expect(root.querySelector(".found details")).toBeNull();
    expect(sections(root)).toEqual(["reads-right", "made", "only-you", "wrote", "counts"]);
  });

  it("says what work stands ready, by Release, and that resuming starts it", () => {
    kernelOf({ "GET /api/spec/read": () => DOCS });
    const ready = [
      { release: "REL-2", name: "Shelves", href: "/p/thimble/r/REL-2", dated: true, features: 2 },
      { release: "REL-5", name: "Some day", href: "/p/thimble/r/REL-5", dated: false, features: 23 },
      { release: null, name: null, href: null, dated: false, features: 16 },
    ];
    draw(bring({ halted: true, halted_from_start: true, ready, runs_cents: 1107 }));
    expect(text('section.sec[data-section="ready"] .sech')).toEqual(["The work that stands ready · 41 Features"]);
    expect(text(".ready > p.fine")).toEqual(["The coordinator chooses where to start. Work is paused. Resume starts it."]);
    expect([...root.querySelectorAll(".ready .vdr")].map((row) => [row.querySelector("b")!.textContent, row.querySelector(".ok")!.textContent])).toEqual([
      ["REL-2", "2 Features"],
      ["REL-5", "23 Features"],
      ["No Release", "16 Features"],
    ]);
    expect(text(".ready .vdr .dflt")).toEqual(["This Release does not have both its dates, a start and a due date: until it does it is outside every figure."]);
    expect(text('.ready [data-ready="none"] > span:not(.ok)')).toEqual(["Features in no Release"]);
    expect(text("p.cost")).toEqual(["Studying and formalizing it cost $11.07, by the agent tool's own figures. That is counted in the Product\u2019s Spent."]);
    // With nothing ready and no cost said, neither is drawn.
    draw(bring());
    expect(root.querySelector(".ready")).toBeNull();
    expect(root.querySelector("p.cost")).toBeNull();
  });

  it("shows all sections together with a short fact on each", () => {
    kernelOf({ "GET /api/spec/read": () => DOCS });
    arrive(bring({ asks: [REMOTE] }));
    expect(text("#navbar .tabs a.on")).toEqual(["What Provost made of it"]);
    expect(sections(root)).toEqual(["reads-right", "made", "only-you", "wrote", "counts"]);
    expectSectionsVisible(root);
    expect(text("section.sec .sech")).toEqual([
      "Does it read right? · to confirm",
      "What Provost made · 4 Features · from commit 4c1d9e0",
      "What only you can give · 1",
      "What Provost wrote · 2 documents",
      "Its own counts beside Provost's · 1 differs",
    ]);
    expect(root.querySelector('section.sec[data-section="counts"] .f.loud')).not.toBeNull();
    expect(root.querySelector(".found")).not.toBeNull();
    expect(text(".dec > b")).toEqual(["Your answer:"]);

    expect(root.querySelector('section.sec[data-section="only-you"] button.secw')).toBeNull();
    render(null, root);
    render(<Whole def={broughtPage} data={thimblePlace(bring({ asks: [REMOTE] }), false)} route={parse("/p/thimble/brought", "")} />, root);
    expectSectionsVisible(root);
    expect(root.querySelectorAll(".asks .vdr").length).toBe(1);
  });

  it("while Provost is at work, or could not finish, the page is one block with no Sections", () => {
    kernelOf({});
    arrive(bring({ state: "studying", brought: null }));
    expect(sections(root)).toEqual([]);
    arrive(bring({ state: "could_not", reason: "The study ended without saying how it works." }));
    expect(sections(root)).toEqual([]);
    expect(text(".cannot .why")).toEqual(["The study ended without saying how it works."]);
  });

  it("a Product from a spec says what it was made from", () => {
    kernelOf({ "GET /api/spec/read": () => DOCS });
    draw(bring({ from: "spec", where: null, brought: { change: 2, commit: null, short: null, outcomes: 1, releases: 1, features: 1, tasks: 1, documents: 1 } }));
    expect(text(".hd .kind")).toEqual(["Product · started"]);
    expect(text(".made .lead")).toEqual(["Made from your spec: 1 Feature."]);
  });
});
