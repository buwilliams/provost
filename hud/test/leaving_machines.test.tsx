// Machines: where runs work. The list, one row a machine; one opened in place by the address; each machine's state
// in words, a line moved by the contract's body, a machine's limits, a machine added (its token shown once, inside the start command) and ended; and the runner's token on the tokens page.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { everySectionOpen, factOf, titles } from "./open_support";
import type { MachineRow, PlaceAt } from "../src/api";
import { page as machinesPage, machineWords, startCommand } from "../src/pages/Machines";
import { page as tokensPage } from "../src/pages/Tokens";
import { stateWords } from "../src/parts/runs";
import { parse } from "../src/router";
import { T0, glance, productsRow } from "./frame_made_up";
import { taking, token } from "./figures_made_up";
import { kernel } from "./pages_made_up";
import { machine } from "./leaving_made_up";
import { run } from "./runs_made_up";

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

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));
const tick = () => new Promise((done) => setTimeout(done, 0));
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const Machines = machinesPage.View;
const at = parse("/machines", "");
const GLANCE: PlaceAt<"products"> = glance([productsRow()], 0);
const HEARD = Date.UTC(2026, 2, 21, 10, 2);

const HERE = machine(0, { running: 2, waiting: 1, unpushed_commits: 1, lines: [{ product: "lantern", product_name: "Lantern", line: 1, href: "/p/lantern" }] });
const LOFT = machine(2, { name: "the loft", state: "not_heard", heard_ms: HEARD, unpushed_commits: 2, running: 1, lines: [{ product: "lantern", product_name: "Lantern", line: 2, href: "/p/lantern?v=2" }] });
const SHED = machine(3, { name: "the shed", state: "refused_version", version: "0.0.9", free_memory_mb: null, free_disk_mb: null, unpushed_commits: null });
/** Draw the page; `opened` is the machine the address opens (`?machine=`), none when left out. */
const draw = (machines: MachineRow[], again: () => void = () => {}, opened: string | null = null) =>
  render(<Machines data={{ machines, glance: GLANCE }} route={opened === null ? at : parse("/machines", "?machine=" + opened)} again={again} />, root);
const card = (id: string) => 'ul.machs li.mach[data-machine="' + id + '"]';
const row = "ul.machs li.mach .mrow";

async function type(selector: string, value: string) {
  const box = root.querySelector<HTMLInputElement>(selector)!;
  box.value = value;
  box.dispatchEvent(new Event("input", { bubbles: true }));
  await tick();
}
async function submit(selector: string) {
  root.querySelector<HTMLFormElement>(selector)!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
  await tick();
  await tick();
}

describe("a machine's state, in words", () => {
  it("says each state, the refused version loudly", () => {
    const said = (over: Partial<MachineRow>) => machineWords(machine(2, { heard_ms: HEARD, ...over }), "UTC");
    expect(machineWords(machine(0), "UTC")).toEqual({ text: "the kernel's own", loud: false });
    expect(said({ state: "heard" })).toEqual({ text: "heard 10:02", loud: false });
    expect(said({ state: "not_heard" })).toEqual({ text: "not heard from since 10:02", loud: true });
    expect(said({ state: "lost" })).toEqual({ text: "lost: not heard from since 10:02; its lines are paused until you move them", loud: true });
    expect(said({ state: "never", heard_ms: null })).toEqual({ text: "never heard from: its runner has not been started", loud: false });
    expect(said({ state: "refused_version", version: "0.0.9" })).toEqual({ text: "refused: its runner is version 0.0.9, which is not this Provost's", loud: true });
    expect(said({ state: "ended", token: token(102, { kind: "runner", struck_ms: Date.UTC(2026, 2, 20, 9, 0) }) })).toEqual({ text: "ended by you 03-20 09:00", loud: false });
  });

  it("never shares a word between a machine not heard from and a run that is stalled", () => {
    const wordsOf = (said: string) => new Set(said.toLowerCase().match(/[a-z]+/g) ?? []);
    const notHeard = [
      machineWords(machine(2, { state: "not_heard", heard_ms: HEARD }), "UTC").text,
      machineWords(machine(2, { state: "lost", heard_ms: HEARD }), "UTC").text,
      stateWords(run(9, { state: "not_heard", last_heard_ms: HEARD }), T0, "UTC"),
    ];
    const stalled = stateWords(run(6, { state: "stalled", last_heard_ms: T0 - 16 * 60000 }), T0, "UTC");
    expect(stalled).toBe("stalled: nothing heard for 16 min");
    for (const said of notHeard) {
      expect(said).not.toContain("stall");
      // "heard" is the one word both need (heard from, nothing heard); the word that names each state is its own.
      const shared = [...wordsOf(said)].filter((word) => wordsOf(stalled).has(word));
      expect(shared.filter((word) => word !== "heard")).toEqual([]);
    }
    draw([HERE, LOFT], () => {}, "mac-2");
    expect(clean(root.querySelector(card("mac-2"))?.textContent).toLowerCase()).not.toContain("stall");
  });
});

