// One thing that needs him: what the detail draws, and each way he answers it.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AskRow, NeedDetail, Needs } from "../src/api";
import { page as needPage, tailOf } from "../src/pages/Need";
import { parse } from "../src/router";
import { ask, needsRead } from "./pages_made_up";
import { kernelOf, say, type, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  window.localStorage.clear();
  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.replaceState(null, "", "/p/lantern/needs/ASK-2");
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const button = (label: string) => [...root.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === label)!;
const Need = needPage.View;
/** What he can press about the answer: the row's buttons, without the words that open "Provost Agent". */
const ACTS = ".dec button:not(.tell-link)";
const REC = 'section.sec[data-section="record-words"]';
const TCH = 'section.sec[data-section="touches"]';
const FEA9 = { kind: "feature", id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" };
const TSK10 = { kind: "task", id: "TSK-10", name: "Invite a reader by e-mail", href: "/p/lantern/t/TSK-10" };
const REL3 = { kind: "release", id: "REL-3", name: "Later", href: "/p/lantern/r/REL-3" };
const CHOICE = ask(2, { question: "Sort by title or by date added?", default: "By date added", means: "The list is built sorted by date added.", kind: "choice" });

type Detailed = Needs & { detail: NeedDetail };
function read(row: AskRow, over: Partial<NeedDetail> = {}): Detailed {
  return { ...needsRead([row]), detail: { ask: row, raised: { by: "builder", at_ms: row.raised_ms, run_href: "/p/lantern/run/RUN-7" }, touches: [FEA9, TSK10], says: [say(4, { ask: row.id })], ...over } };
}

function draw(data: Detailed, again: () => void = () => {}): void {
  render(<Need data={data} route={parse("/p/lantern/needs/" + data.detail.ask.id, "")} again={again} />, root);
}

const decided = (row: AskRow) => ({ kind: "ask", id: row.id, thing: { ...row, state: "decided" }, change: 150 });
const sent = (calls: Called[]) => calls.map((call) => [call.path, call.body]);
/** The list is the Product's tab "Needs you" (item 273). */
const atList = () => window.location.pathname === "/p/lantern" && window.location.search === "?tab=needs" && window.location.hash === "";

describe("one thing that needs him", () => {
  it("is read with the ask named, and the top bar says its question", async () => {
    const calls = kernelOf({ "GET /api/needs": () => read(CHOICE) });
    const route = parse("/p/lantern/needs/ASK-2", "?v=2");
    const data = await needPage.read(route);
    expect(calls[0]!.query.toString()).toBe("product=lantern&ask=ASK-2&line=2");
    expect(needPage.tail?.(data)).toBe("needs you: sort by title or by date added?");
    expect(tailOf("REL-3 has no dates")).toBe("needs you: REL-3 has no dates");
  });

  it("shows a concise question, default and impact once, with the answer and links to the work", () => {
    draw(read(CHOICE));
    expect(text("section.sec .sech")).toEqual(["Your answer", "Related work"]);
    expect(text("h1")).toEqual([CHOICE.question]);
    expect(root.textContent!.split(CHOICE.question)).toHaveLength(2);
    expect(text(".pbar .pill")).toEqual(["Can wait"]);
    expect(text(".askid")).toEqual(["ASK-2"]);
    expect(root.querySelector(".pbar a")?.getAttribute("href")).toBe("/p/lantern/f/FEA-9");
    expect(text(".meaning")).toEqual([CHOICE.means]);
    expect(text(".sub2")[0]).toContain("Raised by builder, 03-20 14:20");
    expect(root.querySelector(".sub2 a")?.getAttribute("href")).toBe("/p/lantern/run/RUN-7");
    expect(text(TCH + " dt")).toEqual(["FEA-9", "TSK-10"]);
    expect([...root.querySelectorAll(TCH + " dd a")].map((a) => a.getAttribute("href"))).toEqual(["/p/lantern/f/FEA-9", "/p/lantern/t/TSK-10"]);
    expect(text(".dflt")).toEqual(["By date added"]);
    expect(text(ACTS)).toEqual(["Answer", "Keep the default", "Later", "Dismiss"]);
    expect(root.querySelectorAll(".said textarea").length).toBe(1);
    expect(text(".dec .tell-link")).toEqual(["Provost Agent"]);
    expect(root.querySelectorAll("[style], .sech button, details").length).toBe(0);
  });

  it("keeps a long request after the answer, with real lists, context and no repeated title", () => {
    const question = "Which readers can share?\n\n**Options**\n\n- Everyone\n- Invited readers only";
    const means = "Current evidence\n\n" + "One check failed. ".repeat(30) + "Last detail.";
    draw(read({ ...CHOICE, question, means }, { touches: [] }));
    expect(text("h1")).toEqual(["Which readers can share?"]);
    expect(root.textContent!.split("Which readers can share?")).toHaveLength(2);
    expect(text("section.sec .sech")).toEqual(["Your answer", "Details", "Why it matters"]);
    expect(text(REC + " .doc strong")).toEqual(["Options"]);
    expect(text(REC + " .doc li")).toEqual(["Everyone", "Invited readers only"]);
    expect(text('[data-section="meaning"] .doc')[0]).toContain("Last detail.");
    expect(root.querySelector(TCH)).toBeNull();
  });

  it("shows the complete original as readable text when even the first sentence needs shortening", () => {
    const question = "Should we " + "share another book with our readers ".repeat(20) + "this weekend?";
    draw(read({ ...CHOICE, question }));
    expect(text("h1")[0]!.length).toBeLessThanOrEqual(110);
    expect(text("h1")[0]!.endsWith("…")).toBe(true);
    expect(text(REC + " .doc")).toEqual([question]);
  });

  it("shows what holds up work, needs the owner, has no default, or ran on one", () => {
    draw(read(ask(1, { holds: true, his_alone: true, kind: "dates", thing: REL3 })));
    expect(text(".pbar .pill")).toEqual(["Holding up work"]);
    expect(text(".pbar a")).toEqual(["REL-3"]);
    expect(text(".sub2")[0]).toContain("Only you can answer");
    expect(text('section.sec[data-section="answer"] .f')).toEqual(["· No default"]);
    expect(text(ACTS)).toEqual(["Answer", "Later", "Dismiss"]);
    draw(read({ ...CHOICE, ran_on_default: true }));
    expect(text(".pbar .pill")).toEqual(["To confirm"]);
    expect(text(".defaultChoice b")).toEqual(["Default used"]);
    expect(text(".dflt")).toEqual([CHOICE.default]);
  });

  it("confirms a default already used on a variation, preserving the ability to undo it", async () => {
    const calls = kernelOf({ "POST /api/vetted": () => ({ marked: [CHOICE.id] }) });
    render(<Need data={read({ ...CHOICE, ran_on_default: true })} route={parse("/p/lantern/needs/ASK-2", "?v=2")} again={() => {}} />, root);
    button("Keep the default").click();
    await until("back at the Variation’s list", () => location.pathname === "/p/lantern" && location.search === "?v=2&tab=needs");
    expect(sent(calls)).toEqual([["/api/vetted", { product: "lantern", line: 2, ask: "ASK-2" }]]);
  });

  it("decides by the default", async () => {
    const calls = kernelOf({ "POST /api/decide": () => decided(CHOICE) });
    draw(read(CHOICE));
    button("Keep the default").click();
    await until("he is back at the list", atList);
    expect(sent(calls)).toEqual([["/api/decide", { product: "lantern", ask: "ASK-2", keep_default: true }]]);
  });

  it("decides by his own words, kept as he typed them", async () => {
    const calls = kernelOf({ "POST /api/decide": () => decided(CHOICE) });
    draw(read(CHOICE));
    expect(button("Answer").disabled).toBe(true);
    type(root.querySelector<HTMLTextAreaElement>(".said textarea")!, "By title,\nthen by date.");
    await until("the button wakes", () => !button("Answer").disabled);
    button("Answer").click();
    await until("he is back at the list", atList);
    expect(sent(calls)).toEqual([["/api/decide", { product: "lantern", ask: "ASK-2", answer: "By title,\nthen by date." }]]);
  });

  it("decides 'and for every time' when the tick is set", async () => {
    const calls = kernelOf({ "POST /api/decide": () => decided(CHOICE) });
    draw(read(CHOICE));
    root.querySelector<HTMLInputElement>(".dec input[type=checkbox]")!.click();
    await until("the tick is set", () => root.querySelector<HTMLInputElement>(".dec input[type=checkbox]")!.checked);
    button("Keep the default").click();
    await until("he is back at the list", atList);
    expect(sent(calls)).toEqual([["/api/decide", { product: "lantern", ask: "ASK-2", keep_default: true, always: true }]]);
  });

  it("parks it, and brings a parked one back", async () => {
    const calls = kernelOf({ "POST /api/park": (call) => ({ kind: "ask", id: "ASK-2", thing: { ...CHOICE, state: call.body?.back ? "open" : "parked" }, change: 150 }) });
    draw(read(CHOICE));
    const draft = root.querySelector<HTMLTextAreaElement>(".said textarea")!;
    draft.value = "Still considering this";
    draft.dispatchEvent(new Event("input", { bubbles: true }));
    await until("a draft is ready", () => !button("Answer").disabled);
    button("Later").click();
    await until("he is back at the list", atList);

    const again = vi.fn();
    draw(read({ ...CHOICE, state: "parked" }), again);
    expect(text(".pbar .pill")).toEqual(["For later"]);
    expect(root.querySelector<HTMLTextAreaElement>(".said textarea")?.value).toBe("Still considering this");
    expect(text(ACTS)).toEqual(["Answer", "Keep the default", "Bring it back", "Dismiss"]);
    button("Bring it back").click();
    await until("the page reads again", () => again.mock.calls.length === 1);
    expect(sent(calls)).toEqual([
      ["/api/park", { product: "lantern", ask: "ASK-2" }],
      ["/api/park", { product: "lantern", ask: "ASK-2", back: true }],
    ]);
  });

  it("dismisses it (item 275), and brings a dismissed one back (item 276)", async () => {
    const calls = kernelOf({ "POST /api/dismiss": (call) => ({ kind: "ask", id: "ASK-2", thing: { ...CHOICE, state: call.body?.back ? "open" : "dismissed" }, change: 150 }) });
    draw(read(CHOICE));
    // Every thing that needs him has its own answer, Later, and Dismiss.
    expect(text(ACTS)).toEqual(["Answer", "Keep the default", "Later", "Dismiss"]);
    button("Dismiss").click();
    await until("he is back at the list", atList);

    // Dismissed, its page says so and offers only the way back; a parked one can be dismissed too.
    const again = vi.fn();
    draw(read({ ...CHOICE, state: "dismissed", decided_ms: 1_770_000_000_000 }), again);
    expect(text(".pbar .pill")).toEqual(["Dismissed"]);
    expect(text(ACTS)).toEqual(["Bring it back"]);
    expect(text(".dec")[0]).toContain("Work continues without an answer.");
    button("Bring it back").click();
    await until("the page reads again", () => again.mock.calls.length === 1);
    expect(sent(calls)).toEqual([
      ["/api/dismiss", { product: "lantern", ask: "ASK-2" }],
      ["/api/dismiss", { product: "lantern", ask: "ASK-2", back: true }],
    ]);
    draw(read({ ...CHOICE, state: "parked" }));
    expect(text(ACTS)).toEqual(["Answer", "Keep the default", "Bring it back", "Dismiss"]);
  });

  it("shows a stale answer as the kernel's words with the row as it stands now, and reads again", async () => {
    const current = { ...CHOICE, state: "decided", answer: "By title" };
    kernelOf({ "POST /api/decide": () => ({ status: 409, body: { error: { code: "stale", message: "ASK-2 is decided already.", detail: { current } } } }) });
    const again = vi.fn();
    draw(read(CHOICE), again);
    button("Keep the default").click();
    await until("the refusal is shown", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["Provost did not take it: ASK-2 is decided already. It stands as decided: By title."]);
    expect(again).toHaveBeenCalledTimes(1);
    expect(window.location.pathname).toBe("/p/lantern/needs/ASK-2");
  });

  it("shows any other refusal as its message and stays", async () => {
    kernelOf({ "POST /api/decide": () => ({ status: 400, body: { error: { code: "invalid", message: "ASK-2 has no default to keep.", detail: { field: "keep_default" } } } }) });
    const again = vi.fn();
    draw(read(CHOICE), again);
    button("Keep the default").click();
    await until("the refusal is shown", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["Provost did not take it: ASK-2 has no default to keep."]);
    expect(again).not.toHaveBeenCalled();
  });

  it("gives a Release's dates where a date answers it, the ask named on the give", async () => {
    const dates = ask(1, { holds: true, his_alone: true, kind: "dates", gives: "date", thing: REL3 });
    const calls = kernelOf({ "POST /api/give": () => ({ kind: "release", id: "REL-3", change: 150 }) });
    draw(read(dates, { touches: [REL3, FEA9] }));
    expect(text("form.dt tbody td.id")).toEqual(["REL-3 Later"]);
    const due = root.querySelector<HTMLInputElement>('form.dt input[aria-label="Due date of REL-3"]')!;
    due.value = "2026-03-20";
    due.dispatchEvent(new Event("input", { bubbles: true }));
    await until("the box holds it", () => root.querySelector<HTMLInputElement>('form.dt input[aria-label="Due date of REL-3"]')!.value === "2026-03-20");
    root.querySelector<HTMLFormElement>("form.dt")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("he is back at the list", atList);
    expect(sent(calls)).toEqual([["/api/give", { product: "lantern", what: "date", release: "REL-3", due: "2026-03-20", ask: "ASK-1" }]]);
  });

  it("gives one box suited to the ask: on a dates ask the dates form, with 'Later' and the way to answer in words beside it", () => {
    draw(read(ask(1, { holds: true, his_alone: true, kind: "dates", gives: "date", thing: REL3 }), { touches: [REL3, FEA9] }));
    expect(root.querySelectorAll("form.dt").length).toBe(1);
    expect(text("form.dt th")).toEqual(["Release", "Start", "Due"]);
    expect(root.querySelector("textarea")).toBeNull();
    expect(text("form.dt button")).toEqual(["Save dates"]);
    expect(text(ACTS)).toEqual(["Later", "Dismiss", "Answer in words instead"]);
    // No default and no words box: nothing "for every time" would go with.
    expect(root.querySelector(".dec label.al")).toBeNull();
    expect(text(".dec > span")).toEqual(["Or answer through the Provost Agent."]);
    expect(root.textContent).not.toContain("on the right");
  });

  it("a dates ask is still answered in words: the words box takes the place of the dates form, and back", async () => {
    const dates = ask(1, { holds: true, his_alone: true, kind: "dates", gives: "date", thing: REL3 });
    const calls = kernelOf({ "POST /api/decide": () => decided(dates) });
    draw(read(dates, { touches: [REL3, FEA9] }));
    button("Answer in words instead").click();
    await until("the words box is the one box", () => root.querySelector(".said textarea") !== null);
    expect(root.querySelector("form.dt")).toBeNull();
    expect(text(ACTS)).toEqual(["Answer", "Later", "Dismiss", "Set the dates instead"]);
    expect(root.querySelectorAll(".dec label.al").length).toBe(1);
    button("Set the dates instead").click();
    await until("the dates form is back", () => root.querySelector("form.dt") !== null);
    expect(root.querySelector("textarea")).toBeNull();
    button("Answer in words instead").click();
    await until("the words box is back", () => root.querySelector(".said textarea") !== null);
    type(root.querySelector<HTMLTextAreaElement>(".said textarea")!, "Leave the dates; I will set them next week.");
    await until("Answer can be pressed", () => !button("Answer").disabled);
    root.querySelector<HTMLInputElement>(".dec label.al input")!.click();
    await until("the tick is set", () => root.querySelector<HTMLInputElement>(".dec label.al input")!.checked);
    button("Answer").click();
    await until("he is back at the list", atList);
    expect(sent(calls)).toEqual([["/api/decide", { product: "lantern", ask: "ASK-1", answer: "Leave the dates; I will set them next week.", always: true }]]);
  });

  it("a dates ask and a figure ask that have a default keep 'Keep the default' and 'and for every time' beside their box", async () => {
    const dates = ask(1, { holds: false, kind: "dates", gives: "date", thing: REL3, default: "Keep the dates as they are" });
    const calls = kernelOf({ "POST /api/decide": () => decided(dates) });
    draw(read(dates, { touches: [REL3] }));
    expect(root.querySelectorAll("form.dt").length).toBe(1);
    expect(text(ACTS)).toEqual(["Keep the default", "Later", "Dismiss", "Answer in words instead"]);
    expect(root.querySelectorAll(".dec label.al").length).toBe(1);
    // The form's own button is the one that stands out: one focus.
    expect(button("Keep the default").className).toBe("btn");
    button("Keep the default").click();
    await until("he is back at the list", atList);
    expect(sent(calls)).toEqual([["/api/decide", { product: "lantern", ask: "ASK-1", keep_default: true }]]);
    render(null, root);
    draw(read(ask(5, { gives: "figure", kind: "money", thing: null, default: "Go on by the estimate" })));
    expect(text(ACTS)).toEqual(["Keep the default", "Later", "Dismiss", "Answer in words instead"]);
  });

  it("on a figure ask the one box is the way to the cost page, told which ask the figure answers; words take its place when asked for", async () => {
    const money = ask(5, { gives: "figure", kind: "figure", thing: null });
    const calls = kernelOf({ "POST /api/decide": () => decided(money) });
    draw(read(money));
    expect(text(".card.fig a")).toEqual(["Give a cost figure"]);
    expect(root.querySelector(".card.fig a")?.getAttribute("href")).toBe("/p/lantern/cost?ask=ASK-5");
    expect(root.querySelector("textarea")).toBeNull();
    expect(text(ACTS)).toEqual(["Later", "Dismiss", "Answer in words instead"]);
    expect(root.querySelector(".dec label.al")).toBeNull();
    button("Answer in words instead").click();
    await until("the words box is the one box", () => root.querySelector(".said textarea") !== null);
    expect(root.querySelector(".card.fig")).toBeNull();
    expect(text(ACTS)).toEqual(["Answer", "Later", "Dismiss", "Give the figure instead"]);
    type(root.querySelector<HTMLTextAreaElement>(".said textarea")!, "It came to about six hundred dollars.");
    await until("Answer can be pressed", () => !button("Answer").disabled);
    button("Answer").click();
    await until("he is back at the list", atList);
    expect(sent(calls)).toEqual([["/api/decide", { product: "lantern", ask: "ASK-5", answer: "It came to about six hundred dollars." }]]);
  });

  it("a new answer can replace an applied default and takes the owner back to the single list", async () => {
    const ran = ask(2, { question: "Sort by title or by date added?", default: "By date added", kind: "choice", state: "open", ran_on_default: true, vetted_ms: null });
    const calls = kernelOf({ "POST /api/decide": () => decided(ran) });
    draw(read(ran));
    type(root.querySelector<HTMLTextAreaElement>(".said textarea")!, "By title.");
    await until("Answer can be pressed", () => !button("Answer").disabled);
    button("Answer").click();
    await until("back at the list", atList);
    expect(sent(calls)).toEqual([["/api/decide", { product: "lantern", ask: "ASK-2", answer: "By title." }]]);
    draw(read({ ...ran, state: "decided", answer: "By title." }));
    expect(text(".dec .was")).toEqual(["By title."]);
    expect(root.querySelector(".said")).toBeNull();
  });

  it("an ask about dates that names no Release is answered in words", () => {
    draw(read(ask(1, { kind: "dates", gives: "date", thing: null }), { touches: [FEA9] }));
    expect(root.querySelector("form.dt")).toBeNull();
    expect(root.querySelectorAll(".said textarea").length).toBe(1);
    expect(text(ACTS)).toEqual(["Answer", "Later", "Dismiss"]);
  });

  it("sends no date while none is filled in", async () => {
    const calls = kernelOf({});
    draw(read(ask(1, { gives: "date", thing: REL3 }), { touches: [] }));
    root.querySelector<HTMLFormElement>("form.dt")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("it says why", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["Provost did not take it: Give at least one date first."]);
    expect(calls).toEqual([]);
  });

  it("links to the cost page where a figure answers it", () => {
    draw(read(ask(5, { gives: "figure", kind: "figure", thing: null })));
    expect(root.querySelector(".card.fig a")?.getAttribute("href")).toBe("/p/lantern/cost?ask=ASK-5");
    expect(text(".pbar .pill")).toEqual(["Can wait"]);
    expect(text(".pbar")[0]).toContain("Lantern");
  });

  it("gives a secret from a password box that is emptied at once, and never draws its value", async () => {
    const VALUE = "not-a-real-key-123";
    const secret = ask(4, { holds: true, his_alone: true, kind: "secrets", gives: "secret", secret_name: "MAIL_KEY", question: "A key for the made-up mail sender" });
    let release: (answer: unknown) => void = () => {};
    const calls = kernelOf({ "POST /api/give": () => new Promise((done) => (release = done)) });
    draw(read(secret));
    const box = root.querySelector<HTMLInputElement>("form.secret input.sec")!;
    expect(box.type).toBe("password");
    expect(text("form.secret .sname")).toEqual(["MAIL_KEY"]);
    box.value = VALUE;
    box.dispatchEvent(new Event("input", { bubbles: true }));
    root.querySelector<HTMLFormElement>("form.secret")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    // Emptied before the kernel has answered.
    expect(box.value).toBe("");
    await until("the give is sent", () => calls.length === 1);
    expect(sent(calls)).toEqual([["/api/give", { product: "lantern", what: "secret", name: "MAIL_KEY", value: VALUE, ask: "ASK-4" }]]);
    expect(root.innerHTML).not.toContain(VALUE);
    release({ kind: "secret", id: "MAIL_KEY", thing: { name: "MAIL_KEY", given_ms: 1 }, change: 150 });
    await until("he is back at the list", atList);
    expect(root.innerHTML).not.toContain(VALUE);
    expect(root.querySelector<HTMLInputElement>("form.secret input.sec")?.value ?? "").toBe("");
  });

  it("offers no words, no 'Answer' and no 'for every time' on a secret: only its box and 'Later'", () => {
    const secret = ask(4, { holds: true, his_alone: true, kind: "secrets", gives: "secret", secret_name: "MAIL_KEY", question: "A key for the made-up mail sender" });
    draw(read(secret));
    // Words are kept in the record; a secret typed there by mistake would be too.
    expect(root.querySelector("textarea")).toBeNull();
    expect(text(ACTS)).toEqual(["Later", "Dismiss"]);
    expect(root.querySelector(".dec label.al")).toBeNull();
    expect(text(".dec > span")).toEqual(["Use the secure field above. Never send secrets to the Provost Agent."]);
    expect(text(".pbar .pill")).toEqual(["Holding up work"]);
    expect(text(".pbar a")).toEqual(["FEA-9"]);
    expect(root.querySelector("form.secret input.sec")).not.toBeNull();
  });

  it("keeps a refused secret out of the page too: the box stays empty and only the kernel's words are shown", async () => {
    const VALUE = "not-a-real-key-456";
    kernelOf({ "POST /api/give": () => ({ status: 400, body: { error: { code: "invalid", message: "A secret's value is 1 to 8,192 characters.", detail: { field: "value" } } } }) });
    draw(read(ask(4, { gives: "secret", secret_name: null })));
    const name = root.querySelector<HTMLInputElement>('form.secret input[name="secret-name"]')!;
    name.value = "MAIL_KEY";
    const box = root.querySelector<HTMLInputElement>("form.secret input.sec")!;
    box.value = VALUE;
    root.querySelector<HTMLFormElement>("form.secret")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("the refusal is shown", () => root.querySelector(".err") !== null);
    expect(text(".err")).toEqual(["Provost did not take it: A secret's value is 1 to 8,192 characters."]);
    expect(box.value).toBe("");
    expect(root.innerHTML).not.toContain(VALUE);
  });

  it("refuses a secret with no value or a name that is not a name, before anything is sent", async () => {
    const calls = kernelOf({});
    draw(read(ask(4, { gives: "secret", secret_name: null })));
    const form = root.querySelector<HTMLFormElement>("form.secret")!;
    root.querySelector<HTMLInputElement>('form.secret input[name="secret-name"]')!.value = "mail key";
    root.querySelector<HTMLInputElement>("form.secret input.sec")!.value = "x";
    form.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    await until("it says why", () => root.querySelector(".err") !== null);
    expect(text(".err")[0]).toContain("letters, digits and _ only");
    expect(root.querySelector<HTMLInputElement>("form.secret input.sec")!.value).toBe("");
    expect(calls).toEqual([]);
  });

  it("draws one that is answered with its answer and nothing to press, and one kept on its default with a way back", async () => {
    draw(read({ ...CHOICE, state: "decided", answer: "By title", decided_ms: CHOICE.raised_ms + 3600000, settled_by: "STD-2" }));
    expect(text(".pbar .pill")).toEqual(["Answered"]);
    expect(text(".dec .was")).toEqual(["By title"]);
    expect(text(".dec")[0]).toContain("Settled 03-20 15:20. Answered by rule STD-2.");
    expect(root.querySelector(".dec a")?.getAttribute("href")).toBe("/p/lantern/configure?tab=stands");
    expect(root.querySelectorAll(".dec button, .said, form").length).toBe(0);

    const calls = kernelOf({ "POST /api/vetted": () => ({ marked: ["ASK-2"], counts: { total: 0, not_seen: 0, not_vetted: 0 }, change: 151 }) });
    const again = vi.fn();
    draw(read({ ...CHOICE, state: "decided", ran_on_default: true, vetted_ms: CHOICE.raised_ms + 60000 }), again);
    expect(text(".dec .was")).toEqual(["The default: By date added"]);
    button("Undo confirmation").click();
    await until("the page reads again", () => again.mock.calls.length === 1);
    expect(sent(calls)).toEqual([["/api/vetted", { product: "lantern", ask: "ASK-2", undo: true }]]);
  });

  it("ignores stale collapsed section preferences and always draws related work", () => {
    window.localStorage.setItem("provost.section.need.touches", "closed");
    draw(read(CHOICE));
    expect(text(TCH + " dt")).toEqual(["FEA-9", "TSK-10"]);
    expect(root.querySelector(TCH + " button.secw")).toBeNull();
  });

  it("draws every word an agent wrote as text", async () => {
    const evil = '<img src=x onerror="window.struck=true"><script>window.struck=true</script>';
    draw(read(ask(2, { question: evil, means: evil, default: evil, kind: evil, raised_by: evil, thing: { ...FEA9, name: evil } }), { raised: { by: evil, at_ms: 0, run_href: null }, touches: [{ ...TSK10, name: evil }] }));
    expect(root.querySelectorAll("script, img, [onerror]").length).toBe(0);
    expect(root.textContent!.split("<script>").length - 1).toBeGreaterThanOrEqual(6);
  });
});
