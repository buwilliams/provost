import { render } from "preact";
import { act } from "preact/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DetailsRail, railParent, railTitle } from "../src/frame/DetailsRail";
import { railHref, railView } from "../src/frame/detailLinks";
import { page as product } from "../src/pages/Product";
import { page as portfolio } from "../src/pages/Products";
import { page as feature } from "../src/pages/Feature";
import { parse } from "../src/router";
import { glance, productsRow } from "./frame_made_up";
import { mainLine, variation, LANTERN_THING } from "./lines_made_up";
import { featurePlace, productPlace } from "./pages_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  vi.stubGlobal("fetch", vi.fn());
});
afterEach(() => {
  render(null, root);
  root.remove();
  window.history.replaceState(null, "", "/");
  vi.unstubAllGlobals();
});

const links = (selector = "a") => Array.from(root.querySelectorAll(selector), node => node.getAttribute("href"));
function showProduct(query = "", data = productPlace()) {
  const route = parse("/p/lantern", query);
  const def = product.nav!(data, route)!;
  const props = { data, route, again: vi.fn() };
  act(() => render(<DetailsRail {...props} frame={data.frame} nav={{ def, route }}><product.View {...props} /></DetailsRail>, root));
}
function showHome(url: string) {
  window.history.replaceState(null, "", url);
  const data = glance([productsRow()], 0);
  const route = parse("/", window.location.search);
  const props = { data, route, again: vi.fn() };
  act(() => render(<DetailsRail {...props} frame={data.frame}><portfolio.View {...props} /></DetailsRail>, root));
}

describe("Workspace menus", () => {
  it("offers installation actions, the pending queue and deliberate onboarding", () => {
    showHome("/?rail=workspace");
    expect(links()).toEqual(expect.arrayContaining(["/#new", "/#bring", "/uploads", "/agents", "/machines", "/tokens", "/emergency-stop"]));
    expect(root.querySelector("form")?.getAttribute("action")).toBe("/signout");
    expect(root.querySelector('a[href="/emergency-stop"]')?.textContent).toBe("Shutdown");
    showHome("/?rail=decisions");
    expect(links()).toEqual(["/p/lantern?tab=needs"]);
    expect(root.querySelector("em")?.textContent).toBe("2");
    showHome("/#bring");
    expect(root.querySelector(".newp input")).toBeTruthy();
    expect(document.activeElement).toBe(root.querySelector(".newp input"));
    showHome("/");
    expect(root.querySelector(".newp")).toBeNull();
    showHome("/#plan");
    expect(root.querySelector<HTMLDetailsElement>("details.fine")?.open).toBe(true);
    expect(document.activeElement).toBe(root.querySelector("details.fine button"));
    showHome("/");
    expect(root.querySelector<HTMLDetailsElement>("details.fine")?.open).toBe(false);
    showHome("/#new");
    expect(root.querySelector(".newp")).toBeNull();
    expect(root.querySelector("button.new")?.textContent).toBe("Start with an idea");
    expect(document.activeElement).toBe(root.querySelector("button.new"));
    expect(fetch).not.toHaveBeenCalled();
  });
  it("keeps the selected variation when drilling down and navigating back", () => {
    expect(railHref("/p/lantern?v=3&tab=features#checks", "manage")).toBe("/p/lantern?v=3&rail=manage");
    const controls = parse("/p/lantern", "?v=3&rail=controls");
    expect(railParent(controls)).toBe("/p/lantern?v=3&rail=manage");
    expect(railTitle(controls)).toBe("Work controls");
    expect(railView(parse("/p/lantern", "?rail=workspace"))).toBeNull();
    expect(railView(parse("/p/lantern", "?rail=manage&tab=features"))).toBeNull();
    expect(railView(parse("/p/lantern", "?rail=constructor"))).toBeNull();
    expect(railParent(parse("/p/lantern", "?v=3&tab=pace"))).toBe("/p/lantern?v=3&rail=measures");
  });
  it("keeps Sources accessible without reserving space for a new Product hint", () => {
    showProduct("", productPlace({ outcomes: [], releases: [], features: [], source_count: 0 }));
    expect(root.querySelector('nav[aria-label="Product"] .detailNote')).toBeNull();
    expect(links()).toContain("/p/lantern?tab=sources");
  });
  it("uses Product facts and links, leaving the full summary behind Measures", () => {
    showProduct("?v=2");
    expect(root.querySelector(".scoreboard")).toBeNull();
    expect(root.querySelector(".attention em")?.textContent).toBe("2");
    expect(links()).toEqual(["needs", "outcomes", "releases", "features", "tasks", "sources"].map(key => "/p/lantern?v=2&tab=" + key)
      .concat("/p/lantern/history?v=2", "/p/lantern?v=2&tab=runs", "/p/lantern?v=2&rail=manage"));
    showProduct("?v=2&rail=measures");
    expect(links()).toContain("/p/lantern?v=2&rail=summary");
    showProduct("?v=2&rail=summary");
    expect(root.querySelector(".scoreboard")).toBeTruthy();
  });
  it("reuses Product controls and respects read-only records", () => {
    const data = productPlace({ control: { paused: true, inherited: null } });
    data.frame.sessions = true;
    showProduct("?rail=controls", data);
    expect(root.querySelector(".scopeControl button")?.textContent?.trim()).toBe("Start");
    const requests = vi.fn();
    window.addEventListener("provost:requests", requests, { once: true });
    root.querySelector<HTMLButtonElement>("button.detailRow")!.click();
    expect(requests).toHaveBeenCalledTimes(1);
    data.frame.banner!.record.read_only = true;
    showProduct("?rail=controls", data);
    expect(root.querySelector(".scopeControl button")).toBeNull();
    expect(fetch).not.toHaveBeenCalled();
  });
});

describe("Record drill-down", () => {
  it("keeps links, sort order, filters, variation switching and record actions accessible", () => {
    const data = productPlace({ lines: [mainLine(), variation(2, "A", LANTERN_THING, "A new approach")] });
    showProduct("?rail=manage", data);
    expect(links(".detailLines a")).toContain("/p/lantern?v=2&rail=manage");
    showProduct("?tab=features", data);
    expect(links(".detailLines a")).toContain("/p/lantern?v=2&tab=features");
    expect(links(".detailItemHead a")).toHaveLength(4);
    expect(root.querySelector(".detailItem dl")?.textContent).toContain("Paused");
    const sort = root.querySelector<HTMLButtonElement>(".detailSort button")!;
    act(() => sort.click());
    expect(links(".detailItemHead a")[0]).toBe(data.page.features.at(-1)!.href);
    const input = root.querySelector<HTMLInputElement>('input[aria-label="Filter by Release"]')!;
    act(() => {
      input.value = "REL-3";
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    expect(links(".detailItemHead a")).toEqual([data.page.features.at(-1)!.href]);
  });
  it("exposes sibling tabs and opens a disclosure when a fragment targets its body", () => {
    const data = featurePlace();
    const route = parse("/p/lantern/f/FEA-8", "");
    const props = { route, data, again: vi.fn() };
    const nav = { def: feature.nav!(data, route)!, route };
    window.history.replaceState(null, "", route.address + "#checks");
    act(() => render(<DetailsRail {...props} nav={nav} frame={data.frame}><feature.View {...props} /></DetailsRail>, root));
    expect(links("#navbar a")).toContain(route.address + "?tab=tasks");
    expect(root.querySelector<HTMLDetailsElement>("#checks details")?.open).toBe(true);
    expect(root.querySelector<HTMLDetailsElement>('[data-section="document"] details')?.open).toBe(false);
    expect(location.hash).toBe("");
  });
});
