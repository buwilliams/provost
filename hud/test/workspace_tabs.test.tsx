import { render } from "preact";
import { afterEach, describe, expect, it, vi } from "vitest";
import { PendingWork } from "../src/frame/PendingWork";
import { sessionHref } from "../src/frame/SessionDock";
import { specName } from "../src/frame/Specification";
import {
  activeTab,
  agentTab,
  closeTab,
  destination,
  initialLayout,
  moveTab,
  pageTab,
  showTab,
  tabTrail,
} from "../src/frame/workspaceTabs";
import { parse } from "../src/router";
import { glance, productsRow } from "./frame_made_up";
import { mainLine } from "./lines_made_up";
import { ask, featurePlace, kernel, needsRead } from "./pages_made_up";
import { until } from "./speak_made_up";

const root = document.createElement("div");
afterEach(() => {
  render(null, root);
  vi.unstubAllGlobals();
});

const link = (path: string) => {
  const url = new URL(path, "http://example.test");
  return parse(url.pathname, url.search);
};
const feature = "/p/lantern/f/FEA-8";
function tab(path: string, line = 1) {
  const frame = featurePlace().frame;
  return pageTab(
    { ...frame, line, in_view: mainLine(undefined, { n: line, main: line === 1, letter: line === 1 ? null : "Draft" }) },
    link(path),
    "",
  );
}

describe("Product workspace", () => {
  it("keeps the opening screen and collection menus out of the tab strip", () => {
    expect(activeTab(initialLayout())).toBeUndefined();
    expect(destination(link("/")).home).toBe(true);
    for (const kind of ["outcomes", "features", "releases"]) {
      expect(destination(link("/p/lantern?tab=" + kind)).menu).toBe(true);
    }
    expect(destination(link(feature)).bare).toBe(true);
    expect(destination(link("/p/lantern/t/TSK-2")).spec).toBe(true);
  });

  it("pins each document to a stable copy with one label and one tab per view", () => {
    const main = tab(feature + "?tab=spec");
    const copy = tab(feature + "?v=2&tab=spec", 2);
    const runs = tab(feature + "?tab=runs");
    expect(main.key).not.toEqual(copy.key);
    expect(main.href).toContain("v=1");
    expect(tabTrail(copy)).toContain("Draft");
    expect(tabTrail(copy, "")).not.toContain("Draft");
    expect(tabTrail(main, "Original")).toContain("Original");
    expect(main.label).toBe("FEA-8");
    expect(runs.label).toBe("FEA-8");
    expect(runs.key).not.toBe(main.key);
    expect(runs.key).toBe(tab(feature + "?v=1&tab=runs").key);
    expect(tab("/p/lantern/t/TSK-3?f=FEA-1").key).toBe(tab("/p/lantern/t/TSK-3?f=FEA-8").key);
    for (const page of ["/variations", "?tab=velocity", "?tab=pace"]) {
      expect(tab("/p/lantern" + page).key).toEqual(tab("/p/lantern" + page, 2).key);
    }
    expect(specName()).toBe("spec.md");
    expect(specName("TSK-3")).toBe("tasks/TSK-3/spec.md");
    expect(specName("FND-1")).toBe("tasks/FND-1/spec.md");
  });

  it("reorders and moves tabs without duplicates and gives the survivor focus", () => {
    const spec = tab(feature + "?tab=spec");
    const runs = tab(feature + "?tab=runs");
    let layout = showTab(showTab(showTab(initialLayout(), spec), runs), spec);
    expect(layout.groups[0]!.tabs).toEqual([spec, runs]);
    layout = moveTab(layout, 0, runs.key, 0, spec.key);
    expect(layout.groups[0]!.tabs).toEqual([runs, spec]);
    layout = showTab({ ...layout, axis: "below" }, spec, 1);
    layout = moveTab(layout, 0, spec.key, 1);
    expect(layout.groups.map(g => g.tabs)).toEqual([[runs], [spec]]);
    layout = closeTab(layout, 0, runs.key);
    expect(layout.focus).toBe(0);
    expect(activeTab(layout)).toEqual(spec);
    expect(closeTab(layout, 0, spec.key).groups[0]?.tabs).toHaveLength(0);
  });

  it("returns a contextual terminal to the same Product, copy and view", () => {
    const base = {
      id: "work",
      kind: "agent" as const,
      title: "Provost Agent",
      state: "idle" as const,
      live: true,
      updated_ms: 1,
    };
    const session = { ...base, product: "lantern", line: 3, view: "Velocity" };
    expect(sessionHref(session)).toBe("/p/lantern?v=3&tab=velocity");
    expect(sessionHref({ ...session, view: "ASK-3" })).toBe("/p/lantern/needs/ASK-3?v=3");
    expect(sessionHref({ ...base, view: "Agent profiles" })).toBe("/agents");
    const row = agentTab({ ...session, view: undefined, thing: "OUT-1" }, "Lantern", "Draft");
    expect(row.label).toBe("OUT-1");
    expect(tabTrail(row)).toContain("Lantern / Draft");
  });

  it("counts only pending decisions owned by each copy, with blockers first", async () => {
    const original = ask(1);
    const blocker = ask(2, { line: 2, holds: true });
    const data = glance(
      [
        productsRow({
          asks: [original],
          variation_needs: [
            { line: 1, main: true, letter: null, ids: ["ASK-1"], open: 1, holding: 0 },
            { line: 2, main: false, letter: "Draft", ids: ["ASK-2"], open: 1, holding: 1 },
          ],
        }),
      ],
      1,
    ).page;
    const stand = kernel(() => needsRead([original, blocker, ask(4, { line: 2, ran_on_default: true })]));
    vi.stubGlobal("fetch", stand.fetch);
    const draw = (open: boolean) => render(<PendingWork portfolio={data} open={open} toggle={() => {}} />, root);
    draw(false);
    expect(root.querySelector(".wsLabel b")?.textContent).toBe("2");
    expect(stand.asked).toEqual([]);
    draw(true);
    await until("blocked decision", () => !!root.querySelector('a[href*="ASK-2"]'));
    expect([...root.querySelectorAll("a")].map(node => node.getAttribute("href"))).toEqual([
      "/p/lantern/needs/ASK-2?v=2",
      "/p/lantern/needs/ASK-1?v=1",
    ]);
    expect(root.querySelector("a")?.textContent).toContain("Draft");
  });
});
