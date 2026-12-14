// Choosing a variation: what it would do is read first; where that takes a line off DEV, keeps a DEV that costs or
// leaves landings out it is shown in place and nothing is written until the second press, and otherwise it is chosen
// at the one press. The page then says what happened from the answer, and "Undo" takes it back. And the offer of a DEV in a
// reply of Provost, which only opens the confirm. Made-up data only.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LineChosen, LineRow, MainBack, MainChosen } from "../src/api";
import { page } from "../src/pages/Variations";
import { OFFERED, Say, offerDoes } from "../src/parts/says";
import { current, parse } from "../src/router";
import { Variations } from "./draw_support";
import { frame, LANTERN, OUT2, PRODUCTS, REL2 } from "./frame_made_up";
import { FEA9_THING, LANTERN_THING, variation } from "./lines_made_up";
import { kernelOf, reply, say, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";
import { FEA9_COMPARE, FEA9_CRUMB, FEA9_PAGE, column, devOf, feaA, feaB, feaBase, featureCompare, featureStanding, mainPreview, productCompare } from "./variations_made_up";

let root: HTMLElement;
let again = 0;
beforeEach(() => {

  root = document.createElement("div");
  document.body.appendChild(root);
  again = 0;
});
afterEach(() => {
  vi.restoreAllMocks();
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));
const hrefs = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.getAttribute("href"));
const posts = (calls: Called[]) => calls.filter((c) => c.method === "POST").map((c) => c.body);
const B_NAMED = { n: 5, letter: "B", of: FEA9_THING };
const CHOSEN: LineChosen = { state: "not_landed", at_ms: Date.UTC(2026, 2, 21, 9, 0), task: "TSK-31", task_href: "/p/lantern/t/TSK-31", reason: null, commit: null };

function compare(columns = featureCompare()): void {
  window.history.replaceState(null, "", FEA9_COMPARE);
  render(<page.View data={columns} route={parse("/p/lantern/variations", "?of=FEA-9")} again={() => again++} />, root);
}

