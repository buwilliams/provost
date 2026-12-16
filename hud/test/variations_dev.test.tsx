// A variation's DEV controls and confirmations belong to its own row in the Variations table.
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LineRow } from "../src/api";
import { page } from "../src/pages/Variations";
import { tabs } from "../src/parts/changes";
import { current, parse } from "../src/router";
import { variationRow } from "./draw_support";
import { MAIN_DEV } from "./lines_made_up";
import { kernelOf, until } from "./speak_made_up";
import type { Called } from "./speak_made_up";
import { FEA9_COMPARE, NOTE, column, devOf, devPreview, feaA, feaB, feaBase, featureCompare, featureStanding } from "./variations_made_up";

let root: HTMLElement;
beforeEach(() => {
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
const posts = (calls: Called[]) => calls.filter((c) => c.method === "POST").map((c) => c.body);

let again = 0;
const dev = (n: number) => variationRow(root, n).querySelector<HTMLElement>('td[data-name="On DEV"]')!;
function draw(line: LineRow, address = FEA9_COMPARE): void {
  window.history.replaceState(null, "", address);
  again = 0;
  const active = current().line === line.n;
  const base = feaBase({ in_view: !active });
  const row = { ...line, in_view: active };
  const data = featureCompare([column(base, featureStanding()), column(row, featureStanding())], {
    line: active ? row.n : base.n, in_view: active ? row : base,
  });
  render(<page.View data={data} route={current()} again={() => again++} />, root);
}

describe("the On DEV column", () => {
  const states: [string, LineRow, string[], string[]][] = [
    ["not on DEV", feaB(), ["Not on DEV Put it on DEV…"], []],
    ["putting", feaB({ dev: devOf("putting") }), ["Agents are putting it on DEV, at your word"], ["Small, sample data, about $24.00 a month ~", "you pressed 03-20 13:05", "Agents deploy it by Lantern's own steps; it reads on DEV when its address answers.", "Stop it"]],
    ["on DEV", feaA(), ["Show on DEV"], ["about $24.00 a month ~", "Take it off DEV"]],
    ["behind", feaA({ dev: devOf("behind", { form: null, month_cents: null, hour_cents: null }) }), ["Show on DEV"], ["price not known", "DEV behind its own work", "Take it off DEV"]],
    ["stopping", feaA({ dev: devOf("stopping") }), ["Stopping since 13:05"], ["still counted until its address no longer answers", "about $24.00 a month ~"]],
  ];
  for (const [name, line, head, more] of states) {
    it(name, () => {
      draw(line);
      const cell = dev(line.n);
      expect(clean(cell.querySelector(".dvh")?.textContent)).toBe(head[0]);
      expect([...cell.querySelectorAll(".dvs > span")].map((e) => clean(e.textContent))).toEqual(more);
    });
  }

  it("the main line's own DEV has neither act: 'Show on DEV' or 'No DEV yet'", () => {
    draw(feaB());
    expect(clean(dev(1).textContent)).toBe("No DEV yet");
    render(null, root);
    const up = feaBase({ dev: { ...MAIN_DEV, state: "behind", address: "http://127.0.0.1:8792" } });
    window.history.replaceState(null, "", FEA9_COMPARE);
    render(<page.View data={featureCompare([column(up, featureStanding()), column(feaB(), featureStanding())])} route={parse("/p/lantern/variations", "?of=FEA-9")} again={() => {}} />, root);
    expect(clean(dev(1).textContent)).toBe("Show on DEVDEV behind its own work");
    expect(dev(1).querySelector(".takeoff, .stop, a.put")).toBeNull();
  });

  it("'Put it on DEV…' is a link that sets put in the address, keeping the rest", () => {
    draw(feaB(), FEA9_COMPARE + "&v=5");
    expect(dev(5).querySelector("a.put")?.getAttribute("href")).toBe(FEA9_COMPARE + "&v=5&put=5");
    render(null, root);
    draw(feaB());
    expect(dev(5).querySelector("a.put")?.getAttribute("href")).toBe("/p/lantern/variations?of=FEA-9&put=5");
  });

  it("'Show on DEV' asks for the window on that line's DEV", async () => {
    const went: string[] = [];
    vi.spyOn(tabs, "open").mockReturnValue({ go: (address) => went.push(address), close: () => {} });
    const calls = kernelOf({ "POST /api/window/open": () => ({ address: "http://127.0.0.1:8797/#provost=one", expires_ms: 1 }) });
    draw(feaA());
    dev(4).querySelector<HTMLButtonElement>(".seedev")!.click();
    await until("the tab is sent there", () => went.length === 1);
    expect(posts(calls)).toEqual([{ product: "lantern", line: 4 }]);
    expect(went).toEqual(["http://127.0.0.1:8797/#provost=one"]);
  });

  it("'Stop it' posts off, says it is kept and that nothing more is spent", async () => {
    const calls = kernelOf({ "POST /api/dev": () => ({ change: 151, line: feaB() }) });
    draw(feaB({ dev: devOf("putting") }));
    dev(5).querySelector<HTMLButtonElement>(".stop")!.click();
    await until("it is read again", () => again === 1);
    expect(posts(calls)).toEqual([{ product: "lantern", variation: 5, off: true }]);
    expect(text(".vsay")).toEqual(["You stopped it: variation B of FEA-9 is not on DEV. Its work and its data are kept; nothing more is spent on its DEV."]);
  });

  it("'Take it off DEV' posts off, and one line says what is kept and what it stops costing", async () => {
    const calls = kernelOf({ "POST /api/dev": () => ({ change: 152, line: feaA({ dev: devOf("stopping") }) }) });
    draw(feaA());
    dev(4).querySelector<HTMLButtonElement>(".takeoff")!.click();
    await until("it is read again", () => again === 1);
    expect(posts(calls)).toEqual([{ product: "lantern", variation: 4, off: true }]);
    expect(text(".vsay")).toEqual(["Variation A of FEA-9 is coming off DEV. Its work and its data are kept; it stops costing about $24.00 a month ~."]);
  });

  it("shows the kernel's refusal of a stop in its plain words", async () => {
    kernelOf({ "POST /api/dev": () => ({ status: 400, body: { error: { code: "invalid", message: "It is not on DEV.", detail: { field: "variation", reason: "not_on_dev" } } } }) });
    draw(feaA());
    dev(4).querySelector<HTMLButtonElement>(".takeoff")!.click();
    await until("the refusal is shown", () => root.querySelector(".dvp .err") !== null);
    expect(text(".dvp .err")).toEqual(["It is not on DEV."]);
    expect(again).toBe(0);
  });
});

describe("the confirm, open in place while put is in the address", () => {
  const PUT = FEA9_COMPARE + "&put=5";

  for (const [where, closed] of [["from the main line", FEA9_COMPARE], ["from B", FEA9_COMPARE + "&v=5"]] as const) {
    const address = closed + "&put=5";

    it(where + ": asks the kernel first, and draws each size with its prices marked ~, the room and where it is spent", async () => {
      const calls = kernelOf({ "POST /api/dev": () => devPreview(feaB()) });
      draw(feaB(), address);
      await until("the sizes are drawn", () => dev(5).querySelectorAll(".vdp.put label").length === 2);
      expect(posts(calls)).toEqual([{ product: "lantern", variation: 5, preview: true }]);
      expect(calls[0]!.key).toMatch(/^[0-9a-f-]{36}$/);
      expect(text(".vdp.put > b")).toEqual(["Put variation B of FEA-9 on DEV"]);
      expect(text(".vdp.put label .n")).toEqual(["like the main DEV", "small, sample data"]);
      expect(text(".vdp.put label .price")).toEqual(["about $60.00 a month ~ · about $0.09 an hour ~", "about $24.00 a month ~ · about $0.04 an hour ~"]);
      expect(text(".vdp.put label .about")).toEqual([
        "The whole product with a copy of your own data. · leaves out: nothing · price from: made up for the test, as of 03-20",
        "The smallest size, with sample data. · leaves out: your own data · price from: made up for the test, as of 03-20",
      ]);
      expect(text(".vdp.put .note")).toEqual([NOTE]);
      expect(text(".vdp.put .room")).toEqual(["$620.50 left under REL-2's budget of $1,000.00. The last loop cost $23.10."]);
      expect(text(".vdp.put .caps")).toEqual(["What it costs is spent against Lantern's budget, for as long as it is on DEV."]);
      expect(text(".vdp.put .bt")).toEqual(["Put it on DEVNot now"]);
      // No size is picked for him; and the link that opened it is not drawn twice.
      expect([...root.querySelectorAll<HTMLInputElement>(".vdp.put input")].map((i) => i.checked)).toEqual([false, false]);
      expect(root.querySelector(".dvp a.put")).toBeNull();
      // "Not now" is the address without put, so Back closes it too.
      expect(root.querySelector(".vdp.put a.notnow")!.getAttribute("href")).toBe(closed);
    });

    it(where + ": a press without a size is refused in the page; with one, exactly that is posted and the confirm closes", async () => {
      const calls = kernelOf({ "POST /api/dev": (call) => (call.body!.preview === true ? devPreview(feaB()) : { change: 153, line: feaB({ dev: devOf("putting") }) }) });
      draw(feaB(), address);
      await until("the sizes are drawn", () => dev(5).querySelectorAll(".vdp.put label").length === 2);
      root.querySelector<HTMLButtonElement>(".vdp.put .doput")!.click();
      await until("it is refused", () => root.querySelector(".vdp.put .err") !== null);
      expect(text(".vdp.put .err")).toEqual(["Pick a size first: none is picked for you."]);
      expect(calls.length).toBe(1);
      root.querySelectorAll<HTMLInputElement>(".vdp.put input")[1]!.click();
      await until("it is picked", () => root.querySelectorAll<HTMLInputElement>(".vdp.put input")[1]!.checked);
      root.querySelector<HTMLButtonElement>(".vdp.put .doput")!.click();
      await until("it is posted", () => calls.length === 2);
      expect(calls[1]!.body).toEqual({ product: "lantern", variation: 5, form: "small, sample data" });
      await until("the address has no put", () => current().put === null);
      expect(current().address).toBe(closed);
    });
  }

  it("with no sizes recorded: 'price not known', still his to press, and the press sends no form", async () => {
    const calls = kernelOf({ "POST /api/dev": (call) => (call.body!.preview === true ? devPreview(feaB(), { forms: [], room: { cap: null, enough: true }, last_loop_cents: null }) : { change: 154, line: feaB({ dev: devOf("putting", { form: null, month_cents: null, hour_cents: null }) }) }) });
    draw(feaB(), PUT);
    await until("it is drawn", () => root.querySelector(".vdp.put .doput") !== null);
    expect(text(".vdp.put .noprice")).toEqual(["Price not known: Lantern has no sizes recorded with a price. It is still yours to press."]);
    expect(text(".vdp.put .room")).toEqual(["No budget is set. No loop has been costed yet."]);
    root.querySelector<HTMLButtonElement>(".vdp.put .doput")!.click();
    await until("it is posted", () => calls.length === 2);
    expect(calls[1]!.body).toEqual({ product: "lantern", variation: 5 });
  });

  it("a refused preview shows the kernel's message and no button to put it there", async () => {
    kernelOf({ "POST /api/dev": () => devPreview(feaB(), { room: { cap: { release: "REL-2", cap_cents: 100000, room_cents: 0 }, enough: false }, refused: { reason: "no_room", message: "Nothing is left under the nearest budget: a DEV costs for as long as it is up. Raise the budget first." } }) });
    draw(feaB(), PUT);
    await until("it is drawn", () => root.querySelector(".vdp.put .err") !== null);
    expect(text(".vdp.put .err")).toEqual(["Nothing is left under the nearest budget: a DEV costs for as long as it is up. Raise the budget first."]);
    expect(root.querySelector(".vdp.put .doput")).toBeNull();
    expect(text(".vdp.put .bt")).toEqual(["Not now"]);
  });

  it("shows the kernel's refusal of the press in its plain words, and stays open", async () => {
    const calls = kernelOf({ "POST /api/dev": (call) => (call.body!.preview === true ? devPreview(feaB()) : { status: 400, body: { error: { code: "invalid", message: "Nothing is left under the nearest budget: a DEV costs for as long as it is up. Raise the budget first.", detail: { field: "form", reason: "no_room" } } } }) });
    draw(feaB(), PUT);
    await until("the sizes are drawn", () => dev(5).querySelectorAll(".vdp.put label").length === 2);
    root.querySelectorAll<HTMLInputElement>(".vdp.put input")[0]!.click();
    await until("it is picked", () => root.querySelectorAll<HTMLInputElement>(".vdp.put input")[0]!.checked);
    root.querySelector<HTMLButtonElement>(".vdp.put .doput")!.click();
    await until("the refusal is shown", () => root.querySelector(".vdp.put .err") !== null);
    expect(calls[1]!.body).toEqual({ product: "lantern", variation: 5, form: "like the main DEV" });
    expect(text(".vdp.put .err")).toEqual(["Nothing is left under the nearest budget: a DEV costs for as long as it is up. Raise the budget first."]);
    expect(current().put).toBe(5);
  });

  it("is not open for another line, and Back (the address without put) closes it", async () => {
    const calls = kernelOf({ "POST /api/dev": () => devPreview(feaB()) });
    draw(feaB(), FEA9_COMPARE + "&put=4");
    expect(root.querySelector(".vdp.put")).toBeNull();
    render(null, root);
    draw(feaB(), PUT);
    await until("it is open, and has asked", () => root.querySelector(".vdp.put") !== null && calls.length === 1);
    render(null, root);
    draw(feaB(), FEA9_COMPARE);
    expect(root.querySelector(".vdp.put")).toBeNull();
    expect(root.querySelector(".dvp a.put")).not.toBeNull();
    expect(calls.length).toBe(1);
  });
});
