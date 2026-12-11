// The halts that end more than one run (everything under the thing in view, everything of every Product), a
// cost that is not known said as that, and a long stream drawn by its newest rows with a result joined to its command.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as featurePage } from "../src/pages/Feature";
import { page as outcomePage } from "../src/pages/Outcome";
import { page as productsPage } from "../src/pages/Products";
import { page as releasePage } from "../src/pages/Release";
import { page as taskPage } from "../src/pages/Task";
import { RAN_SHOWN, Ran, ranRows } from "../src/parts/detail";
import { costWords } from "../src/parts/runs";
import { parse } from "../src/router";
import { taking } from "./figures_made_up";
import { banner, glance, productsRow } from "./frame_made_up";
import { featurePlace, outcomePlace, releasePlace, taskPlace } from "./pages_made_up";
import { ended, event, run } from "./runs_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const HALTED = { status: 200, body: { halted: ["RUN-7"], terminals: [], held: false, devs_left_up: 0 } };

describe("Halt what runs here", () => {
  it("is not on a Feature or a Task, nor in the Menu there: a Feature's agent works inside the line's session, which Pause stops", () => {
    const at = { again: () => {}, close: () => {} };
    const working = featurePlace({ runs: [run(7, { kind: "coordinating", task: null })] });
    render(<featurePage.View data={working} route={parse("/p/lantern/f/FEA-8", "")} again={() => {}} />, root);
    expect(root.querySelector("button.haltmany")).toBeNull();
    render(<div id="menu">{featurePage.menu?.(working, parse("/p/lantern/f/FEA-8", ""), at)}</div>, root);
    expect(root.querySelector("button.haltmany")).toBeNull();
    render(null, root);
    render(<taskPage.View data={taskPlace()} route={parse("/p/lantern/t/TSK-6", "")} again={() => {}} />, root);
    expect(root.querySelector("button.haltmany")).toBeNull();
    render(<div id="menu">{taskPage.menu?.(taskPlace(), parse("/p/lantern/t/TSK-6", ""), at)}</div>, root);
    expect(root.querySelector("button.haltmany")).toBeNull();
  });

  it("is in the Menu of an Outcome and of a Release while anything of the Product runs, and posts halt under the thing", async () => {
    const k = taking(() => HALTED);
    vi.stubGlobal("fetch", k.fetch);
    for (const [def, data, route, id] of [
      [outcomePage, outcomePlace(), parse("/p/lantern/o/OUT-2", ""), "OUT-2"],
      [releasePage, releasePlace(), parse("/p/lantern/r/REL-2", ""), "REL-2"],
    ] as const) {
      const again = vi.fn();
      const close = vi.fn();
      const menu = def.menu as (data: unknown, route: unknown, at: unknown) => never;
      render(<div id="menu">{menu(data, route, { again, close })}</div>, root);
      expect(root.querySelector("button.haltmany")).toBeNull();
      const going = { ...data, frame: { ...data.frame, banner: banner({ product: { ...banner().product, running: 1 } }) } };
      render(<div id="menu">{menu(going, route, { again, close })}</div>, root);
      expect(root.querySelector("#menu button.haltmany")?.textContent).toBe("Halt what runs here");
      root.querySelector<HTMLButtonElement>("#menu button.haltmany")!.click();
      await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(1));
      expect(close).toHaveBeenCalledTimes(1);
      expect(k.calls[k.calls.length - 1]!.body).toEqual({ product: "lantern", under: id });
      render(null, root);
    }
  });
});

describe("Halt everything", () => {
  it("is in the Menu at the glance while any Product has a run at work, not on the page, and posts halt with nothing named", async () => {
    const k = taking(() => HALTED);
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    const close = vi.fn();
    const here = (data: ReturnType<typeof glance>) => render(<div id="menu">{productsPage.menu?.(data, parse("/", ""), { again, close })}</div>, root);
    here(glance([productsRow({ running: 0 })], 0, 0));
    expect(root.querySelector("button.haltmany")).toBeNull();
    render(null, root);
    const going = glance([productsRow({ running: 2 })], 0, 2);
    render(<productsPage.View data={going} route={parse("/", "")} again={again} />, root);
    expect(root.querySelector("button.haltmany, p.everything")).toBeNull();
    here(going);
    expect(root.querySelector("#menu button.haltmany")?.textContent).toBe("Halt everything");
    root.querySelector<HTMLButtonElement>("#menu button.haltmany")!.click();
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(1));
    expect(close).toHaveBeenCalledTimes(1);
    expect([k.calls[0]!.url, k.calls[0]!.body]).toEqual(["/api/halt", {}]);
  });
});

describe("a run's cost", () => {
  it("is what the agent tool said it cost and nothing put in its place: one cut off with no figure has none counted", () => {
    expect(costWords(ended(5, "finished", { cost_cents: 42, cost_counted: true }))).toBe("$0.42");
    expect(costWords(ended(5, "halted", { cost_cents: null }))).toBe("no cost counted");
  });
});

describe("what it ran", () => {
  it("joins a result to the command before it, on one row with the result's seconds and whether it passed", () => {
    const events = [
      event(1, { kind: "command", tool: "Bash", text: "cargo test", seconds: null, ok: null }),
      event(2, { kind: "result", tool: "Bash", text: "", seconds: 14, ok: false }),
      event(3, { kind: "says", tool: null, text: "It failed.", seconds: null, ok: null }),
      event(4, { kind: "result", tool: null, text: "a result with no command before it", seconds: null, ok: null }),
    ];
    expect(ranRows(events).map((row) => [row.event.seq, row.result?.seq ?? null])).toEqual([[1, 2], [3, null], [4, null]]);
    render(<Ran events={events} zone="UTC" />, root);
    const first = root.querySelector("table.evts tr")!;
    expect([first.querySelector("td.k")?.textContent, first.querySelector("td.s")?.textContent, first.querySelector("td.r")?.textContent]).toEqual(["Bash", "14 s", "failed"]);
    // Times are to the second, so order and length can be read.
    expect(first.querySelector("td.t")?.textContent).toMatch(/^\d\d:\d\d:\d\d$/);
  });

  it("draws the newest rows of a long stream, and more of what is held at each press", () => {
    const events = Array.from({ length: RAN_SHOWN * 2 + 10 }, (_, i) => event(i + 1, { kind: "says", tool: null }));
    render(<Ran events={events} zone="UTC" />, root);
    expect(root.querySelectorAll("table.evts tr").length).toBe(RAN_SHOWN);
    expect(root.querySelector("table.evts tr:last-child pre")?.textContent).toBe("step " + events.length);
    expect(root.querySelector("p.earlier")?.textContent).toContain(RAN_SHOWN + 10 + " earlier rows are not drawn.");
    root.querySelector<HTMLButtonElement>("button.earlier")!.click();
    return vi.waitFor(() => expect(root.querySelectorAll("table.evts tr").length).toBe(RAN_SHOWN * 2));
  });
});