describe("choosing a variation of a Feature, in its column", () => {
  const chosen: MainChosen = { change: 160, line: feaA({ chosen: CHOSEN }), level: "feature", at_once: false, set_aside: [B_NAMED], came_off_dev: [], task: { id: "TSK-31", href: "/p/lantern/t/TSK-31" } };

  it("where it takes a line off DEV: shows what it would do first, and posts nothing more until the second press", async () => {
    const calls = kernelOf({ "POST /api/main": (call) => (call.body!.preview === true ? mainPreview(feaA(), { sets_aside: [B_NAMED], comes_off_dev: [B_NAMED] }) : chosen) });
    compare();
    root.querySelector<HTMLButtonElement>(".cmp button.choose")!.click();
    await until("the preview is drawn", () => root.querySelector(".vdp.chs") !== null);
    expect(posts(calls)).toEqual([{ product: "lantern", variation: 4, preview: true }]);
    expect(text(".vdp.chs > b")).toEqual(["Choose variation A of FEA-9"]);
    expect(text(".vdp.chs .does")).toEqual(["It is not landed at once: agents join it with what the line it was made from did since, about one loop, and the result comes to you to confirm."]);
    expect(root.querySelector(".vdp.chs .notin")).toBeNull();
    expect(text(".vdp.chs .aside")).toEqual(["Set aside, and kept: variation B of FEA-9."]);
    expect(text(".vdp.chs .offdev")).toEqual(["Comes off DEV: variation B of FEA-9."]);
    // A line comes off DEV, so the next sentence does not say that nothing changes there.
    expect(text(".vdp.chs .ondev")).toEqual(["Lantern's own DEV does not change."]);
    expect(text(".vdp.chs .bt")).toEqual(["Choose ANot now"]);
    expect(again).toBe(0);

    // "Not now" closes it, and nothing was written.
    root.querySelector<HTMLButtonElement>(".vdp.chs .notnow")!.click();
    await until("it is closed", () => root.querySelector(".vdp.chs") === null);
    expect(calls.length).toBe(1);

    root.querySelector<HTMLButtonElement>(".cmp button.choose")!.click();
    await until("the preview is drawn again", () => root.querySelector(".vdp.chs") !== null);
    root.querySelector<HTMLButtonElement>(".vdp.chs .dochoose")!.click();
    await until("it is read again", () => again === 1);
    expect(posts(calls)).toEqual([{ product: "lantern", variation: 4, preview: true }, { product: "lantern", variation: 4, preview: true }, { product: "lantern", variation: 4 }]);
    expect(text(".vsay")).toEqual(["You chose variation A of FEA-9. Chosen, not yet landed. Agents join it with what the line did since, about one loop, and the result comes to you to confirm. The landing is TSK-31. Set aside, and kept: variation B of FEA-9. Undo"]);
    expect(hrefs(".vsay a")).toEqual(["/p/lantern/t/TSK-31"]);
  });

  it("'Undo' beside what happened posts back for the chosen line and says what came back", async () => {
    const back: MainBack = { change: 161, line: feaA(), brought_back: [B_NAMED], task: null };
    const calls = kernelOf({ "POST /api/main": (call) => (call.body!.preview === true ? mainPreview(feaA()) : call.body!.back === true ? back : chosen) });
    compare();
    // Nothing comes off DEV and nothing is left out: it is chosen at the one press, with no second question.
    root.querySelector<HTMLButtonElement>(".cmp button.choose")!.click();
    await until("it says what happened", () => root.querySelector(".vsay .undo") !== null);
    expect(root.querySelector(".vdp.chs")).toBeNull();
    expect(posts(calls)).toEqual([{ product: "lantern", variation: 4, preview: true }, { product: "lantern", variation: 4 }]);
    root.querySelector<HTMLButtonElement>(".vsay .undo")!.click();
    await until("it is read again", () => again === 2);
    expect(posts(calls).at(-1)).toEqual({ product: "lantern", variation: 4, back: true });
    expect(text(".vsay")).toEqual(["You took your choice back. Brought back: variation B of FEA-9. What the choice took off DEV stays off until you put it there again."]);
  });

  it("shows a refusal of the preview or of the choice in the kernel's plain words", async () => {
    kernelOf({ "POST /api/main": () => ({ status: 400, body: { error: { code: "invalid", message: "Variation B is chosen already. Undo that first.", detail: { field: "variation", reason: "another_chosen", line: 5 } } } }) });
    compare();
    root.querySelector<HTMLButtonElement>(".cmp button.choose")!.click();
    await until("the refusal is shown", () => root.querySelector(".chp .err") !== null);
    expect(text(".chp .err")).toEqual(["Variation B is chosen already. Undo that first."]);
    expect(root.querySelector(".vdp.chs")).toBeNull();
  });

  it("draws the chosen states in the column: not yet landed with its Task and Undo, could not be landed with why", () => {
    const a = feaA({ chosen: CHOSEN });
    compare(featureCompare([column(feaBase(), featureStanding()), column(a, featureStanding(), { can_undo: true })]));
    expect(text('.cmp tr[data-row="Choose"] td')).toEqual(["Choose", "The main line", "Chosen, not yet landed · TSK-31Undo"]);
    expect(root.querySelector(".cmp button.choose")).toBeNull();
    render(null, root);

    const parked = feaA({ chosen: { ...CHOSEN, state: "could_not", reason: "cannot be joined: both changed the list's heading" } });
    compare(featureCompare([column(feaBase(), featureStanding()), column(parked, featureStanding(), { can_undo: true })]));
    expect(text('.cmp tr[data-row="Choose"] td')[2]).toBe("Chosen, could not be landed: cannot be joined: both changed the list's heading · TSK-31 · it needs you ›Undo");
    expect(hrefs('.cmp tr[data-row="Choose"] a.toask')).toEqual(["/p/lantern/needs"]);
    render(null, root);

    const undoing = feaA({ n: 6, state: "landed", chosen: { ...CHOSEN, state: "undoing", task: "TSK-40", task_href: "/p/lantern/t/TSK-40" } });
    compare(featureCompare([column(feaBase(), featureStanding()), column(undoing, featureStanding())]));
    expect(text(".vrow .s")).toEqual(["Landed; agents are undoing the landing · TSK-40 · Building · 0 of 3 Tasks"]);
    expect(text(".vrow .a")).toEqual([""]);
  });

  it("undoing a landing names the Task that undoes it", async () => {
    const landed = feaA({ n: 6, state: "landed", dev: feaB().dev, chosen: { ...CHOSEN, state: "landed", task: null, task_href: null, commit: "4c1e9a7" } });
    const back: MainBack = { change: 170, line: { ...landed, chosen: { ...landed.chosen!, state: "undoing", task: "TSK-40", task_href: "/p/lantern/t/TSK-40" } }, brought_back: [], task: { id: "TSK-40", href: "/p/lantern/t/TSK-40" } };
    const calls = kernelOf({ "POST /api/main": () => back });
    compare(featureCompare([column(feaBase(), featureStanding()), column(landed, featureStanding(), { can_undo: true })]));
    root.querySelector<HTMLButtonElement>(".vrow .undo")!.click();
    await until("it is read again", () => again === 1);
    expect(posts(calls)).toEqual([{ product: "lantern", variation: 6, back: true }]);
    expect(text(".vsay")).toEqual(["You took your choice back. What the choice took off DEV stays off until you put it there again. Agents undo the landing: TSK-40."]);
  });
});

