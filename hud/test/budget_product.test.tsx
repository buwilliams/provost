// Settings links to one Budget and dates screen. A Release also has a shortcut to its own form.
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Configure } from "../src/api";
import { Banner } from "../src/frame/Banner";
import { page as configurePage } from "../src/pages/Configure";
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
  vi.stubGlobal("fetch", taking(() => ({ status: 200, body: { docs: [] } })).fetch);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
  window.history.replaceState(null, "", "/");
});

function budgetKernel(answer: Parameters<typeof taking>[0]) {
  const kernel = taking(answer);
  vi.stubGlobal("fetch", kernel.fetch);
  return kernel;
}

function configure(cap: ReturnType<typeof banner>["product_cap"] = null, locked = false): Configure {
  const { frame, page } = productPlace();
  frame.banner = banner({ product_cap: cap, record: { ...banner().record, read_only: locked } });
  return {
    frame,
    product: { ...page.thing, rev: 4 },
    budget: { cap_cents: 100000, capped: ["REL-2"], spent: frame.banner.spent, starts: "2026-03-01", due: "2026-04-10" },
    releases: page.releases.map(row => ({ ...row, rev: 5 })),
    outcomes: [], features: [], tasks: [], stands: [], lifted: [], secrets: [],
    standard: { loop_minutes: 60 },
    dev: { address: null, commit_at: null },
  };
}

function draw(data = configure(), again: () => void = () => {}) {
  render(<configurePage.View data={data} route={parse("/p/lantern/configure", "?tab=budget")} again={again} />, root);
}

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));
const hrefs = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.getAttribute("href"));
const tick = () => new Promise((done) => setTimeout(done, 0));
const nothing = () => {};
const type = (selector: string, value: string) => {
  const box = root.querySelector<HTMLInputElement>(selector)!;
  box.value = value;
  box.dispatchEvent(new Event("input", { bubbles: true }));
};
const submit = async () => {
  await tick();
  root.querySelector<HTMLButtonElement>("form button[type=submit]")!.click();
  await tick();
};

