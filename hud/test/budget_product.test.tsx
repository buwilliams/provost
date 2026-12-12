// A nice way to update the budget for a Product (item 250): the Product tab lists each open Release with what it has
// spent of its budget and its dates, and "Change" opens the form in place. The Release keeps "Budget and dates" on
// its own tab, and the Menu and the status sentence lead to both. Made-up data only.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Banner } from "../src/frame/Banner";
import { page as productPage } from "../src/pages/Product";
import { page as releasePage } from "../src/pages/Release";
import { parse } from "../src/router";
import { taking } from "./figures_made_up";
import { banner } from "./frame_made_up";
import { productPlace, release, releasePlace } from "./pages_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  window.history.replaceState(null, "", "/p/lantern");
  window.localStorage.clear();
  budgetKernel(() => ({ status: 200, body: {} }));
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
});

// The settings screen also loads the list of documents. Keep its reads separate from the budget commands.
function budgetKernel(answer: Parameters<typeof taking>[0]) {
  const writes = taking(answer);
  const listing = taking(() => ({ status: 200, body: { docs: [] } }));
  vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit) =>
    String(input).startsWith("/api/spec/read?") ? listing.fetch(input, init) : writes.fetch(input, init));
  return writes;
}

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));
const hrefs = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.getAttribute("href"));
const tick = () => new Promise((done) => setTimeout(done, 0));
const nothing = () => {};
const type = (label: string, value: string) => {
  const box = [...root.querySelectorAll<HTMLLabelElement>("form.given label")].find((l) => l.textContent?.trim().startsWith(label))!.querySelector("input")!;
  box.value = value;
  box.dispatchEvent(new Event("input", { bubbles: true }));
};
const submit = async () => {
  await tick();
  root.querySelector<HTMLFormElement>("form.given")?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
  for (let i = 0; i < 5; i++) await tick();
};
const Product = productPage.View;
const at = parse("/p/lantern", "?tab=settings");

