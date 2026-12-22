import { render } from "preact";
import { act } from "preact/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DetailsRail, railParent, railTitle } from "../src/frame/DetailsRail";
import { railFragment, railHref, railView } from "../src/frame/detailLinks";
import { page as product } from "../src/pages/Product";
import { page as portfolio } from "../src/pages/Products";
import { page as outcome } from "../src/pages/Outcome";
import { page as release } from "../src/pages/Release";
import { kernelOf } from "./speak_made_up";
import { page as feature } from "../src/pages/Feature";
import { parse } from "../src/router";
import { glance, productsRow } from "./frame_made_up";
import { mainLine, variation, LANTERN_THING } from "./lines_made_up";
import { featurePlace, outcomePlace, productPlace, releasePlace } from "./pages_made_up";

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
    expect(root.querySelector('nav[aria-label="Provost menu"]')).toBeTruthy();
    expect(links()).toContain("/?rail=summaries");
    expect(root.querySelector('a[href="https://github.com/buwilliams/provost"]')?.textContent).toBe("Provost on GitHub");
    showHome("/?rail=summaries");
    expect(links()).toContain("/p/lantern");
    expect(railParent(parse("/", "?rail=summaries"))).toBe("/?rail=workspace");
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
    expect(links(".detailRow")).toEqual(["/#plan-spec", "/#plan-repo"]);
    expect(root.querySelector("details")).toBeNull();
    showHome("/#plan-spec");
    expect(root.querySelector("textarea")).toBeTruthy();
    showHome("/");
    expect(root.querySelector("textarea,details")).toBeNull();
    showHome("/#new");
    expect(root.querySelector(".newp")).toBeNull();
    expect(root.querySelector("button.new")?.textContent).toBe("Start with an idea");
    expect(document.activeElement).toBe(root.querySelector("button.new"));
    expect(fetch).not.toHaveBeenCalled();
  });
  it("keeps the selected variation when drilling down and navigating back", () => {
    expect(railHref("/p/lantern?v=3&tab=features#checks", "controls")).toBe("/p/lantern?v=3&rail=controls");
    const controls = parse("/p/lantern", "?v=3&rail=controls");
    expect(railParent(controls)).toBe("/p/lantern?v=3");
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
    expect(links()).toEqual([
      "/p/lantern/variations?v=2",
      ...["needs", "outcomes", "releases", "features", "spec", "sources"].map(key => "/p/lantern?v=2&tab=" + key),
      "/p/lantern/history?v=2", "/p/lantern?v=2&tab=runs", "/p/lantern?v=2&tab=deploy",
    ]);
    showProduct("?v=2&rail=measures");
    expect(links()).toContain("/p/lantern?v=2&rail=summary");
    showProduct("?v=2&rail=summary");
    expect(links(".detailRow")).toContain("/p/lantern?v=2&tab=velocity");
    expect(root.querySelector(".detailActions")?.textContent).toContain("Copy summary");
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
    showProduct("", data);
    expect(links(".detailRow")).toContain("/p/lantern/variations");
    expect(links(".detailRow")).not.toContain("/p/lantern?v=2");
    showProduct("?tab=features", data);
    expect(links(".detailItems a")).toHaveLength(4);
    expect(root.querySelector(".detailItems :is(button,details), .recordActions, #navbar")).toBeNull();
    expect(root.querySelector(".detailActions .add")).toBeTruthy();
    const sort = root.querySelector<HTMLButtonElement>(".detailSort button")!;
    act(() => sort.click());
    expect(links(".detailItems a")[0]).toBe(data.page.features.at(-1)!.href);
    const input = root.querySelector<HTMLInputElement>('input[aria-label="Filter by Release"]')!;
    act(() => {
      input.value = "REL-3";
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    expect(links(".detailItems a")).toEqual([data.page.features.at(-1)!.href]);
  });
  it("opens Verification on its own and keeps old notifications working", () => {
    const data = featurePlace();
    const path = "/p/lantern/f/FEA-8";
    const show = (search = "") => {
      const props = { route: parse(path, search), data, again: vi.fn() };
      act(() => render(<DetailsRail {...props} frame={data.frame}><feature.View {...props} /></DetailsRail>, root));
    };
    show();
    expect(links(".detailRow")).toEqual(expect.arrayContaining([path + "?tab=tasks", path + "?rail=checks", path + "?rail=actions"]));
    expect(root.querySelector("details,#navbar,.recordActions,[role=tab]")).toBeNull();
    expect(railFragment(parse(path, "?v=2&tab=runs"), "#attempts")).toBe(path + "?v=2&rail=attempts");
    expect(railFragment(parse(path, ""), "#checks")).toBe(path + "?rail=checks");
    expect(railFragment(parse("/p/lantern/r/REL-2", "?v=2"), "#budget")).toBe("/p/lantern/r/REL-2?v=2&rail=budget#budget");
    show("?rail=checks");
    expect(root.querySelector("#checks")).toBeTruthy();
    expect(root.querySelector('[data-section="document"]')).toBeNull();
  });
  it("keeps actions on the selected Outcome, with one target per row", () => {
    showProduct("?tab=outcomes");
    expect(root.querySelector(".detailItems :is(details,button)")).toBeNull();
    expect(links(".detailItems .detailRow")).toContain("/p/lantern/o/OUT-2");
    const data = outcomePlace({ control: { paused: false, inherited: null } });
    const path = "/p/lantern/o/OUT-2";
    const show = (search = "") => {
      const props = { route: parse(path, search), data, again: vi.fn() };
      act(() => render(<DetailsRail {...props} frame={data.frame}><outcome.View {...props} /></DetailsRail>, root));
    };
    show();
    expect(root.querySelector("details,select,button,#navbar,.recordActions,a:not(.detailRow)")).toBeNull();
    expect(links()).toEqual(expect.arrayContaining(["?rail=evidence", "?tab=features", "?rail=document", "?rail=actions", "?tab=runs"].map(q => path + q)));
    show("?rail=actions");
    expect(links()).toContain("/p/lantern/configure?tab=outcomes&record=OUT-2");
    expect(root.querySelector(".detailActions .scopeControl button")?.textContent).toContain("Pause");
    show("?rail=evidence");
    expect(root.querySelector("[data-section=document],.scopeControl")).toBeNull();
    data.frame.banner!.record.read_only = true;
    show();
    expect(links()).not.toContain(path + "?rail=actions");
    expect(fetch).not.toHaveBeenCalled();
  });
  it("uses the selected line’s Measures when the Release lacks its own velocity", async () => {
    const route = parse("/p/lantern/r/REL-2", "?v=2&rail=velocity");
    const figure = releasePlace().page.velocity!;
    const calls = kernelOf({
      "GET /api/place": () => releasePlace({ velocity: undefined }),
      "GET /api/measures": () => ({ velocities: [{ ...figure, of: { ...figure.of, id: "REL-9" } }, figure] }),
    });
    const data = await release.read(route);
    expect(calls.map(c => c.query.get("line"))).toEqual(["2", "2"]);
    expect(data.page.velocity).toEqual(figure);
    const props = { route, data, again: vi.fn() };
    act(() => render(<DetailsRail {...props} frame={data.frame}><release.View {...props} /></DetailsRail>, root));
    expect(root.querySelector('[data-section="velocity"]')?.textContent).toContain("+0.121");
  });
  it("returns to the global Source picker from a selected original", () => {
    expect(railParent(parse("/", "?sources=SRC-9&at=10"))).toBe("/?sources=add");
    expect(railParent(parse("/", "?sources=add"))).toBe("/");
  });
  it("keeps Settings and record parents addressable on a variation", () => {
    showProduct("?v=2&tab=settings");
    expect(links()).toContain("/p/lantern/configure?v=2&tab=documents");
    expect(root.querySelector("a:not(.detailRow), button, details, select")).toBeNull();
    expect(railParent(parse("/p/lantern/o/OUT-2", "?v=2&rail=actions"))).toBe("/p/lantern/o/OUT-2?v=2");
    expect(railParent(parse("/p/lantern/o/OUT-2", "?v=2"))).toBe("/p/lantern?v=2&tab=outcomes");
    expect(railParent(parse("/p/lantern", "?v=2&tab=delivery&destination=dev"))).toBe("/p/lantern?v=2&tab=delivery");
  });
});