describe("Budget and dates", () => {
  const cap = { cap_cents: 300000, room_cents: 230050, nearest: false };
  const ownForm = () => root.querySelector<HTMLFormElement>("#budget form.given.own");
  const openOwn = async () => {
    root.querySelector<HTMLButtonElement>("#budget .secr button")!.click();
    await tick();
  };

  it("links from Settings without duplicating the budget list or its editors", () => {
    render(<productPage.View data={productPlace()} route={parse("/p/lantern", "?tab=settings&v=4")} again={nothing} />, root);
    const links = [...root.querySelectorAll("a")].filter(link => link.textContent === "Budget and dates");
    expect(links.map(link => link.getAttribute("href"))).toEqual(["/p/lantern/configure?v=4&tab=budget"]);
    expect(root.querySelector("#budget, .budgetGrid, form.given")).toBeNull();
  });

  it("keeps the Product budget accessible when there are no Releases and shows dropped Releases without controls", () => {
    const data = configure();
    draw({ ...data, releases: [] });
    expect(text("[data-section=by-release] .fine")).toEqual(["No Releases yet."]);
    expect(text("#budget .secr button")).toEqual(["Set budget"]);
    draw({ ...data, releases: [{ ...release(5, { state: "dropped" }), rev: 1 }] });
    expect(text("tbody td.id")).toEqual(["REL-5"]);
    expect(text("tbody .badge")).toEqual(["Dropped"]);
    expect(root.querySelector("tbody button")).toBeNull();
  });

  it("keeps a refused Release budget open and catches invalid amounts before submitting", async () => {
    const k = budgetKernel(() => ({ status: 400, body: { error: { code: "invalid", message: "A budget cannot be below what is spent.", detail: {} } } }));
    draw();
    root.querySelector<HTMLButtonElement>('button[aria-label="Change budget and dates for REL-2"]')!.click();
    await tick();
    type('form.releaseEdit input[inputmode="decimal"]', "a lot");
    await submit();
    expect(k.calls).toEqual([]);
    expect(text(".err")).toEqual(["The budget is an amount in dollars, such as 1,000 or 1000.50."]);
    type('form.releaseEdit input[inputmode="decimal"]', "10");
    await submit();
    expect(text(".err")).toEqual(["Provost did not take it: A budget cannot be below what is spent."]);
    expect(root.querySelector("form.releaseEdit")).not.toBeNull();
  });

  it("shows Product spending above the Release budgets and offers Change budget", () => {
    draw(configure(cap));
    expect(text("#budget .budgetOverview dd:first-of-type").slice(0, 2)).toEqual(["$3,000.00", "$699.50 ~"]);
    expect(text("#budget .secr button")).toEqual(["Change budget"]);
    expect(root.querySelector("#budget")!.compareDocumentPosition(root.querySelector(".budgetGrid")!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("opens one focused input and sends a new budget for the Product", async () => {
    const k = budgetKernel(() => ({ status: 200, body: { change: 143 } }));
    const again = vi.fn();
    draw(configure(), again);
    expect(text("#budget .secr button")).toEqual(["Set budget"]);
    await openOwn();
    expect(ownForm()!.querySelectorAll("input")).toHaveLength(1);
    expect(document.activeElement).toBe(ownForm()!.querySelector("input"));
    type("form.given.own input", "3,000");
    await submit();
    expect(k.calls.map(call => [call.method, call.url, call.body])).toEqual([["POST", "/api/change", { product: "lantern", thing: "lantern", cap_cents: 300000 }]]);
    expect(again).toHaveBeenCalledTimes(1);
    expect(ownForm()).toBeNull();
  });

  it("ignores unchanged amounts, rejects invalid input, and clears an emptied budget", async () => {
    const k = budgetKernel(() => ({ status: 200, body: { change: 143 } }));
    draw(configure(cap));
    await openOwn();
    expect(ownForm()!.querySelector("input")!.value).toBe("3000.00");
    await submit();
    expect(k.calls).toEqual([]);
    expect(ownForm()).toBeNull();
    await openOwn();
    type("form.given.own input", "plenty");
    await submit();
    expect(k.calls).toEqual([]);
    expect(text("form.given .err")).toEqual(["The budget is an amount in dollars, such as 1,000 or 1000.50."]);
    type("form.given.own input", "");
    await submit();
    expect(k.calls.map(call => [call.url, call.body])).toEqual([["/api/change", { product: "lantern", thing: "lantern", clear: ["cap_cents"] }]]);
  });

  it("keeps a refused Product budget open with the kernel's message", async () => {
    budgetKernel(() => ({ status: 403, body: { error: { code: "not_allowed", message: "A budget is yours alone to give.", detail: {} } } }));
    draw();
    await openOwn();
    type("form.given.own input", "10");
    await submit();
    expect(text("form.given .err")).toEqual(["Provost did not take it: A budget is yours alone to give."]);
    expect(ownForm()).not.toBeNull();
  });

  it("shows Product and Release budgets without offering edits on read-only records", () => {
    draw(configure(cap, true));
    expect(text(".budgetOverview dd")[0]).toBe("$3,000.00");
    expect(text("tbody td.id")).toHaveLength(4);
    expect(root.querySelector("#budget .secr button, tbody button, form")).toBeNull();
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
    draw(configure({ cap_cents: 60000, room_cents: -9950, nearest: true }));
    expect(text(".budgetRoom.loud")).toEqual(["Budget reached · Product · $600.00"]);
  });

  it("the banner's mark of a Product stopped on a Release's spent budget links to that Release, at its Budget and dates", () => {
    const stopped = { what: "product_cap" as const, thing: { id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" }, since_ms: null };
    render(<Banner banner={banner({ stopped })} zone="UTC" />, root);
    expect(hrefs("#banner .stopmark")).toEqual(["/p/lantern/r/REL-2#budget"]);
    expect(root.querySelector("#banner .stopmark")!.getAttribute("title")).toBe("Stopped: the budget of Shelves is reached. Raise it here.");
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
