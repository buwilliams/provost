import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SayRow, TakenBack } from "../src/api";
import { Held } from "./rail_made_up";
import { tookEffectHref } from "../src/parts/says";
import type { Live } from "../src/live";
import { offerDoes, sayMeta } from "../src/parts/says";
import { parse } from "../src/router";
import { FEA8, frame, LANTERN, OUT2, PRODUCTS, REL2 } from "./frame_made_up";
import { conversation, enter, FEA8_LINK, kernelOf, LANTERN_LINK, reply, say, stream, type, until } from "./speak_made_up";
import type { Called, FakeSource } from "./speak_made_up";

let root: HTMLElement;
let source: FakeSource;
let live: Live;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  ({ source, live } = stream());
});
afterEach(() => {
  render(null, root);
  root.remove();
  live.stop();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const AT_FEA8 = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8]);
const reads = (calls: Called[]) => calls.filter((call) => call.path === "/api/conversation");
const TSK12 = { kind: "task", id: "TSK-12", name: "Put the newest page first", href: "/p/lantern/t/TSK-12" };
const REL2_LINK = { kind: "release", id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" };

async function draw(): Promise<void> {
  render(<Held frame={AT_FEA8} route={parse("/p/lantern/f/FEA-8", "")} />, root);
  await until("the conversation is drawn", () => root.querySelector("#talk .me, #talk .hint") !== null && !(text("#talk .hint")[0] ?? "").startsWith("Reading"));
}

describe("the conversation above the box", () => {
  it("draws his words on the right and Provost's reply on the left, oldest first, with what it will do and what it changed", async () => {
    const made = reply(1, {
      will: "One Task under FEA-8. Nothing wider.",
      text: "It goes to FEA-8 as one Task.\nThe coordinating run is told.",
      intervention: "correction",
      placed: FEA8_LINK,
      did: [
        { change: 143, command: "make", thing: TSK12, field: null, from: null, to: null },
        { change: 144, command: "change", thing: REL2_LINK, field: "due", from: "2026-03-30", to: "2026-03-20" },
      ],
    });
    kernelOf({ "GET /api/conversation": () => conversation([say(1, { text: "Earlier words." }), say(2, { text: "Put the newest page first in the list,\nnot second.", replies: [made] })]) });
    await draw();
    expect(text("#talk .me .meta")).toEqual(["You · 03-21 12:01 · about FEA-8", "You · 03-21 12:02 · about FEA-8"]);
    expect(root.querySelectorAll("#talk .me .you")[1]!.textContent).toBe("Put the newest page first in the list,\nnot second.");
    expect(text("#talk .pv .meta")).toEqual(["Provost · 03-21 12:01"]);
    // What it will do is said under a label, so it is not read as part of the reply.
    expect(text("#talk .pvb .tk .tkl")).toEqual(["What Provost will do:"]);
    expect(text("#talk .pvb .tk .tkw")).toEqual(["One Task under FEA-8. Nothing wider."]);
    expect(root.querySelector("#talk .pvb .said")!.textContent).toBe("It goes to FEA-8 as one Task.\nThe coordinating run is told.");
    expect(text("#talk .pvb .placed")).toEqual(["A correction, at FEA-8 Comments on a shared book"]);
    expect(text("#talk .pvb .did li")).toEqual(["Made TSK-12 Put the newest page first", "Changed REL-2 Shelves · due: 2026-03-30 → 2026-03-20"]);
    expect([...root.querySelectorAll<HTMLAnchorElement>("#talk .pvb .did a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/t/TSK-12", "/p/lantern/r/REL-2"]);
    // What it did links to the record at its last change: the changes as they took effect. A reply that changed nothing has no such link.
    expect([...root.querySelectorAll<HTMLAnchorElement>("#talk .pvb .effect a")].map((a) => [a.textContent, a.getAttribute("href")])).toEqual([["As it took effect, in the record", "/p/lantern/history?change=144"]]);
    expect(tookEffectHref(reply(2), "/p/lantern/history")).toBeNull();
    expect(tookEffectHref(made, "/p/lantern/history?v=3")).toBe("/p/lantern/history?v=3&change=144");
    expect(tookEffectHref(made, null)).toBeNull();
    // Nothing to take back was offered, so no button is drawn.
    expect(root.querySelector("#talk .pvb .tb")).toBeNull();
  });

  it("keeps the Run link when the working status gives way to the reply", async () => {
    let answered = false;
    const waiting = say(1, { turn: { state: "working", run: "RUN-12", href: "/p/lantern/run/RUN-12" } });
    const done = say(1, { turn: { state: "answered", run: "RUN-12", href: "/p/lantern/run/RUN-12" }, replies: [reply(1, { text: "Kept at FEA-8." })] });
    const calls = kernelOf({ "GET /api/conversation": () => conversation([answered ? done : waiting]) });
    await draw();
    expect(text("#talk .pvb.wait")).toEqual(["Provost is reading it · RUN-12"]);
    expect(root.querySelector<HTMLAnchorElement>("#talk .pvb.wait a")?.getAttribute("href")).toBe("/p/lantern/run/RUN-12");
    expect(reads(calls).length).toBe(1);

    // What does not bear on this conversation reads nothing: another Product's words, another command of this one.
    source.tell("change", { product: "quill", n: 9, line: 1, command: "reply", things: [] });
    source.tell("change", { product: "lantern", n: 143, line: 1, command: "pause", things: [] });
    source.tell("run", { product: "lantern", run: "RUN-7", seq: 4, moved: true });
    source.tell("run", { product: "lantern", run: "RUN-12", seq: 4, moved: false });
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(reads(calls).length).toBe(1);

    answered = true;
    source.tell("change", { product: "lantern", n: 144, line: 1, command: "reply", things: ["SAY-1"] });
    await until("the reply is drawn", () => root.querySelector("#talk .pvb .said") !== null);
    expect(text("#talk .pvb .said")).toEqual(["Kept at FEA-8."]);
    expect(root.querySelector("#talk .pvb.wait")).toBeNull();
    expect(text("#talk .pv .meta a")).toEqual(["RUN-12"]);
    expect(root.querySelector("#talk .pv .meta a")?.getAttribute("href")).toBe("/p/lantern/run/RUN-12");
    expect(reads(calls).length).toBe(2);
  });

  it("catches up on a saved reply when the browser tab becomes visible again", async () => {
    const waiting = say(1, { turn: { state: "working", run: "RUN-12", href: "/p/lantern/run/RUN-12" } });
    let newest = waiting;
    kernelOf({ "GET /api/conversation": () => conversation([newest]) });
    source.tell("hello", { products: { lantern: 142 } });
    await draw();
    live.rest();
    newest = say(1, { replies: [reply(1)] });
    live.wake();
    source.tell("hello", { products: { lantern: 144 } });
    await until("the missed reply appears", () => text("#talk .pvb .said")[0] === "Reply 1.");
    expect(root.querySelector("#talk .pvb.wait")).toBeNull();
  });

  it("checks for missed replies when moving from Repeated work to its Run or reopening the Agent", async () => {
    let newest = say(1);
    const atProduct = frame([PRODUCTS, LANTERN]);
    kernelOf({ "GET /api/conversation": () => conversation([newest]) });
    render(<Held frame={atProduct} route={parse("/p/lantern", "?tab=needs&review=runs")} />, root);
    await until("the conversation opens", () => !!root.querySelector("#talk .me"));
    newest = say(1, { replies: [reply(1)] });
    render(<Held frame={atProduct} route={parse("/p/lantern/run/RUN-12", "")} />, root);
    await until("the Run has the answer", () => text("#talk .pvb .said")[0] === "Reply 1.");
    const toggle = root.querySelector<HTMLButtonElement>("#where button")!;
    if (!root.querySelector("#talk.folded")) toggle.click();
    await until("the Agent hides", () => !!root.querySelector("#talk.folded"));
    newest = say(2, { replies: [reply(2)] });
    toggle.click();
    await until("the Agent opens on the new reply", () => text("#talk .pvb .said")[1] === "Reply 2.");
  });

  it("keeps a reply that was being fetched when Earlier was pressed", async () => {
    let release!: () => void;
    const pending = new Promise<void>((resolve) => { release = resolve; });
    let answering = false;
    const calls = kernelOf({
      "GET /api/conversation": async (call) => {
        if (call.query.has("before")) return conversation([say(1)]);
        if (!answering) return conversation([say(2)], { more: true });
        await pending;
        return conversation([say(2, { replies: [reply(2)] })], { more: true });
      },
    });
    await draw();
    answering = true;
    source.tell("change", { product: "lantern", n: 144, line: 1, command: "reply", things: ["SAY-2"] });
    await until("the latest read starts", () => reads(calls).length === 2);
    root.querySelector<HTMLButtonElement>("#talk .earlier button")!.click();
    await until("older words arrive", () => text("#talk .me .you").length === 2);
    release();
    await until("the new reply arrives", () => text("#talk .pvb .said")[0] === "Reply 2.");
    expect(root.querySelector("#talk .earlier")).toBeNull();
  });

  it("follows a queued turn through work and a program notice when the Agent never answered", async () => {
    let state: SayRow["turn"]["state"] = "waiting";
    const calls = kernelOf({ "GET /api/conversation": () => conversation([say(1, {
      turn: { state, run: "RUN-12", href: "/p/lantern/run/RUN-12" },
      replies: state === "failed" ? [reply(1, { by: "program", text: "The attempt stopped." })] : [],
    })]) });
    await draw();
    expect(text("#talk .pvb.wait")).toEqual(["Queued · RUN-12"]);
    expect(root.querySelector("#talk .pvb.wait a")?.getAttribute("href")).toBe("/p/lantern/run/RUN-12");
    state = "working";
    source.tell("run", { product: "lantern", run: "RUN-12", seq: 8, moved: true });
    await until("the Agent starts", () => text("#talk .pvb.wait")[0] === "Provost is reading it · RUN-12");
    state = "failed";
    source.tell("run", { product: "lantern", run: "RUN-12", seq: 9, moved: true });
    await until("the failure is said", () => root.querySelector("#talk .pvb.failed") !== null);
    expect(text("#talk .pvb.failed")[0]).toContain("Provost's turn on these words failed. Your words are kept");
    expect(text("#talk .pv .meta")).toEqual(["Provost · 03-21 12:01 · answered by the program"]);
    expect(text("#talk .pv a")).toEqual(["RUN-12"]);
    expect(root.querySelector<HTMLAnchorElement>("#talk .pvb.failed a")?.getAttribute("href")).toBe("/p/lantern/run/RUN-12");
    expect(reads(calls).length).toBe(3);
  });

  it("shows his own words at once after a send, with the waiting line, before any event comes", async () => {
    kernelOf({
      "GET /api/conversation": () => conversation([]),
      "POST /api/say": (call) => ({ kind: "say", id: "SAY-1", thing: say(1, { text: String(call.body?.text), turn: { state: "waiting", run: "RUN-12", href: "/p/lantern/run/RUN-12" } }), change: 143 }),
    });
    await draw();
    const box = root.querySelector<HTMLTextAreaElement>("#talk textarea")!;
    type(box, "Put the newest page first in the list, not second.");
    enter(box);
    await until("his words are drawn", () => root.querySelector("#talk .me") !== null);
    expect(text("#talk .me .you")).toEqual(["Put the newest page first in the list, not second."]);
    expect(text("#talk .pvb.wait")).toEqual(["Queued · RUN-12"]);
  });

  it("takes his words back: the call names the words, and what was put back and what was left are shown with why", async () => {
    const before = say(3, { text: "Make it due 2026-03-20.", level: REL2_LINK, replies: [reply(3, { text: "REL-2 is due 2026-03-20 now.", can_take_back: true })] });
    const after: SayRow = { ...before, taken_back_ms: before.said_ms + 5 * 60000, replies: [{ ...before.replies[0]!, can_take_back: false }] };
    const result: TakenBack = {
      kind: "say",
      id: "SAY-3",
      thing: after,
      put_back: [{ change: 150, command: "change", thing: REL2_LINK, field: "due", from: "2026-03-20", to: "2026-03-30" }],
      left: [{ thing: TSK12, why: "An agent has already started on it." }],
      change: 150,
    };
    let taken = false;
    const calls = kernelOf({ "GET /api/conversation": () => conversation([taken ? after : before]), "POST /api/take/back": () => ((taken = true), result) });
    await draw();
    expect(text("#talk .me .meta")).toEqual(["You · 03-21 12:03 · about REL-2"]);
    const button = root.querySelector<HTMLButtonElement>("#talk .pvb .tb button")!;
    expect(button.textContent).toBe("take it back");
    button.click();
    await until("it is taken back", () => root.querySelector("#talk .you.back") !== null);
    const call = calls.find((c) => c.path === "/api/take/back")!;
    expect(call.method).toBe("POST");
    expect(call.body).toEqual({ product: "lantern", say: "SAY-3" });
    expect(text("#talk .me .meta")).toEqual(["You · 03-21 12:03 · about REL-2", "taken back 03-21 12:08"]);
    expect(root.querySelector("#talk .pvb .tb")).toBeNull();
    const shown = text("#talk .pv .pvb").pop()!;
    expect(shown).toContain("Taken back.");
    expect(shown).toContain("Put back:Changed REL-2 Shelves · due: 2026-03-20 → 2026-03-30");
    expect(shown).toContain("Left as it is:TSK-12 Put the newest page first: An agent has already started on it.");
  });

  it("shows a refused take-back as its plain message, and takes nothing back", async () => {
    const row = say(3, { replies: [reply(3, { can_take_back: true })] });
    kernelOf({ "GET /api/conversation": () => conversation([row]), "POST /api/take/back": () => ({ status: 409, body: { error: { code: "stale", message: "Those words were already taken back." } } }) });
    await draw();
    root.querySelector<HTMLButtonElement>("#talk .pvb .tb button")!.click();
    await until("the refusal is shown", () => root.querySelector("#talk .pvb .err") !== null);
    expect(text("#talk .pvb .err")).toEqual(["Those words were already taken back."]);
    expect(root.querySelector("#talk .you.back")).toBeNull();
  });

  it("draws an offer as a button that posts exactly its command and input, then reads the conversation again", async () => {
    const input = { product: "lantern", ask: "ASK-3", keep_default: true, always: true };
    const offered = say(1, { replies: [reply(1, { text: "That choice is yours alone.", offers: [{ label: "Keep going", command: "decide", input, spends: false }, { label: "Wake the work", command: "resume", input: { product: "lantern" }, spends: true }] })] });
    const calls = kernelOf({ "GET /api/conversation": () => conversation([offered]), "POST /api/decide": () => ({ kind: "ask", id: "ASK-3", thing: {}, change: 143 }) });
    await draw();
    expect(text("#talk .pvb .offer button")).toEqual(["Keep going", "Wake the work"]);
    // Beside the turn's own label, what the press does, in fixed words made from the command and its input.
    expect(text("#talk .pvb .offer span")).toEqual(["yours alone · it decides ASK-3: keeps its default, and for every time", "yours alone · it spends · it resumes the work of lantern"]);
    expect(offerDoes({ label: "x", command: "park", input: { product: "lantern", ask: "ASK-2" }, spends: false })).toBe("parks ASK-2 for later");
    expect(offerDoes({ label: "x", command: "give", input: { product: "lantern", what: "date", release: "REL-3", due: "2026-05-01" }, spends: false })).toBe("gives REL-3 its dates: due 2026-05-01");
    expect(offerDoes({ label: "Keep going", command: "delete", input: { product: "lantern", name: "Lantern" }, spends: false })).toBe('sends “delete” with {"product":"lantern","name":"Lantern"}');
    root.querySelector<HTMLButtonElement>("#talk .pvb .offer button")!.click();
    await until("the offer's command is posted", () => calls.some((c) => c.path === "/api/decide"));
    const call = calls.find((c) => c.path === "/api/decide")!;
    expect(call.method).toBe("POST");
    expect(call.body).toEqual(input);
    expect(call.key).toMatch(/^[0-9a-f-]{36}$/);
    await until("the conversation is read again", () => reads(calls).length === 2);
    expect(calls.filter((c) => c.method === "POST").length).toBe(1);
  });

  it("draws what a turn or an agent wrote as text: a script tag in a reply makes no element", async () => {
    const SCRIPT = '<script>window.spoken = 1</script>';
    const IMAGE = '<img src=x onerror="window.spoken = 2">';
    const evil = say(1, {
      text: IMAGE,
      level: { ...FEA8_LINK, name: SCRIPT },
      pointed: { screen: "/list" + SCRIPT, mark: "FEA-8", label: IMAGE, text: null, path: "main > button" },
      replies: [reply(1, { text: SCRIPT, will: IMAGE, placed: { ...FEA8_LINK, name: SCRIPT }, intervention: "correction", did: [{ change: 1, command: SCRIPT, thing: { ...TSK12, name: IMAGE }, field: SCRIPT, from: IMAGE, to: SCRIPT }], offers: [{ label: SCRIPT, command: "pause", input: {}, spends: false }] })],
    });
    kernelOf({ "GET /api/conversation": () => conversation([evil]) });
    await draw();
    expect(root.querySelector("#talk script")).toBeNull();
    expect(root.querySelector("#talk img")).toBeNull();
    expect((window as unknown as { spoken?: number }).spoken).toBeUndefined();
    expect(root.querySelector("#talk .pvb .said")!.textContent).toBe(SCRIPT);
    expect(root.querySelector("#talk .pvb .tk .tkw")!.textContent).toBe(IMAGE);
    expect(root.querySelector("#talk .me .you")!.textContent).toBe(IMAGE);
    expect(root.querySelector("#talk .me .meta")!.textContent).toContain(IMAGE);
    expect(root.querySelector("#talk .pvb .did")!.textContent).toContain(SCRIPT);
    expect(root.querySelector("#talk .pvb .offer button")!.textContent).toBe(SCRIPT);
  });

  it("marks quietly a reply the program made itself", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([say(1, { turn: { state: "none", run: null, href: null }, replies: [reply(1, { by: "program", text: "Kept. Nothing was changed." })] })]) });
    await draw();
    expect(text("#talk .pv .meta")).toEqual(["Provost · 03-21 12:01 · answered by the program, no turn"]);
    expect(root.querySelector("#talk .pv .meta a")).toBeNull();
    expect(root.querySelector("#talk .pvb.wait")).toBeNull();
  });

  it("links once to the actual Run of a completed exchange with several replies", async () => {
    const href = "/p/lantern/run/RUN-14?v=3";
    kernelOf({ "GET /api/conversation": () => conversation([say(1, {
      turn: { state: "answered", run: "RUN-14", href },
      replies: [reply(1, { by: "program" }), reply(2)],
    })]) });
    await draw();
    expect(text("#talk .pv .meta a")).toEqual(["RUN-14"]);
    expect(root.querySelector("#talk .pv .meta a")?.getAttribute("href")).toBe(href);
    expect(text("#talk .pv .meta")[1]).toBe("Provost · 03-21 12:02 · RUN-14");
  });

  it("loads the page before with 'Earlier', from the oldest words it holds", async () => {
    const calls = kernelOf({
      "GET /api/conversation": (call) => (call.query.get("before") === "31" ? conversation([say(29), say(30)], { more: false }) : conversation([say(31), say(32)], { more: true })),
    });
    await draw();
    expect(text("#talk .me .you")).toEqual(["Words 31.", "Words 32."]);
    const earlier = root.querySelector<HTMLButtonElement>("#talk .earlier button")!;
    expect(earlier.textContent).toBe("Earlier");
    earlier.click();
    await until("the page before is drawn", () => root.querySelectorAll("#talk .me").length === 4);
    expect(text("#talk .me .you")).toEqual(["Words 29.", "Words 30.", "Words 31.", "Words 32."]);
    expect(Object.fromEntries(reads(calls)[1]!.query)).toEqual({ product: "lantern", thing: "FEA-8", before: "31", limit: "30" });
    expect(root.querySelector("#talk .earlier")).toBeNull();

    // A later read of the newest page keeps what was loaded before it.
    source.tell("change", { product: "lantern", n: 150, line: 1, command: "say", things: [] });
    await until("it is read again", () => reads(calls).length === 3);
    await new Promise((resolve) => setTimeout(resolve, 5));
    expect(text("#talk .me .you")).toEqual(["Words 29.", "Words 30.", "Words 31.", "Words 32."]);
    expect(root.querySelector("#talk .earlier")).toBeNull();
  });

  it("says a read that failed in the kernel's own words, with a way to read again", async () => {
    let refuse = true;
    kernelOf({ "GET /api/conversation": () => (refuse ? { status: 500, body: { error: { code: "internal", message: "The copy could not be read." } } } : conversation([say(1)])) });
    render(<Held frame={AT_FEA8} route={parse("/p/lantern/f/FEA-8", "")} />, root);
    await until("the failure is said", () => root.querySelector("#talk .t-c .err") !== null);
    expect(text("#talk .t-c .err")[0]).toContain("The copy could not be read.");
    refuse = false;
    root.querySelector<HTMLButtonElement>("#talk .t-c .err button")!.click();
    await until("the conversation is drawn", () => root.querySelector("#talk .me") !== null);
    expect(root.querySelector("#talk .t-c .err")).toBeNull();
  });
});

