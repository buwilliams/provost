// The breadcrumb is the only top-bar navigation. Its links work without a successful Product read.
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Frame } from "../src/api";
import { crumbsOf } from "../src/frame/crumbs";
import { TopBar } from "../src/frame/TopBar";
import { parse } from "../src/router";
import { FEA8, frame, LANTERN, OUT2, PRODUCTS, REL2 } from "./frame_made_up";
import { feature, featurePlace, productPlace } from "./pages_made_up";
import { kernelOf, until } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  kernelOf({ "GET /api/place": ({ query }) => query.has("product") ? productPlace() : { page: { products: [] } } });
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

const atFeature = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8]);
const tick = () => new Promise((done) => setTimeout(done, 0));
const arrow = (name: string) => root.querySelector<HTMLElement>('.jump summary[aria-label="Jump from ' + name + '"]')!;
const panel = () => root.querySelector(".jumpPanel");
const links = (selector = ".jumpPanel a") => [...root.querySelectorAll(selector)].map((a) => a.getAttribute("href"));
const draw = (f: Frame | null = atFeature, path = FEA8.href, query = "") => {
  const route = parse(path, query);
  render(<TopBar frame={f} live route={route} crumbs={f && crumbsOf(f, route)} />, root);
};

describe("breadcrumb navigation", () => {
  it.each([null, frame([PRODUCTS]), frame([]), atFeature])("keeps sign-out and the guide reachable with or without Product data", async (f) => {
    draw(f);
    expect(root.querySelector("#menu, .menub")).toBeNull();
    arrow("Products").click();
    await tick();
    expect(arrow("Products").getAttribute("aria-expanded")).toBe("true");
    expect(links()).toEqual(["/", "/#new", "/#bring", "/agent-runs", "/uploads", "/agents", "/machines", "/tokens", "/emergency-stop", "https://github.com/buwilliams/provost#readme"]);
    expect(panel()?.querySelector("hr")).toBeNull();
    expect(panel()?.querySelector('a[target="_blank"][rel="noopener"]')).not.toBeNull();
    expect(panel()?.querySelector('form[method="post"][action="/signout"] button[type="submit"]')?.textContent).toBe("Sign out");
  });

  it("opens the separate Agent profiles history from its own breadcrumb", async () => {
    draw(frame([PRODUCTS]), "/agents");
    arrow("Agent profiles").click();
    await tick();
    expect(links()).toEqual(["/agents", "/agents/runs"]);
  });

  it("lists the Product's destinations under its name when it has only the main line", async () => {
    draw();
    arrow("Lantern").click();
    await tick();
    expect(links()).toEqual([
      "/p/lantern", "/p/lantern?tab=needs", "/p/lantern?tab=sources", "/p/lantern?tab=outcomes", "/p/lantern?tab=releases",
      "/p/lantern?tab=features", "/p/lantern?tab=tasks", "/p/lantern?tab=runs", "/p/lantern/history", "/p/lantern/variations", "/p/lantern?tab=settings",
    ]);
    expect(panel()?.querySelector(".record")?.textContent).toBe("Record stored on the remote up to change 142, 11:58.");
    arrow("Lantern").click();
    await tick();
    expect(panel()).toBeNull();
  });

  it("keeps a variation in the Product links and in the sibling record request", async () => {
    kernelOf({
      "GET /api/place": ({ query }) => query.has("thing") ? featurePlace()
        : productPlace({ features: [feature(9, { name: "Invite", href: "/p/lantern/f/FEA-9?v=" + query.get("line") })] }),
    });
    draw(atFeature, FEA8.href, "?v=3");
    arrow("Lantern").click();
    await tick();
    expect(links()).toContain("/p/lantern?v=3&tab=settings");
    expect(links()).toContain("/p/lantern/history?v=3");
    expect(links()).toContain("/p/lantern/variations?v=3");
    expect(links().every((url) => url?.includes("?v=3"))).toBe(true);
    arrow("FEA-8").click();
    await until("the sibling Feature", () => !!panel()?.querySelector(".nearby a"));
    expect(links(".nearby a")).toEqual(["/p/lantern/f/FEA-9?v=3"]);
    expect(panel()?.querySelector(".record")).toBeNull();
  });

  it("puts the Product list above a separator and Your Products, even for a long list", async () => {
    const products = Array.from({ length: 55 }, (_, i) => ({ name: "Product " + i, href: "/p/product-" + i }));
    kernelOf({ "GET /api/place": () => ({ page: { products } }) });
    draw();
    arrow("Products").click();
    await until("quick jumps", () => links(".nearby a").length === products.length);
    expect(links().slice(0, products.length)).toEqual(products.map((product) => product.href));
    expect(panel()?.firstElementChild?.getAttribute("aria-label")).toBe("Switch Product");
    expect(panel()?.querySelector(".nearby + hr + a")?.textContent).toBe("Your Products");
    expect(panel()?.querySelectorAll("form")).toHaveLength(1);
  });

  it.each([
    { products: [{ name: "Lantern", href: "/p/lantern" }], first: "/p/lantern" },
    { products: [], first: "/" },
  ])("opens on $first with the keyboard", async ({ products, first }) => {
    kernelOf({ "GET /api/place": () => ({ page: { products } }) });
    draw();
    const trigger = arrow("Products");
    trigger.focus();
    trigger.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    await until("first link focused", () => document.activeElement === panel()?.querySelector("a"));
    expect(document.activeElement?.getAttribute("href")).toBe(first);
  });

  it("closes after choosing a link, clicking outside, or navigating away and back", async () => {
    draw();
    root.addEventListener("click", (event) => event.preventDefault());
    arrow("Products").click();
    await tick();
    panel()!.querySelector<HTMLAnchorElement>('a[href="/tokens"]')!.click();
    await tick();
    expect(panel()).toBeNull();
    arrow("Lantern").click();
    await tick();
    document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }));
    await tick();
    expect(panel()).toBeNull();
    arrow("Lantern").click();
    await tick();
    draw(atFeature, FEA8.href, "?tab=runs");
    expect(panel()).toBeNull();
    draw();
    expect(panel()).toBeNull();
  });

  it("opens on Down, gives Escape focus back to the arrow and closes on focus leaving the dropdown", async () => {
    draw();
    const trigger = arrow("Lantern");
    trigger.focus();
    trigger.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    await tick();
    expect(document.activeElement).toBe(panel()?.querySelector("a"));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await tick();
    expect(panel()).toBeNull();
    expect(document.activeElement).toBe(trigger);
    trigger.click();
    await tick();
    panel()?.querySelector("a")?.focus();
    root.querySelector<HTMLAnchorElement>(".mark")!.focus();
    await tick();
    expect(panel()).toBeNull();
  });

  it("opens after a short hover and stays open until the pointer leaves the entire dropdown", async () => {
    vi.useFakeTimers();
    draw();
    const details = arrow("Lantern").parentElement!;
    details.dispatchEvent(new MouseEvent("mouseenter"));
    await vi.advanceTimersByTimeAsync(200);
    expect(links()).toContain("/p/lantern?tab=settings");
    details.dispatchEvent(new MouseEvent("mouseleave"));
    await vi.advanceTimersByTimeAsync(300);
    expect(panel()).toBeNull();
  });
});
