// The addresses of the lines: `?v=` and `?put=` on a Product's pages, the side-by-side view, what was
// brought in, and the one helper that writes an address with the line kept or dropped.

import { afterEach, describe, expect, it } from "vitest";
import { TO_CONFIRM, compareHref, current, go, hangs, listen, moved, pageFile, pageUnder, parse, productTab, replace, withLine } from "../src/router";

afterEach(() => window.history.replaceState(null, "", "/"));

describe("the router, with lines", () => {
  it("reads the line in view and ignores invalid line numbers", () => {
    expect(parse("/p/lantern/f/FEA-9", "?v=4")).toMatchObject({ name: "feature", thing: "FEA-9", line: 4, put: null });
    // What is not a line's number is no line.
    expect(parse("/p/lantern", "?v=A&put=x")).toMatchObject({ name: "product", line: null, put: null });
    expect(parse("/p/lantern/t/TSK-8", "?f=FEA-9&v=4")).toMatchObject({ name: "task", f: "FEA-9", line: 4 });
  });

  it.each([
    ["/p/lantern", "?put=2", null, null, 2, "/p/lantern/variations?put=2"],
    ["/p/lantern/o/OUT-3", "?tab=outcome&v=3&put=3", "OUT-3", 3, 3, "/p/lantern/variations?of=OUT-3&v=3&put=3"],
    ["/p/a%20b/f/FEA-9", "?v=4&put=5", "FEA-9", 4, 5, "/p/a%20b/variations?of=FEA-9&v=4&put=5"],
  ] as const)("opens the DEV offer from %s on the same scope's Variations tab", (path, search, thing, line, put, canonical) => {
    const route = parse(path, search);
    expect(route).toMatchObject({ name: "variations", thing, line, put, address: path + search });
    expect(moved(route)).toBe(canonical);
    window.history.replaceState(null, "", canonical);
    expect(moved(current())).toBeNull();
    // “Not now” drops only the confirmation.
    go(withLine(current().address, { put: null }));
    expect(current()).toMatchObject({ name: "variations", thing, line, put: null });
  });

  it("keeps Deploy confirmations on Deploy and ignores unrelated tabs and records", () => {
    const deploy = parse("/p/lantern", "?v=4&tab=deploy&put=5");
    expect(deploy).toMatchObject({ name: "product", line: 4, put: 5 });
    expect(moved(deploy)).toBeNull();
    expect(parse("/p/lantern/f/FEA-9", "?tab=runs&put=5").name).toBe("feature");
    expect(parse("/p/lantern/r/REL-2", "?put=5").name).toBe("release");
    expect(parse("/p/lantern/t/TSK-8", "?put=5").name).toBe("task");
  });

  it("knows the side-by-side view of the Product, an Outcome and a Feature, and what was brought in", () => {
    expect(parse("/p/lantern/variations", "")).toMatchObject({ name: "variations", product: "lantern", thing: null });
    expect(parse("/p/lantern/variations", "?of=OUT-3")).toMatchObject({ name: "variations", thing: "OUT-3" });
    expect(parse("/p/lantern/variations", "?of=FEA-9&v=4&put=5")).toMatchObject({ name: "variations", thing: "FEA-9", line: 4, put: 5 });
    // A Release and a Task have no variations.
    expect(parse("/p/lantern/variations", "?of=REL-2").name).toBe("notfound");
    expect(parse("/p/lantern/variations", "?of=TSK-8").name).toBe("notfound");
    expect(parse("/p/thimble/brought", "")).toMatchObject({ name: "brought", product: "thimble", thing: null });
    expect(hangs("variations") && hangs("brought")).toBe(true);
    expect(pageFile("variations")).toBe("Variations");
    expect(pageFile("brought")).toBe("Brought");
  });

  it("writes an address with the line and the confirm set, kept or dropped", () => {
    expect(withLine("/p/lantern/f/FEA-9", { v: 4 })).toBe("/p/lantern/f/FEA-9?v=4");
    expect(withLine("/p/lantern/f/FEA-9?v=4", { put: 5 })).toBe("/p/lantern/f/FEA-9?v=4&put=5");
    expect(withLine("/p/lantern/f/FEA-9?v=4&put=5", { put: null })).toBe("/p/lantern/f/FEA-9?v=4");
    expect(withLine("/p/lantern/f/FEA-9?v=4&put=5", { v: null, put: null })).toBe("/p/lantern/f/FEA-9");
    // The rest of the query and the part after "#" are kept; a line already there is replaced, not said twice.
    expect(withLine("/p/lantern/t/TSK-8?f=FEA-9&v=4#detail", { v: 5 })).toBe("/p/lantern/t/TSK-8?f=FEA-9&v=5#detail");
    expect(withLine("/p/lantern/history?thing=FEA-9", { v: null })).toBe("/p/lantern/history?thing=FEA-9");
    expect(withLine("/p/lantern/variations?of=FEA-9", {})).toBe("/p/lantern/variations?of=FEA-9");
    expect(compareHref("lantern", null, null)).toBe("/p/lantern/variations");
    expect(compareHref("lantern", "FEA-9", null)).toBe("/p/lantern/variations?of=FEA-9");
    expect(compareHref("lantern", "OUT-3", 2)).toBe("/p/lantern/variations?of=OUT-3&v=2");
  });

  it("keeps the line across the switch and Back: each press of a segment is a step of the history", async () => {
    window.history.replaceState(null, "", "/p/lantern/f/FEA-9");
    const heard: (number | null)[] = [];
    const stop = listen((route) => heard.push(route.line));
    go("/p/lantern/f/FEA-9?v=4");
    go("/p/lantern/f/FEA-9?v=5");
    // The HUD replaces a DEV offer's address before the confirmation is drawn.
    go(withLine(current().address, { put: 5 }));
    replace(moved(current())!);
    expect(current()).toMatchObject({ name: "variations", thing: "FEA-9", line: 5, put: 5 });
    const back = () =>
      new Promise<void>((done) => {
        window.addEventListener("popstate", () => done(), { once: true });
        window.history.back();
      });
    await back();
    // Back returns directly to the Feature that offered it.
    expect(current()).toMatchObject({ name: "feature", line: 5, put: null });
    await back();
    expect(current()).toMatchObject({ thing: "FEA-9", line: 4 });
    await back();
    expect(current()).toMatchObject({ thing: "FEA-9", line: null });
    stop();
    expect(heard).toEqual([4, 5, 5, 5, 5, 4, null]);
  });
});

