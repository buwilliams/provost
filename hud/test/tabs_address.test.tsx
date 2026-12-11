// The tabs of a level are links: the address says which is on, so a reload, Back and a pasted link open the same
// tab. And what the one Menu says about the place: "Needs you here", "Changed here" and the history, off the status line.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PageDef } from "../src/frame/page";
import { HereLinks, tabHref, tabOf } from "../src/parts/head";
import { parse } from "../src/router";
import { FEA8, LANTERN, OUT2, PRODUCTS, REL2, frame } from "./frame_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
});

const PRODUCT = ["product", "outcomes", "releases", "features", "runs"] as const;

describe("the tab an address asks for", () => {
  it("is the first with no ?tab=, and the one named otherwise", () => {
    expect(tabOf("/p/lantern", PRODUCT)).toBe("product");
    expect(tabOf("/p/lantern?tab=runs", PRODUCT)).toBe("runs");
    expect(tabOf("/p/lantern?v=4&tab=releases", PRODUCT)).toBe("releases");
    expect(tabOf("/p/lantern?tab=features#budget", PRODUCT)).toBe("features");
  });

  it("is the first for a ?tab= the level does not have, and for the first tab's own name", () => {
    expect(tabOf("/p/lantern?tab=tasks", PRODUCT)).toBe("product");
    expect(tabOf("/p/lantern?tab=", PRODUCT)).toBe("product");
    expect(tabOf("/p/lantern?tab=product", PRODUCT)).toBe("product");
    expect(tabOf("/p/lantern/f/FEA-9?tab=tasks", ["feature", "tasks", "runs"])).toBe("tasks");
  });

  it("is read from the route the router made, which keeps the place and the line beside it", () => {
    const route = parse("/p/lantern/f/FEA-9", "?v=4&tab=runs");
    expect([route.name, route.thing, route.line]).toEqual(["feature", "FEA-9", 4]);
    expect(tabOf(route.address, ["feature", "tasks", "runs"])).toBe("runs");
    // A tab is never a place of its own: the same page, with or without it.
    expect(parse("/p/lantern", "?tab=runs").name).toBe("product");
    expect(parse("/p/lantern/t/TSK-9", "?f=FEA-9&tab=runs")).toMatchObject({ name: "task", thing: "TSK-9", f: "FEA-9" });
  });
});

describe("the address of a tab", () => {
  it("carries ?tab= for every tab but the first", () => {
    expect(tabHref("/p/lantern", "runs", "product")).toBe("/p/lantern?tab=runs");
    expect(tabHref("/p/lantern?tab=runs", "product", "product")).toBe("/p/lantern");
    expect(tabHref("/p/lantern?tab=runs", "outcomes", "product")).toBe("/p/lantern?tab=outcomes");
  });

  it("keeps the line in view and the Feature he came by, and drops an open confirm and the part after #", () => {
    expect(tabHref("/p/lantern?v=4", "runs", "product")).toBe("/p/lantern?v=4&tab=runs");
    expect(tabHref("/p/lantern?tab=runs&v=4", "product", "product")).toBe("/p/lantern?v=4");
    expect(tabHref("/p/lantern/t/TSK-9?f=FEA-9", "runs", "task")).toBe("/p/lantern/t/TSK-9?f=FEA-9&tab=runs");
    expect(tabHref("/p/lantern?v=4&put=5#budget", "features", "product")).toBe("/p/lantern?v=4&tab=features");
  });
});

describe("zoom in follows the tab", () => {
  it("a page's first is handed the route, and without one answers for its first tab", () => {
    const def: Pick<PageDef<{ outcomes: string[]; releases: string[] }>, "first"> = {
      first: (data, route) => (route !== undefined && tabOf(route.address, PRODUCT) === "releases" ? data.releases[0] : data.outcomes[0]) ?? null,
    };
    const data = { outcomes: ["/p/lantern/o/OUT-1"], releases: ["/p/lantern/r/REL-2"] };
    expect(def.first?.(data)).toBe("/p/lantern/o/OUT-1");
    expect(def.first?.(data, parse("/p/lantern", ""))).toBe("/p/lantern/o/OUT-1");
    expect(def.first?.(data, parse("/p/lantern", "?tab=releases"))).toBe("/p/lantern/r/REL-2");
  });
});

describe("what the Menu says about the place", () => {
  const items = () => [...root.querySelectorAll<HTMLAnchorElement>('a[role="menuitem"]')].map((a) => [a.className, a.textContent, a.getAttribute("href")]);

  it("at a Feature: needs, changed with what he has not seen, and its history, each one line", () => {
    const at = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { changed: { total: 6, not_seen: 2, href: "/p/lantern/changed?thing=FEA-8" } });
    render(<HereLinks frame={at} needs={3} thing="FEA-8" close={() => undefined} />, root);
    expect(items()).toEqual([
      ["needs-here", "Needs you here · 3", "/p/lantern/needs"],
      ["changed-here", "Changed here · 6, 2 not seen", "/p/lantern/changed?thing=FEA-8"],
      ["history", "History of FEA-8", "/p/lantern/history?thing=FEA-8"],
    ]);
    for (const link of root.querySelectorAll("a")) expect(link.getAttribute("title")).not.toBe("");
  });

  it("leaves out what does not apply: nothing needs him, nothing changed", () => {
    const at = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { changed: { total: 0, not_seen: 0, href: "/p/lantern/changed?thing=FEA-8" } });
    render(<HereLinks frame={at} needs={0} thing="FEA-8" close={() => undefined} />, root);
    expect(items()).toEqual([["history", "History of FEA-8", "/p/lantern/history?thing=FEA-8"]]);
  });

  it("at the Product: the Product's own history, and everything seen says no more than the count", () => {
    const at = frame([PRODUCTS, LANTERN], { changed: { total: 4, not_seen: 0, href: "/p/lantern/changed" } });
    render(<HereLinks frame={at} needs={2} thing={null} close={() => undefined} />, root);
    expect(items()).toEqual([
      ["needs-here", "Needs you here · 2", "/p/lantern/needs"],
      ["changed-here", "Changed here · 4", "/p/lantern/changed"],
      ["history", "History of Lantern", "/p/lantern/history"],
    ]);
  });

  it("closes the Menu when a link is followed", () => {
    const close = vi.fn();
    const at = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8]);
    render(<HereLinks frame={at} needs={0} thing="FEA-8" close={close} />, root);
    root.querySelector<HTMLAnchorElement>("a.history")!.addEventListener("click", (event) => event.preventDefault());
    root.querySelector<HTMLAnchorElement>("a.history")!.click();
    expect(close).toHaveBeenCalledTimes(1);
  });

  it("draws nothing where no Product is in view", () => {
    render(<HereLinks frame={frame([PRODUCTS])} needs={0} thing={null} close={() => undefined} />, root);
    expect(root.innerHTML).toBe("");
  });
});

