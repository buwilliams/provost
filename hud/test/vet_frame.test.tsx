// What the frame and the pages of the rail say of changes and of DEV: "Changed here" in the Menu at each stop,
// the Menu's "Change details" for the whole Product, and "Show on DEV" in the Menu, only where the line has a DEV.

import { LANTERN_THING, NOT_ON_DEV, variation } from "./lines_made_up";
import { render } from "preact";
import type { ComponentChildren } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Menu } from "../src/frame/Menu";
import type { PageDef } from "../src/frame/page";
import { Rail } from "../src/frame/Rail";
import { page as featurePage } from "../src/pages/Feature";
import { page as productPage } from "../src/pages/Product";
import { page as taskPage } from "../src/pages/Task";
import { SeeOnDev, tabs } from "../src/parts/changes";
import { HereLinks } from "../src/parts/head";
import { parse } from "../src/router";
import { FEA8, LANTERN, OUT2, PRODUCTS, REL2, TSK6, frame } from "./frame_made_up";
import { featurePlace, productPlace, taskPlace } from "./pages_made_up";
import { kernelOf, until } from "./speak_made_up";
import { BEHIND, NO_DEV } from "./vet_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());

/** A page's own entries of the Menu, drawn the way the frame draws them: inside `#menu`. */
const menu = <T,>(def: PageDef<T>, data: T, path: string, search = "") => render(<div id="menu">{def.menu?.(data, parse(path, search), { again: () => {}, close: () => {} }) as ComponentChildren}</div>, root);

describe("'Changed here' at a stop of the rail", () => {
  it("counts what changed at this place and below it, with what he has not seen, and links to it", () => {
    const at = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { changed: { total: 3, not_seen: 1, href: "/p/lantern/changed?thing=FEA-8" } });
    render(<HereLinks frame={at} needs={0} thing="FEA-8" close={() => {}} />, root);
    expect(text("a.changed-here")).toEqual(["Changed here · 3, 1 not seen"]);
    expect(root.querySelector("a.changed-here")?.getAttribute("href")).toBe("/p/lantern/changed?thing=FEA-8");
  });

  it("says only the count when all is seen, and is not drawn when nothing changed", () => {
    render(<HereLinks frame={frame([PRODUCTS, LANTERN], { changed: { total: 2, not_seen: 0, href: "/p/lantern/changed" } })} needs={0} thing={null} close={() => {}} />, root);
    expect(text("a.changed-here")).toEqual(["Changed here · 2"]);
    render(null, root);
    render(<HereLinks frame={frame([PRODUCTS, LANTERN], { changed: { total: 0, not_seen: 0, href: "/p/lantern/changed" } })} needs={0} thing={null} close={() => {}} />, root);
    expect(root.querySelector("a.changed-here")).toBeNull();
  });

  it("is in the Menu at the Product, a Feature and a Task, from the frame of each, and not on the page", () => {
    const changed = { total: 4, not_seen: 2, href: "/p/lantern/changed" };
    const product = productPlace();
    const atProduct = { ...product, frame: { ...product.frame, changed } };
    render(<productPage.View data={atProduct} route={parse("/p/lantern", "")} again={() => {}} />, root);
    expect(root.querySelector("a.changed-here")).toBeNull();
    render(null, root);
    menu(productPage, atProduct, "/p/lantern");
    expect(text("#menu a.changed-here")).toEqual(["Changed here · 4, 2 not seen"]);
    render(null, root);
    const feature = featurePlace();
    menu(featurePage, { ...feature, frame: { ...feature.frame, changed } }, "/p/lantern/f/FEA-8");
    expect(text("#menu a.changed-here")).toEqual(["Changed here · 4, 2 not seen"]);
    render(null, root);
    const task = taskPlace();
    menu(taskPage, { ...task, frame: { ...task.frame, changed } }, "/p/lantern/t/TSK-6");
    expect(text("#menu a.changed-here")).toEqual(["Changed here · 4, 2 not seen"]);
  });

  it("the Menu's 'What changed' is the whole Product's at every level, and is not there with no Product in view", () => {
    render(<Menu frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8, TSK6], { changed: { total: 1, not_seen: 0, href: "/p/lantern/changed?thing=TSK-6" } })} close={() => {}} />, root);
    const link = [...root.querySelectorAll("#menu a")].find((a) => a.querySelector("b")?.textContent === "Change details");
    expect(link?.getAttribute("href")).toBe("/p/lantern/changed");
    render(null, root);
    render(<Menu frame={frame([PRODUCTS])} close={() => {}} />, root);
    expect(text("#menu b")).not.toContain("Change details");
    expect(root.textContent).not.toContain("Open a Product first.");
  });
});