describe("a page under a Product's address", () => {
  it("keeps the line in view in the query, not in the path", () => {
    expect(pageUnder("/p/lantern", "history")).toBe("/p/lantern/history");
    expect(pageUnder("/p/lantern?v=4", "history")).toBe("/p/lantern/history?v=4");
    expect(pageUnder("/p/lantern?v=4", "configure?tab=stands")).toBe("/p/lantern/configure?tab=stands&v=4");
  });

  it("writes the address of a tab of the Product from the Product's address, the line in view kept and an open confirm dropped", () => {
    expect(productTab("/p/lantern", "velocity")).toBe("/p/lantern?tab=velocity");
    expect(productTab("/p/lantern", "needs")).toBe("/p/lantern?tab=needs");
    expect(productTab("/p/lantern?v=4", "pace")).toBe("/p/lantern?v=4&tab=pace");
    // The tab asked for takes the place of the one the address had; "#…" and `?put=` are not carried.
    expect(productTab("/p/lantern?v=4&tab=runs&put=5#work", "estimate")).toBe("/p/lantern?v=4&tab=estimate");
    for (const key of ["velocity", "pace", "estimate", "needs"]) expect(parse("/p/lantern", "?tab=" + key).name).toBe("product");
  });

  it("redirects legacy lists to Product tabs and preserves direct links to details and settings", () => {
    const to = (address: string) => {
      const [path, query] = address.split("?") as [string, string | undefined];
      return moved(parse(path, query !== undefined ? "?" + query : ""));
    };
    expect(to("/p/lantern/measures")).toBe("/p/lantern?tab=velocity");
    expect(to("/p/lantern/measures?tab=velocity")).toBe("/p/lantern?tab=velocity");
    expect(to("/p/lantern/measures?tab=pace")).toBe("/p/lantern?tab=pace");
    expect(to("/p/lantern/measures?tab=estimate")).toBe("/p/lantern?tab=estimate");
    expect(to("/p/lantern/measures?tab=nothing")).toBe("/p/lantern?tab=velocity");
    expect(to("/p/lantern/measures?v=2&tab=pace")).toBe("/p/lantern?v=2&tab=pace");
    expect(to("/p/lantern/needs")).toBe("/p/lantern?tab=needs");
    expect(to("/p/lantern/needs?v=2")).toBe("/p/lantern?v=2&tab=needs");
    // The list's old second tab is the Section at the foot of the tab: the address ends in its mark, which opens it.
    expect(TO_CONFIRM).toBe("yours-to-confirm");
    expect(to("/p/lantern/needs?tab=vet")).toBe("/p/lantern?tab=needs#yours-to-confirm");
    expect(to("/p/lantern/needs?v=2&tab=vet")).toBe("/p/lantern?v=2&tab=needs#yours-to-confirm");
    expect(to("/p/a%20b/needs")).toBe("/p/a%20b?tab=needs");
    expect(moved(parse("/p/lantern", "?v=3&tab=settings"), "#budget")).toBe("/p/lantern/configure?v=3&tab=budget#budget");
    expect(moved(parse("/p/lantern", "?v=3"), "#remote")).toBe("/p/lantern?v=3&tab=settings#remote");
    expect(moved(parse("/p/lantern", "?v=3&tab=settings"), "#remote")).toBeNull();
    expect(to("/p/lantern/configure")).toBe("/p/lantern?tab=settings");
    expect(to("/p/lantern/configure?v=3")).toBe("/p/lantern?v=3&tab=settings");
    for (const tab of ["outcomes", "releases", "features", "tasks"]) {
      expect(to("/p/lantern/configure?v=3&tab=" + tab)).toBe("/p/lantern?v=3&tab=" + tab);
    }
    for (const query of ["tab=budget", "tab=documents&doc=vision.md", "tab=agent", "tab=stands", "tab=features&record=FEA-9"]) {
      expect(to("/p/lantern/configure?v=3&" + query)).toBeNull();
    }
    for (const address of ["/", "/tokens", "/p/lantern", "/p/lantern?tab=needs", "/p/lantern?tab=pace", "/p/lantern/needs/ASK-1", "/p/lantern/cost", "/p/lantern/cost?tab=budgets", "/p/lantern/r/REL-2", "/p/lantern/history", "/p/lantern/nothing"]) {
      expect(to(address), address).toBeNull();
    }
  });
});