describe("the machines page", () => {
  it("reads the machines, and the glance for its frame", async () => {
    const k = kernel((address) => (address === "/api/machines" ? { machines: [HERE] } : GLANCE));
    vi.stubGlobal("fetch", k.fetch);
    const data = await machinesPage.read(at);
    expect([...k.asked].sort()).toEqual(["/api/machines", "/api/place"]);
    expect(machinesPage.frame(data)).toEqual(GLANCE.frame);
  });

  it("is the list: this machine first and each other, one row each with its name, whether it is heard and its runs; nothing else until one is opened", () => {
    draw([HERE, LOFT, SHED]);
    // One list: a header line with no control, and nothing above it.
    expect(titles(root)).toEqual(["Machines"]);
    expect(root.querySelector("section.sec button.secw")!.getAttribute("aria-expanded")).toBe("true");
    expect(root.querySelector(".ph")).toBeNull();
    expect(factOf(root, "machines")).toBe("3 · where runs work · 2 other machines beside this one");
    expect(text(row + " .nm")).toEqual(["this machine", "the loft", "the shed"]);
    expect(text(row + " .ms")).toEqual(["the kernel's own", "not heard from since 10:02", "refused: its runner is version 0.0.9, which is not this Provost's"]);
    expect(text(row + " .ms.loud").length).toBe(2);
    expect(text(row + " .runs")).toEqual(["2 at work, 1 waiting", "1 at work, 0 waiting", "0 at work, 0 waiting"]);
    // Each row opens that machine in place, by the address.
    expect([...root.querySelectorAll<HTMLAnchorElement>("ul.machs a.mrow")].map((a) => [a.getAttribute("href"), a.getAttribute("aria-expanded")])).toEqual([
      ["/machines?machine=here", "false"],
      ["/machines?machine=mac-2", "false"],
      ["/machines?machine=mac-3", "false"],
    ]);
    expect(root.querySelector("ul.machs dl")).toBeNull();
    expect(root.querySelector("ul.machs button")).toBeNull();
    expect(root.querySelector("ul.machs input")).toBeNull();
    expect(root.querySelector("p.moving")).toBeNull();
    // The form to add one is not on the page until "+ Add a machine" is pressed.
    expect(text(".secr button.addmach")).toEqual(["+ Add a machine"]);
    expect(root.querySelector("form.addm")).toBeNull();
  });

  it("opens one machine in place from the address: what is free, what is not pushed, its version, its lines, its limits", () => {
    draw([HERE, LOFT, SHED], () => {}, "here");
    expect(root.querySelectorAll("ul.machs li.open").length).toBe(1);
    expect(root.querySelector(card("here") + " a.mrow")?.getAttribute("href")).toBe("/machines");
    expect(root.querySelector(card("here") + " a.mrow")?.getAttribute("aria-expanded")).toBe("true");
    // The row stays as it was, opened or not.
    expect(text(row + " .nm")).toEqual(["this machine", "the loft", "the shed"]);
    expect(text(card("here") + " .runs")).toEqual(["2 at work, 1 waiting"]);
    expect(text(card("here") + " dd.free")).toEqual(["memory 9,120 MB · disk 178 GB"]);
    expect(text(card("here") + " dd.unpushed")).toEqual(["1 commit on this machine only"]);
    expect(text(card("here") + " dd.version")).toEqual(["0.1.0"]);
    expect(text(card("here") + " dd.lines a")).toEqual(["Lantern, line 1"]);
    // This machine cannot be ended, and is never lost.
    expect(root.querySelector(card("here") + " button.end")).toBeNull();
    expect(root.querySelector(card("here") + ' input[name="lost_minutes"]')).toBeNull();
    // What moving a line does is said in the opened machine, above its lines.
    const moving = root.querySelector(card("here") + " p.moving")!;
    expect(clean(moving.textContent)).toContain("its agents are stopped, its work is pushed, and its next session starts there");
    expect(moving.compareDocumentPosition(root.querySelector(card("here") + " dd.lines")!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    // The others stay rows.
    expect(root.querySelector(card("mac-2") + " dl")).toBeNull();

    // A machine that is not heard from shows what it last said as that, and what it has not pushed is not known.
    render(null, root);
    draw([HERE, LOFT, SHED], () => {}, "mac-2");
    expect(text(card("mac-2") + " dd.unpushed.stale")).toEqual(["not known since then"]);
    expect(text(card("mac-2") + " dd.free.stale")[0]).toMatch(/^when last heard, 10:02: memory /);
    expect(text(card("mac-2") + " button.end")).toEqual(["End"]);
    render(null, root);
    draw([HERE, LOFT, SHED], () => {}, "mac-3");
    expect(text(card("mac-3") + " dd.free")).toEqual(["memory not known · disk not known"]);
    expect(text(card("mac-3") + " dd.version.loud")).toEqual(["0.0.9"]);
    expect(text(card("mac-3") + " dd.lines")).toEqual(["none works here"]);
    // An address that names no machine opens none.
    render(null, root);
    draw([HERE, LOFT], () => {}, "mac-77");
    expect(root.querySelector("ul.machs li.open")).toBeNull();
  });

  it("moves a line by posting the contract's body, and reads again", async () => {
    const k = taking(() => ({ status: 200, body: { change: 144 } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    draw([HERE, LOFT, machine(4, { state: "ended" })], again, "mac-2");
    const pick = root.querySelector<HTMLSelectElement>(card("mac-2") + " select")!;
    // Any machine but its own and one that was ended.
    expect([...pick.options].map((o) => [o.value, clean(o.textContent)])).toEqual([
      ["", "Move it to…"],
      ["here", "this machine"],
    ]);
    const move = root.querySelector<HTMLButtonElement>(card("mac-2") + " button.move")!;
    expect(move.disabled).toBe(true);
    pick.value = "here";
    pick.dispatchEvent(new Event("change", { bubbles: true }));
    await tick();
    move.click();
    await tick();
    await tick();
    expect([k.calls[0]!.method, k.calls[0]!.url]).toEqual(["POST", "/api/move"]);
    expect(k.calls[0]!.body).toEqual({ product: "lantern", line: 2, machine: "here" });
    expect(k.calls[0]!.headers["Idempotency-Key"]).toMatch(UUID);
    expect(again).toHaveBeenCalledTimes(1);
  });

  it("shows the kernel's refusal of a move beside the line", async () => {
    const k = taking(() => ({ status: 400, body: { error: { code: "invalid", message: "Lantern has no remote.", detail: { field: "product", reason: "no_remote" } } } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    draw([HERE, LOFT], again, "here");
    const pick = root.querySelector<HTMLSelectElement>(card("here") + " select")!;
    pick.value = "mac-2";
    pick.dispatchEvent(new Event("change", { bubbles: true }));
    await tick();
    root.querySelector<HTMLButtonElement>(card("here") + " button.move")!.click();
    await tick();
    await tick();
    expect(k.calls[0]!.body).toEqual({ product: "lantern", line: 1, machine: "mac-2" });
    expect(text(card("here") + " dd.lines .err")).toEqual(["Lantern has no remote. Attach a remote to the Product first: a line is moved by what it pushed."]);
    expect(again).not.toHaveBeenCalled();
  });

  it("posts only the limit he changed, with the machine, and shows a refusal at its box", async () => {
    let refuse = false;
    const k = taking(() =>
      refuse ? { status: 400, body: { error: { code: "invalid", message: "Runs at once is a whole number above 0.", detail: { field: "runs_at_once" } } } } : { status: 200, body: { machine: "mac-2" } },
    );
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    draw([HERE, LOFT], again, "mac-2");
    expect([...root.querySelectorAll<HTMLInputElement>(card("mac-2") + " form.boxes input")].map((box) => [box.name, box.value])).toEqual([
      ["runs_at_once", "2"],
      ["memory_floor_mb", "1536"],
      ["disk_floor_mb", "5000"],
      ["lost_minutes", "30"],
    ]);
    await submit(card("mac-2") + " form.boxes");
    expect(k.calls.length).toBe(0);
    await type(card("mac-2") + ' input[name="lost_minutes"]', "45");
    await submit(card("mac-2") + " form.boxes");
    expect([k.calls[0]!.url, k.calls[0]!.body]).toEqual(["/api/limit", { machine: "mac-2", lost_minutes: 45 }]);
    expect(again).toHaveBeenCalledTimes(1);

    refuse = true;
    render(null, root);
    draw([HERE, LOFT], again, "here");
    await type(card("here") + ' input[name="runs_at_once"]', "none");
    await submit(card("here") + " form.boxes");
    expect(k.calls[1]!.body).toEqual({ machine: "here", runs_at_once: "none" });
    expect(text(card("here") + " form.boxes .err")).toEqual(["Runs at once is a whole number above 0."]);
    expect([...root.querySelectorAll<HTMLInputElement>(card("here") + " input.bad")].map((box) => box.name)).toEqual(["runs_at_once"]);
  });

  it("ends a machine from its opened head by striking its token; one that is ended is the last row, with nothing to open or press", async () => {
    let refuse = false;
    const k = taking(() => (refuse ? { status: 400, body: { error: { code: "invalid", message: "That token is struck already.", detail: {} } } } : { status: 200, body: { token: token(102, { kind: "runner", struck_ms: T0 }) } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    draw([HERE, machine(4, { name: "the barn", state: "ended", token: token(104, { kind: "runner", struck_ms: Date.UTC(2026, 2, 20, 9, 0) }) }), LOFT], again, "mac-2");
    expect(text(row + " .nm")).toEqual(["this machine", "the loft", "the barn"]);
    expect(text(card("mac-4") + " .ms")).toEqual(["ended by you 03-20 09:00"]);
    expect(root.querySelector(card("mac-4") + " a")).toBeNull();
    expect(root.querySelector(card("mac-4") + " button")).toBeNull();
    expect(root.querySelector(card("mac-4") + " input")).toBeNull();
    expect(root.querySelector(card("mac-4") + " .runs")).toBeNull();
    root.querySelector<HTMLButtonElement>(card("mac-2") + " .mhead button.end")!.click();
    await tick();
    await tick();
    expect([k.calls[0]!.url, k.calls[0]!.body]).toEqual(["/api/token", { act: "strike", id: "tok-102" }]);
    expect(again).toHaveBeenCalledTimes(1);
    // The kernel's refusal is said in the opened machine.
    refuse = true;
    root.querySelector<HTMLButtonElement>(card("mac-2") + " .mhead button.end")!.click();
    await tick();
    await tick();
    expect(text(card("mac-2") + " > .err")).toEqual(["the loft was not ended. That token is struck already."]);
    // An ended machine's address opens nothing.
    render(null, root);
    draw([HERE, machine(4, { state: "ended" })], again, "mac-4");
    expect(root.querySelector("ul.machs li.open")).toBeNull();
  });

  it("keeps a machine's name with a script tag as text, in its row, in the select and in a line's Product", () => {
    const bad = '<script>window.hit=1</script><img src=x onerror="window.hit=1">';
    draw([machine(0, { lines: [{ product: "lantern", product_name: bad, line: 1, href: "/p/lantern" }] }), machine(2, { name: bad, version: bad, state: "refused_version" })], () => {}, "here");
    expect(root.querySelector("script")).toBeNull();
    expect(root.querySelector("img")).toBeNull();
    expect((window as unknown as { hit?: number }).hit).toBeUndefined();
    expect(text(card("mac-2") + " .nm")).toEqual([bad]);
    expect(text(card("here") + " select option")[1]).toBe(bad);
    expect(text(card("here") + " dd.lines a")).toEqual([bad + ", line 1"]);
  });
});

describe("adding a machine", () => {
  const NEW = machine(5, { name: "the attic", state: "never", heard_ms: null, version: null, token: token(105, { kind: "runner", name: "the attic", product: "", line: 0 }) });
  const SECRET = "made-up-secret-attic";
  async function open() {
    root.querySelector<HTMLButtonElement>(".secr button.addmach")!.click();
    await tick();
  }

  it("puts the secret where the kernel's start command leaves its place", () => {
    expect(startCommand("PROVOST_URL=http://127.0.0.1:8790 PROVOST_TOKEN=<the token> provost runner", "s3")).toBe("PROVOST_URL=http://127.0.0.1:8790 PROVOST_TOKEN=s3 provost runner");
  });

  it("opens the form in place at the list's head, and Cancel takes it away", async () => {
    draw([HERE, LOFT]);
    expect(root.querySelector(".secr button.addmach")?.getAttribute("aria-expanded")).toBe("false");
    await open();
    expect(root.querySelector(".secr button.addmach")?.getAttribute("aria-expanded")).toBe("true");
    const form = root.querySelector("form.addm")!;
    expect(text("form.addm h3")).toEqual(["Add a machine"]);
    // Above the list, under the head.
    expect(form.compareDocumentPosition(root.querySelector("ul.machs")!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    root.querySelector<HTMLButtonElement>("form.addm button.cancel")!.click();
    await tick();
    expect(root.querySelector("form.addm")).toBeNull();
  });

  it("posts a runner's token with its name, shows the secret once inside the start command, and it is gone after a re-read", async () => {
    const k = taking(() => ({ status: 200, body: { token: NEW.token, secret: SECRET } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    draw([HERE], again);
    await open();
    await type("form.addm input", " the attic ");
    await submit("form.addm");
    expect([k.calls[0]!.url, k.calls[0]!.body]).toEqual(["/api/token", { act: "make", kind: "runner", name: "the attic" }]);
    expect(k.calls[0]!.headers["Idempotency-Key"]).toMatch(UUID);
    expect(again).toHaveBeenCalledTimes(1);
    // Until the page has read the new machine, the secret alone.
    expect(text("form.addm code.secret")).toEqual([SECRET]);
    // While the secret shows the form cannot be put away by Cancel: only by "I have it".
    expect(root.querySelector("form.addm button.cancel")).toBeNull();

    // The page reads again, and the kernel's row for the new machine carries its start command.
    draw([HERE, NEW], again);
    expect(text("form.addm code.secret")).toEqual(["PROVOST_HOME=~/.provost-runner PROVOST_URL=http://127.0.0.1:8790 PROVOST_TOKEN=" + SECRET + " provost runner"]);
    expect(text("form.addm .made")[0]).toContain("The token is shown this once and never again.");
    expect(text("form.addm .made")[0]).toContain("the coding agent its Products use with its sign-in");
    expect(root.textContent).not.toContain("<the token>");
    // The form stays open, with the secret, while he opens a machine of the list.
    draw([HERE, NEW], again, "mac-5");
    expect(root.querySelector(card("mac-5") + ".open")).not.toBeNull();
    expect(text("form.addm code.secret")[0]).toContain(SECRET);

    // He takes it off the page: it is gone with the form, and nothing the kernel gives brings it back.
    root.querySelector<HTMLButtonElement>("form.addm .made button")!.click();
    await tick();
    expect(root.textContent).not.toContain(SECRET);
    expect(root.querySelector("form.addm")).toBeNull();
    // A page read afresh (a reload) never holds it.
    render(null, root);
    draw([HERE, NEW]);
    expect(root.textContent).not.toContain(SECRET);
    expect(root.querySelector("code.secret")).toBeNull();
    expect(window.sessionStorage.length + window.localStorage.length).toBe(0);
  });

  it("refuses nothing itself: an empty name goes to the kernel, and its words are shown", async () => {
    const k = taking(() => ({ status: 400, body: { error: { code: "invalid", message: "A machine needs a name.", detail: { field: "name" } } } }));
    vi.stubGlobal("fetch", k.fetch);
    draw([HERE]);
    await open();
    await submit("form.addm");
    expect(k.calls[0]!.body).toEqual({ act: "make", kind: "runner", name: "" });
    expect(text("form.addm .err")).toEqual(["A machine needs a name."]);
    expect(root.querySelector("code.secret")).toBeNull();
  });
});

describe("a runner's token on the tokens page", () => {
  it("is shown as a machine's, with a link to Machines, and no Product or line", () => {
    const Tokens = tokensPage.View;
    render(<Tokens data={{ tokens: [token(1), token(102, { kind: "runner", name: "the loft", product: "", line: 0 })], glance: GLANCE }} route={parse("/tokens", "")} again={() => {}} />, root);
    const rows = [...root.querySelectorAll("table.toks tbody tr")].map((tr) => [...tr.querySelectorAll("td")].slice(0, 3).map((td) => clean(td.textContent)));
    expect(rows).toEqual([
      ["agent 1", "Lantern", "1"],
      ["the loft", "a machine's runner", ""],
    ]);
    expect(root.querySelector("table.toks tbody tr:nth-child(2) a")?.getAttribute("href")).toBe("/machines");
  });
});