describe("choosing a variation of the Product", () => {
  const A = () => variation(2, "A", LANTERN_THING, "Try the reading list as a week planner.");
  const EARLIER = { n: 1, letter: null, of: null };
  const OFF = { n: 4, letter: "A", of: FEA9_THING };

  it("says it is the main line at once, how many landings are not in it, each line set aside and off DEV, and what DEV shows", async () => {
    const chosen: MainChosen = { change: 180, line: { ...A(), main: true }, level: "product", at_once: true, set_aside: [EARLIER, OFF, B_NAMED], came_off_dev: [OFF], task: null };
    const calls = kernelOf({ "POST /api/main": (call) => (call.body!.preview === true ? mainPreview(A(), { level: "product", at_once: true, landings_not_in_it: 2, sets_aside: [EARLIER, OFF, B_NAMED], comes_off_dev: [OFF], dev: "main_dev_shows_earlier_line" }) : chosen) });
    window.history.replaceState(null, "", "/p/lantern/variations");
    render(<page.View data={productCompare()} route={parse("/p/lantern/variations", "")} again={() => again++} />, root);
    root.querySelector<HTMLButtonElement>(".cmp button.choose")!.click();
    await until("the preview is drawn", () => root.querySelector(".vdp.chs") !== null);
    expect(text(".vdp.chs > b")).toEqual(["Choose variation A of Lantern"]);
    expect(text(".vdp.chs .does")).toEqual(["It becomes the main line of Lantern at once. Nothing is merged."]);
    expect(text(".vdp.chs .notin")).toEqual(["2 landings of the main line are not in it."]);
    expect(text(".vdp.chs .aside")).toEqual(["Set aside, and kept: the earlier main line, variation A of FEA-9 and variation B of FEA-9."]);
    expect(text(".vdp.chs .offdev")).toEqual(["Comes off DEV: variation A of FEA-9."]);
    expect(text(".vdp.chs .ondev")).toEqual(["Lantern's DEV shows the main line as it was, until agents deploy this one."]);
    root.querySelector<HTMLButtonElement>(".vdp.chs .dochoose")!.click();
    await until("it is read again", () => again === 1);
    expect(posts(calls).at(-1)).toEqual({ product: "lantern", variation: 2 });
    expect(text(".vsay")).toEqual(["You chose variation A. It is the main line of Lantern now. Set aside, and kept: the earlier main line, variation A of FEA-9 and variation B of FEA-9. Taken off DEV: variation A of FEA-9. Undo"]);
  });

  it("the other words for DEV: it keeps its own, or there is none", async () => {
    for (const [dev, words] of [
      ["keeps_its_dev", "It is on DEV now and keeps its DEV, which becomes Lantern's own."],
      ["no_dev", "It is not on DEV, and choosing it puts nothing there."],
    ] as const) {
      kernelOf({ "POST /api/main": () => mainPreview(A(), { level: "product", at_once: true, landings_not_in_it: 1, dev }) });
      window.history.replaceState(null, "", "/p/lantern/variations");
      render(<page.View data={productCompare()} route={parse("/p/lantern/variations", "")} again={() => {}} />, root);
      root.querySelector<HTMLButtonElement>(".cmp button.choose")!.click();
      await until("the preview is drawn", () => root.querySelector(".vdp.chs") !== null);
      expect(text(".vdp.chs .ondev")).toEqual([words]);
      expect(text(".vdp.chs .notin")).toEqual(["1 landing of the main line is not in it."]);
      expect(text(".vdp.chs .aside")).toEqual(["No other line is set aside by it."]);
      render(null, root);
    }
  });

  it("the base column of a chosen Product line reads 'The main line' with Undo", () => {
    const data = productCompare();
    data.compare.columns[0]!.can_undo = true;
    window.history.replaceState(null, "", "/p/lantern/variations");
    render(<page.View data={data} route={parse("/p/lantern/variations", "")} again={() => {}} />, root);
    expect(text('.cmp tr[data-row="Choose"] td')[1]).toBe("The main lineUndo");
  });
});