describe("the line above his words", () => {
  it("keeps the original screen visible in later Product conversations", () => {
    for (const focus of ["Delivery", "Repeated work", "RUN-3"]) {
      const row = say(1, { focus, level: { kind: "product", id: "lantern", name: "Lantern", href: "/p/lantern" } });
      expect(sayMeta(row, "UTC", false)).toContain("about Lantern · " + focus);
    }
  });
  it("names the level, and the thing or screen he pointed at in the window on DEV", () => {
    expect(sayMeta(say(1, { level: LANTERN_LINK }), "UTC", false)).toBe("You · 03-21 12:01 · about Lantern");
    const pointed = { screen: "/list?sort=date", mark: "FEA-8", label: "Add a page", text: "Add a page", path: "main > button" };
    expect(sayMeta(say(1, { from: "window", pointed }), "UTC", false)).toBe("You · 03-21 12:01 · about FEA-8 · pointing at “Add a page” on /list?sort=date");
    expect(sayMeta(say(1, { from: "window", pointed: { ...pointed, label: null, text: null, mark: null } }), "UTC", false)).toBe("You · 03-21 12:01 · about FEA-8 · on the screen /list?sort=date");
    expect(sayMeta(say(1, { from: "window" }), "UTC", false)).toBe("You · 03-21 12:01 · about FEA-8 · from the window on DEV");
    expect(sayMeta(say(1, { ask: "ASK-2", outside: true }), "UTC", false)).toBe("You · 03-21 12:01 · about FEA-8 · with ASK-2 open · from outside");
    expect(sayMeta(say(1, { ask: "ASK-2" }), "UTC", true)).toBe("You · 03-21 12:01 · about FEA-8");
  });
});