describe("the Product's budget, on its Product tab", () => {
  it("lists each open Release with what it has spent of its budget and its dates, and leaves out one that is met", () => {
    render(<Product data={productPlace()} route={at} again={nothing} />, root);
    // The Budget is a Section, the first of the tab: its fact is the nearest budget, the current Release's here.
    expect(text("section.sec#budget .sech")).toEqual(["Budget · REL-2: $699.50 spent of $1,000.00"]);
    // REL-1 is met: its budget is no longer his to change.
    expect(text(".bud .n")).toEqual(["REL-2 Shelves", "REL-3 Later", "REL-4 Sync"]);
    expect(hrefs(".bud .n")).toEqual(["/p/lantern/r/REL-2", "/p/lantern/r/REL-3", "/p/lantern/r/REL-4"]);
    expect(text(".bud .f")).toEqual(["$699.50 spent of $1,000.00", "$699.50 spent of $1,500.00", "no budget"]);
    expect(text(".bud .d")).toEqual(["2026-03-11 to 03-30 · 4 of 6 done", "no dates · 0 of 2 done", "2026-03-15 to 04-10 · 1 of 2 done"]);
    expect(text(".bud button.change")).toEqual(["Change", "Change", "Change"]);
    // It stands on the Product tab only, first, above the documents.
    expect([...root.querySelectorAll("section.sec")].map((e) => e.getAttribute("data-section"))[0]).toBe("budget");
    for (const tab of ["outcomes", "releases", "features", "runs"]) {
      render(<Product data={productPlace()} route={parse("/p/lantern", "?tab=" + tab)} again={nothing} />, root);
      expect(root.querySelector("section.sec#budget, .budget")).toBeNull();
    }
  });

  it("says 'Set them' for a Release that has neither a budget nor dates yet, and that there is none open when none is", () => {
    const bare = release(5, { name: "Bare", starts: null, due: null, cap_cents: null, spent_cents: null, spent_whole_cents: null });
    render(<Product data={productPlace({ releases: [bare] })} route={at} again={nothing} />, root);
    expect(text(".bud .f")).toEqual(["no budget, no dates"]);
    expect(text(".bud button.change")).toEqual(["Set them"]);
    render(<Product data={productPlace({ releases: [release(1, { state: "met" })] })} route={at} again={nothing} />, root);
    expect(text("section.sec#budget .fine")).toEqual(["This Product has no open Release."]);
    expect(text("section.sec#budget .sech")).toEqual(["Budget · no budget"]);
    expect(root.querySelector(".bud")).toBeNull();
  });

  it("'Change' opens the form in place, sends only what he changed, reads the page again and closes", async () => {
    const k = budgetKernel(() => ({ status: 200, body: { change: 143 } }));
    const again = vi.fn();
    render(<Product data={productPlace()} route={at} again={again} />, root);
    expect(root.querySelector("form.given")).toBeNull();
    root.querySelectorAll<HTMLButtonElement>(".bud button.change")[1]!.click();
    await tick();
    // One form, inside the row of the Release he pressed.
    expect(root.querySelectorAll("form.given").length).toBe(1);
    // The cursor is in the budget's box.
    expect(document.activeElement?.closest("label")?.textContent?.trim().startsWith("Budget, in dollars")).toBe(true);
    expect(clean(root.querySelector("form.given")!.closest(".bud")!.querySelector(".n")!.textContent)).toBe("REL-3 Later");
    type("Budget", "2,000");
    await submit();
    expect(k.calls.map((call) => [call.method, call.url, call.body])).toEqual([["POST", "/api/change", { product: "lantern", thing: "REL-3", cap_cents: 200000 }]]);
    expect(again).toHaveBeenCalledTimes(1);
    expect(root.querySelector("form.given")).toBeNull();
  });

  it("gives dates from the same form, and clears a budget he empties", async () => {
    const k = budgetKernel(() => ({ status: 200, body: { change: 143 } }));
    render(<Product data={productPlace()} route={at} again={nothing} />, root);
    root.querySelectorAll<HTMLButtonElement>(".bud button.change")[0]!.click();
    await tick();
    type("Due", "2026-04-02");
    type("Budget", "");
    await submit();
    expect(k.calls.map((call) => [call.url, call.body])).toEqual([
      ["/api/give", { product: "lantern", what: "date", release: "REL-2", due: "2026-04-02" }],
      ["/api/change", { product: "lantern", thing: "REL-2", clear: ["cap_cents"] }],
    ]);
  });

  it("keeps the form open with the kernel's words when it is refused, and refuses what is not an amount before any call", async () => {
    const k = budgetKernel(() => ({ status: 400, body: { error: { code: "invalid", message: "A budget cannot be below what is spent.", detail: {} } } }));
    render(<Product data={productPlace()} route={at} again={nothing} />, root);
    root.querySelectorAll<HTMLButtonElement>(".bud button.change")[0]!.click();
    await tick();
    type("Budget", "a lot");
    await submit();
    expect(k.calls).toEqual([]);
    expect(text("form.given .err")).toEqual(["The budget is an amount in dollars, such as 1,000 or 1000.50."]);
    type("Budget", "10");
    await submit();
    expect(text("form.given .err")).toEqual(["Provost did not take it: A budget cannot be below what is spent."]);
    expect(root.querySelector("form.given")).not.toBeNull();
  });

  it("is shown and cannot be changed where the Product can only be read here", () => {
    const locked = productPlace();
    locked.frame.banner = banner({ record: { ...banner().record, read_only: true } });
    render(<Product data={locked} route={at} again={nothing} />, root);
    expect(text(".bud .f").length).toBe(3);
    expect(root.querySelector(".bud button")).toBeNull();
  });
});

