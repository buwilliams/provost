// Broad stops require a dedicated confirmation screen. Record actions never stop other work.
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as emergency } from "../src/pages/EmergencyStop";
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

const HALTED = { status: 200, body: { halted: ["RUN-7"], terminals: ["RUN-11"], held: true, devs_left_up: 2 } };

describe("Record controls", () => {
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

  it("has no direct stop on active Outcomes, Releases or Features", () => {
    for (const [def, data, route] of [
      [outcomePage, outcomePlace(), parse("/p/lantern/o/OUT-2", "")],
      [releasePage, releasePlace(), parse("/p/lantern/r/REL-2", "")],
      [featurePage, featurePlace(), parse("/p/lantern/f/FEA-8", "")],
    ] as const) {
      const menu = def.menu as (data: unknown, route: unknown, at: unknown) => never;
      const going = { ...data, frame: { ...data.frame, banner: banner({ product: { ...banner().product, running: 1 } }) } };
      render(<div id="menu">{menu(going, route, { again: vi.fn(), close: vi.fn() })}</div>, root);
      expect(root.querySelector("#menu")?.textContent).not.toMatch(/halt|stop/i);
      render(null, root);
    }
  });
});

describe("Emergency stop", () => {
  it.each([0, 2])("is a separate confirmation page with %i running", async (running) => {
    const k = taking(() => HALTED);
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    const data = glance([productsRow({ running })], 0, running);
    render(<productsPage.View data={data} route={parse("/", "")} again={again} />, root);
    expect(root.querySelector(".stopAll")).toBeNull();
    const route = parse("/emergency-stop", "");
    expect(route.name).toBe("emergency-stop");
    render(<emergency.View data={data} route={route} again={again} />, root);
    expect(root.querySelector(".emergency a")?.textContent).toBe("Cancel");
    expect(root.querySelector(".emergency a")?.getAttribute("href")).toBe("/");
    for (const term of ["coding sessions", "idle", "Resume each Product", "Overview", "DEV stays up"]) {
      expect(root.textContent).toContain(term);
    }
    expect(k.calls).toHaveLength(0);
    root.querySelector<HTMLButtonElement>("button.stopAll")!.click();
    await vi.waitFor(() => expect(root.querySelector(".emergency [role=status]")?.textContent).toContain("All Products are paused"));
    expect(k.calls).toHaveLength(1);
    expect([k.calls[0]!.url, k.calls[0]!.body]).toEqual(["/api/halt", {}]);
    expect(root.textContent).toContain("1 Run and closed 1 coding session");
    expect(root.textContent).toContain("2 DEV environments");
    expect(root.querySelector("button.stopAll")).toBeNull();
    expect(root.querySelector(".emergency a")?.textContent).toBe("Back to Products");
  });

  it("does not claim success on a partial failure", async () => {
    const k = taking(() => ({ status: 409, body: { error: { code: "read_only", message: "One Product was read-only.", detail: {} } } }));
    vi.stubGlobal("fetch", k.fetch);
    render(<emergency.View data={glance([productsRow()], 0)} route={parse("/emergency-stop", "")} again={() => {}} />, root);
    root.querySelector<HTMLButtonElement>("button.stopAll")!.click();
    await vi.waitFor(() => expect(root.querySelector(".emergency [role=alert]")?.textContent).toContain("read-only"));
    expect(root.querySelector(".emergency [role=status]")).toBeNull();
    expect(root.querySelector<HTMLButtonElement>("button.stopAll")!.disabled).toBe(false);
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