describe("'Show on DEV'", () => {
  it("is absent from the Menu at the Product, a Feature and a Task when the line has no DEV", () => {
    const product = productPlace();
    menu(productPage, { ...product, frame: { ...product.frame, dev: NO_DEV } }, "/p/lantern");
    expect(root.querySelector("button.seedev")).toBeNull();
    render(null, root);
    menu(featurePage, featurePlace(), "/p/lantern/f/FEA-8");
    expect(root.querySelector("button.seedev")).toBeNull();
    render(null, root);
    const task = taskPlace();
    menu(taskPage, { ...task, frame: { ...task.frame, dev: { ...BEHIND, address: null, state: "no_dev" } } }, "/p/lantern/t/TSK-6");
    expect(root.querySelector("button.seedev")).toBeNull();
  });

  it("is in the Menu at each of the three when the line has a DEV address, and on none of the pages", () => {
    const product = productPlace();
    const atProduct = { ...product, frame: { ...product.frame, dev: BEHIND } };
    render(<productPage.View data={atProduct} route={parse("/p/lantern", "")} again={() => {}} />, root);
    expect(root.querySelector(".overview button.seedev")).not.toBeNull();
    render(null, root);
    menu(productPage, atProduct, "/p/lantern");
    expect(text("#menu button.seedev")).toEqual(["Show on DEV"]);
    render(null, root);
    const feature = featurePlace();
    const atFeature = { ...feature, frame: { ...feature.frame, dev: BEHIND } };
    render(<featurePage.View data={atFeature} route={parse("/p/lantern/f/FEA-8", "")} again={() => {}} />, root);
    expect(root.querySelector("button.seedev")).toBeNull();
    render(null, root);
    menu(featurePage, atFeature, "/p/lantern/f/FEA-8");
    expect(text("#menu button.seedev")).toEqual(["Show on DEV"]);
    render(null, root);
    const task = taskPlace();
    const atTask = { ...task, frame: { ...task.frame, dev: BEHIND } };
    render(<taskPage.View data={atTask} route={parse("/p/lantern/t/TSK-6", "")} again={() => {}} />, root);
    expect(root.querySelector("button.seedev")).toBeNull();
    render(null, root);
    menu(taskPage, atTask, "/p/lantern/t/TSK-6");
    expect(text("#menu button.seedev")).toEqual(["Show on DEV"]);
  });

  it("tells the Menu it went through once the tab is on its way, and not on a refusal", async () => {
    const tab = { go: vi.fn(), close: vi.fn() };
    vi.spyOn(tabs, "open").mockImplementation(() => tab);
    let refuse = false;
    kernelOf({
      "POST /api/window/open": () => (refuse ? { status: 400, body: { error: { code: "invalid", message: "No DEV address is registered for this line.", detail: { field: "product" } } } } : { address: "http://dev.test:8792/#provost=abc123", expires_ms: 0 }),
    });
    const done = vi.fn();
    render(<SeeOnDev product="lantern" line={null} dev={BEHIND} quiet done={done} />, root);
    root.querySelector<HTMLButtonElement>("button.seedev")!.click();
    await until("the tab is sent on", () => tab.go.mock.calls.length === 1);
    await until("the Menu is told", () => done.mock.calls.length === 1);
    refuse = true;
    root.querySelector<HTMLButtonElement>("button.seedev")!.click();
    await until("the refusal is shown", () => root.querySelector(".seedev-no") !== null);
    expect(done).toHaveBeenCalledTimes(1);
  });

  it("opens a blank tab at once, asks the kernel for the window's address, and sends the tab there", async () => {
    const order: string[] = [];
    const tab = { go: vi.fn((address: string) => void order.push("go " + address)), close: vi.fn() };
    vi.spyOn(tabs, "open").mockImplementation(() => {
      order.push("tab");
      return tab;
    });
    const calls = kernelOf({
      "POST /api/window/open": () => {
        order.push("asked");
        return { address: "http://dev.test:8792/#provost=abc123", expires_ms: 0 };
      },
    });
    render(<SeeOnDev product="lantern" line={2} dev={BEHIND} />, root);
    root.querySelector<HTMLButtonElement>("button.seedev")!.click();
    await until("the tab is sent on", () => tab.go.mock.calls.length === 1);
    expect(order).toEqual(["tab", "asked", "go http://dev.test:8792/#provost=abc123"]);
    expect(calls[0]!.body).toEqual({ product: "lantern", line: 2 });
    expect(calls[0]!.key).not.toBeNull();
    expect(tab.close).not.toHaveBeenCalled();
  });

  it("the rail's 'Screen on DEV' stop opens it too where the line has a DEV, and so does Zoom in from a Task", async () => {
    const tab = { go: vi.fn(), close: vi.fn() };
    vi.spyOn(tabs, "open").mockImplementation(() => tab);
    const calls = kernelOf({ "POST /api/window/open": () => ({ address: "http://dev.test:8792/#provost=abc123", expires_ms: 0 }) });
    const atTask = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8, TSK6], { dev: BEHIND, line: 2, in_view: variation(2, "A", LANTERN_THING, "Try the list as a week planner.", { in_view: true, dev: { ...NOT_ON_DEV, state: "on_dev", address: "http://dev.test:8795" } }) });
    render(<Rail frame={atTask} out="/p/lantern/f/FEA-8" into={null} />, root);
    const stop = root.querySelector<HTMLButtonElement>("#stops li:last-child button.s")!;
    expect(stop.textContent).toBe("Screen on DEVopen it");
    stop.click();
    await until("the tab is sent on", () => tab.go.mock.calls.length === 1);
    expect(calls[0]!.body).toEqual({ product: "lantern", line: 2 });
    root.querySelector<HTMLButtonElement>("button#zin")!.click();
    await until("Zoom in opens it too", () => tab.go.mock.calls.length === 2);
    // Above a Task, Zoom in goes where it is handed; with no DEV address the stop is no control, and says why.
    render(null, root);
    render(<Rail frame={frame([PRODUCTS, LANTERN], { dev: NO_DEV })} out="/" into="/p/lantern/o/OUT-2" />, root);
    expect(root.querySelector("#stops button")).toBeNull();
    expect(root.querySelector("#stops li:last-child span.s")?.getAttribute("title")).toBe("Set a DEV address in Settings under Standing instructions.");
    expect(root.querySelector("a#zin")?.getAttribute("href")).toBe("/p/lantern/o/OUT-2");
  });

  it("closes the tab and shows the kernel's words when it refuses", async () => {
    const tab = { go: vi.fn(), close: vi.fn() };
    vi.spyOn(tabs, "open").mockReturnValue(tab);
    kernelOf({ "POST /api/window/open": () => ({ status: 400, body: { error: { code: "invalid", message: "No DEV address is registered for this line.", detail: { field: "product" } } } }) });
    render(<SeeOnDev product="lantern" line={null} dev={BEHIND} />, root);
    root.querySelector<HTMLButtonElement>("button.seedev")!.click();
    await until("the refusal is shown", () => root.querySelector(".seedev-no") !== null);
    expect(text(".seedev-no")).toEqual(["No DEV address is registered for this line."]);
    expect(tab.close).toHaveBeenCalledTimes(1);
    expect(tab.go).not.toHaveBeenCalled();
  });

  it("asks nothing of the kernel when the browser opens no tab, and says so", async () => {
    vi.spyOn(tabs, "open").mockReturnValue(null);
    const calls = kernelOf({});
    render(<SeeOnDev product="lantern" line={null} dev={BEHIND} />, root);
    root.querySelector<HTMLButtonElement>("button.seedev")!.click();
    await until("it says so", () => root.querySelector(".seedev-no") !== null);
    expect(calls).toEqual([]);
  });
});