// A budget of the Product's own, above its Releases' (item 258): the first row of the Budget part.
describe("the Product's own budget, first in its Budget part", () => {
  const withOwn = (cap: { cap_cents: number; room_cents: number; nearest: boolean } | null, locked = false) => {
    const place = productPlace();
    place.frame.banner = banner({ product_cap: cap, record: { ...banner().record, read_only: locked } });
    return place;
  };
  const ownForm = () => root.querySelector<HTMLFormElement>(".budown form.given.own");
  const typeOwn = (value: string) => {
    const box = ownForm()!.querySelector("input")!;
    box.value = value;
    box.dispatchEvent(new Event("input", { bubbles: true }));
  };

  it("says what the Product has spent of it, above the Releases, with 'Change'", () => {
    render(<Product data={withOwn({ cap_cents: 300000, room_cents: 230050, nearest: false })} route={at} again={nothing} />, root);
    // The Section's fact is the Product's own budget where it has one.
    expect(text("section.sec#budget .sech")).toEqual(["Budget · $699.50 spent of $3,000.00"]);
    expect(text(".budown .n")).toEqual(["Lantern"]);
    // The Product's whole spend, the banner's own figure, against its own budget.
    expect(text(".budown .f")).toEqual(["$699.50 spent of $3,000.00"]);
    expect(text(".budown button.change")).toEqual(["Change"]);
    // It stands first: before the first Release's row.
    expect(root.querySelector(".budown")!.compareDocumentPosition(root.querySelector(".bud")!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    // The Releases' rows are as they were.
    expect(text(".bud .n")).toEqual(["REL-2 Shelves", "REL-3 Later", "REL-4 Sync"]);
  });

  it("says 'no budget of its own' and 'Set one' where it has none: a Product as it was before there was one", () => {
    render(<Product data={productPlace()} route={at} again={nothing} />, root);
    expect(text(".budown .f")).toEqual(["no budget of its own"]);
    expect(text(".budown button.change")).toEqual(["Set one"]);
  });

  it("'Set one' opens one box in place, and what he types is sent as the Product's own budget", async () => {
    const k = budgetKernel(() => ({ status: 200, body: { change: 143 } }));
    const again = vi.fn();
    render(<Product data={productPlace()} route={at} again={again} />, root);
    root.querySelector<HTMLButtonElement>(".budown button.change")!.click();
    await tick();
    expect(root.querySelectorAll("form.given").length).toBe(1);
    expect(ownForm()!.querySelectorAll("input").length).toBe(1);
    // The cursor is in the box: he types at once.
    expect(document.activeElement).toBe(ownForm()!.querySelector("input"));
    typeOwn("3,000");
    await submit();
    expect(k.calls.map((call) => [call.method, call.url, call.body])).toEqual([["POST", "/api/change", { product: "lantern", thing: "lantern", cap_cents: 300000 }]]);
    expect(again).toHaveBeenCalledTimes(1);
    expect(root.querySelector("form.given")).toBeNull();
  });

  it("emptied, it is taken off; unchanged, nothing is sent; what is not an amount is refused before any call", async () => {
    const k = budgetKernel(() => ({ status: 200, body: { change: 143 } }));
    render(<Product data={withOwn({ cap_cents: 300000, room_cents: 230050, nearest: false })} route={at} again={nothing} />, root);
    root.querySelector<HTMLButtonElement>(".budown button.change")!.click();
    await tick();
    expect(ownForm()!.querySelector("input")!.value).toBe("3000.00");
    await submit();
    expect(k.calls).toEqual([]);
    expect(root.querySelector("form.given")).toBeNull();
    root.querySelector<HTMLButtonElement>(".budown button.change")!.click();
    await tick();
    typeOwn("plenty");
    await submit();
    expect(k.calls).toEqual([]);
    expect(text("form.given .err")).toEqual(["The budget is an amount in dollars, such as 1,000 or 1000.50."]);
    typeOwn("");
    await submit();
    expect(k.calls.map((call) => [call.url, call.body])).toEqual([["/api/change", { product: "lantern", thing: "lantern", clear: ["cap_cents"] }]]);
  });

  it("one form is open at a time: a Release's 'Change' closes the Product's", async () => {
    render(<Product data={productPlace()} route={at} again={nothing} />, root);
    root.querySelector<HTMLButtonElement>(".budown button.change")!.click();
    await tick();
    root.querySelectorAll<HTMLButtonElement>(".bud button.change")[0]!.click();
    await tick();
    expect(root.querySelectorAll("form.given").length).toBe(1);
    expect(ownForm()).toBeNull();
  });

  it("keeps the form open with the kernel's words when it is refused", async () => {
    budgetKernel(() => ({ status: 403, body: { error: { code: "not_allowed", message: "A budget is yours alone to give.", detail: {} } } }));
    render(<Product data={productPlace()} route={at} again={nothing} />, root);
    root.querySelector<HTMLButtonElement>(".budown button.change")!.click();
    await tick();
    typeOwn("10");
    await submit();
    expect(text("form.given .err")).toEqual(["Provost did not take it: A budget is yours alone to give."]);
    expect(ownForm()).not.toBeNull();
  });

  it("is shown and cannot be changed where the Product can only be read here", () => {
    render(<Product data={withOwn({ cap_cents: 300000, room_cents: 230050, nearest: false }, true)} route={at} again={nothing} />, root);
    expect(text(".budown .f")).toEqual(["$699.50 spent of $3,000.00"]);
    expect(root.querySelector(".budown button")).toBeNull();
  });
});

describe("the ways that lead to a budget", () => {
  it("the banner's mark of a Product stopped on its own spent budget links to its Budget section, and the section's fact is loud", () => {
    const stopped = { what: "product_cap" as const, thing: { id: "lantern", name: "Lantern", href: "/p/lantern?v=4" }, since_ms: null };
    render(<Banner banner={banner({ stopped })} zone="UTC" />, root);
    expect(text("#banner .stopmark")).toEqual(["stopped: budget"]);
    expect(hrefs("#banner .stopmark")).toEqual(["/p/lantern?v=4#budget"]);
    expect(root.querySelector("#banner .stopmark")!.getAttribute("title")).toBe("Stopped: the budget of Lantern is reached. Raise it here.");
    render(null, root);
    // Reached: the Budget section says so in the accent, open or closed.
    const reached = productPlace();
    reached.frame.banner = banner({ product_cap: { cap_cents: 60000, room_cents: -9950, nearest: true } });
    render(<Product data={reached} route={at} again={nothing} />, root);
    expect(text("section.sec#budget .f.loud")).toEqual(["· $699.50 spent of $600.00"]);
  });

  it("the banner's mark of a Product stopped on a Release's spent budget links to that Release, at its Budget and dates", () => {
    const stopped = { what: "product_cap" as const, thing: { id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" }, since_ms: null };
    render(<Banner banner={banner({ stopped })} zone="UTC" />, root);
    expect(hrefs("#banner .stopmark")).toEqual(["/p/lantern/r/REL-2#budget"]);
    expect(root.querySelector("#banner .stopmark")!.getAttribute("title")).toBe("Stopped: the budget of Shelves is reached. Raise it here.");
  });

  it("the Budget stays visible with an old preference and consumes a #budget address", async () => {
    window.localStorage.setItem("provost.section.product.budget", "closed");
    render(<Product data={productPlace()} route={at} again={nothing} />, root);
    expect(root.querySelector("section.sec#budget .secb:not([hidden])")).not.toBeNull();
    render(null, root);
    window.history.replaceState(null, "", "/p/lantern#budget");
    render(<Product data={productPlace()} route={at} again={nothing} />, root);
    await vi.waitFor(() => expect(window.location.hash).toBe(""));
    expect(root.querySelector("section.sec#budget .secb:not([hidden])")).not.toBeNull();
    expect(text(".bud .n").length).toBe(3);
    expect(window.localStorage.getItem("provost.section.product.budget")).toBe("closed");
  });

  it("the Release's Menu leads to its own tab with the form open, from any tab, with the line in view kept", () => {
    render(<div id="menu">{releasePage.menu?.(releasePlace(), parse("/p/lantern/r/REL-2", "?v=4&tab=runs"), { again: nothing, close: nothing })}</div>, root);
    expect(text("#menu a.budget-here")).toEqual(["Budget and dates"]);
    expect(hrefs("#menu a.budget-here")).toEqual(["/p/lantern/r/REL-2?v=4#budget"]);
  });

  it("a Release opened at '#budget' has its form open; without it, the one act 'Budget and dates' opens it", async () => {
    window.history.replaceState(null, "", "/p/lantern/r/REL-2#budget");
    render(<releasePage.View data={releasePlace()} route={parse("/p/lantern/r/REL-2", "")} again={nothing} />, root);
    await vi.waitFor(() => expect(root.querySelectorAll(".budact form.given").length).toBe(1));
    render(null, root);
    window.history.replaceState(null, "", "/p/lantern/r/REL-2");
    render(<releasePage.View data={releasePlace()} route={parse("/p/lantern/r/REL-2", "")} again={nothing} />, root);
    await tick();
    expect(root.querySelector("form.given")).toBeNull();
    root.querySelector<HTMLButtonElement>(".budact button.budget")!.click();
    await tick();
    expect(root.querySelectorAll(".budact form.given").length).toBe(1);
  });
});