describe("under the switch, on the thing's own page", () => {
  function onPage(line: LineRow): void {
    window.history.replaceState(null, "", FEA9_PAGE + "?v=" + line.n);
    const inView = { ...line, in_view: true };
    render(<Variations frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA9_CRUMB], { line: line.n, in_view: inView })} lines={[feaBase({ in_view: false }), inView]} of="FEA-9" again={() => again++} />, root);
  }

  it("'Choose this one' shows the same preview first, and the same words after", async () => {
    const chosen: MainChosen = { change: 160, line: feaA({ chosen: CHOSEN }), level: "feature", at_once: false, set_aside: [], came_off_dev: [B_NAMED], task: { id: "TSK-31", href: "/p/lantern/t/TSK-31" } };
    const calls = kernelOf({ "POST /api/main": (call) => (call.body!.preview === true ? mainPreview(feaA(), { comes_off_dev: [B_NAMED] }) : chosen) });
    onPage(feaA());
    expect(text(".vin .chh")).toEqual(["Choose this one"]);
    root.querySelector<HTMLButtonElement>(".vin button.choose")!.click();
    await until("the preview is drawn", () => root.querySelector(".vin .vdp.chs") !== null);
    expect(posts(calls)).toEqual([{ product: "lantern", variation: 4, preview: true }]);
    expect(text(".vdp.chs .offdev")).toEqual(["Comes off DEV: variation B of FEA-9."]);
    root.querySelector<HTMLButtonElement>(".vdp.chs .dochoose")!.click();
    await until("it is read again", () => again === 1);
    expect(text(".vsay")).toEqual(["You chose variation A of FEA-9. Chosen, not yet landed. Agents join it with what the line did since, about one loop, and the result comes to you to confirm. The landing is TSK-31. Taken off DEV: variation B of FEA-9. Undo"]);
  });

  it("a chosen one reads 'Chosen, not yet landed' with Undo, and is not offered again", () => {
    onPage(feaA({ chosen: CHOSEN }));
    expect(text(".vin .chh")).toEqual(["Chosen, not yet landed · TSK-31Undo"]);
    expect(root.querySelector(".vin button.choose")).toBeNull();
  });
});

describe("an offer of a DEV in a reply of Provost", () => {
  const acts = { takeBack: vi.fn(), press: vi.fn() };
  const offered = (input: Record<string, unknown>) => say(1, { replies: [reply(1, { text: "A small one is about $24 a month.", offers: [{ label: "Put A on DEV", command: "dev", input, spends: true }] })] });

  it("is in the list of what may be offered, in step with the kernel's", () => {
    expect(OFFERED).toEqual(["decide", "park", "resume", "pause", "give", "dev"]);
    expect(offerDoes({ label: "x", command: "dev", input: { product: "lantern", variation: 4 }, spends: true })).toBe("opens the prices; nothing is deployed until you press there");
  });

  it("is a button that goes to the variation's page with the confirm open, and posts nothing", async () => {
    acts.press.mockClear();
    const a = { ...feaA({ dev: devOf("not_on_dev") }), in_view: true };
    const calls = kernelOf({ "GET /api/place": () => ({ frame: frame([PRODUCTS, LANTERN, OUT2, REL2, FEA9_CRUMB], { line: 4, in_view: a }), stop: "feature", page: {} }) });
    window.history.replaceState(null, "", "/p/lantern");
    render(<Say say={offered({ product: "lantern", variation: 4 })} zone="UTC" inAsk={false} acts={acts} />, root);
    expect(text(".offer button")).toEqual(["Put A on DEV"]);
    expect(text(".offer span")).toEqual(["yours alone · it opens the prices; nothing is deployed until you press there"]);
    root.querySelector<HTMLButtonElement>(".offer button")!.click();
    await until("he is at the confirm", () => current().put === 4);
    expect(current().address).toBe("/p/lantern/f/FEA-9?v=4&put=4");
    expect(calls.map((c) => c.method + " " + c.path)).toEqual(["GET /api/place"]);
    expect(Object.fromEntries(calls[0]!.query)).toEqual({ product: "lantern", line: "4" });
    expect(acts.press).not.toHaveBeenCalled();
    expect(root.querySelector(".placed")).toBeNull();
  });

  it("opens only a deletion review on the specified line, with the record ID in the label", () => {
    acts.press.mockClear();
    const row = say(1, { replies: [reply(1, { offers: [{ label: "Continue", command: "delete",
      input: { product: "lantern", thing: "REL-2", line: 4, preview: true }, spends: false }] })] });
    render(<Say say={row} zone="UTC" inAsk={false} acts={acts} />, root);
    expect(text(".offer a")).toEqual(["Delete REL-2…"]);
    expect(root.querySelector(".offer a")?.getAttribute("href")).toBe("/p/lantern/configure?v=4&tab=releases&record=REL-2&review=delete");
    expect(root.querySelector(".offer button")).toBeNull();
    expect(acts.press).not.toHaveBeenCalled();
  });

  it("an offer of a command that is not offered is not drawn as a button", () => {
    const row = say(1, { replies: [reply(1, { offers: [{ label: "Delete it", command: "delete", input: { product: "lantern", name: "Lantern" }, spends: false }, { label: "Choose A", command: "main", input: { product: "lantern", variation: 4 }, spends: false }] })] });
    render(<Say say={row} zone="UTC" inAsk={false} acts={acts} />, root);
    expect(root.querySelector(".offer")).toBeNull();
  });
});
