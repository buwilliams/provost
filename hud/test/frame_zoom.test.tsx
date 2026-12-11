import { describe, expect, it } from "vitest";
import { keepPlace, placeAt, recallPlace, remember, stopsBelow, typing, zoomIn, zoomKey, zoomOut } from "../src/frame/zoom";
import { hangs, ofAThing, pageFile, parse } from "../src/router";
import { FEA8, kept, LANTERN, OUT2, PRODUCTS, REL2, TSK6 } from "./frame_made_up";

describe("Zoom out", () => {
  it("goes to the stop above on his path", () => {
    expect(zoomOut([PRODUCTS, LANTERN, OUT2, REL2, FEA8, TSK6], false)).toBe(FEA8.href);
    expect(zoomOut([PRODUCTS, LANTERN, REL2, FEA8], false)).toBe(REL2.href);
    expect(zoomOut([PRODUCTS, LANTERN], false)).toBe("/");
  });
  it("has nowhere to go from the Products stop", () => {
    expect(zoomOut([PRODUCTS], false)).toBeNull();
  });
  it("goes back to the stop itself from a page that hangs from it", () => {
    expect(zoomOut([PRODUCTS, LANTERN], true)).toBe(LANTERN.href);
  });
});

describe("Zoom in", () => {
  it("goes to the first row of the page when he has opened nothing at the next stop", () => {
    expect(zoomIn([PRODUCTS, LANTERN], "/p/lantern/o/OUT-1", kept())).toBe("/p/lantern/o/OUT-1");
  });
  it("goes to the thing he last opened at the next stop, kept for the session", () => {
    const store = kept();
    remember([PRODUCTS, LANTERN, OUT2, REL2, FEA8], store);
    expect(zoomIn([PRODUCTS], "/p/quill", store)).toBe(LANTERN.href);
    expect(zoomIn([PRODUCTS, LANTERN], "/p/lantern/o/OUT-1", store)).toBe(OUT2.href);
    expect(zoomIn([PRODUCTS, LANTERN, OUT2, REL2], null, store)).toBe(FEA8.href);
    remember([PRODUCTS, LANTERN, REL2], store);
    expect(zoomIn([PRODUCTS, LANTERN], "/p/lantern/o/OUT-1", store)).toBe(REL2.href);
  });
  it("has nowhere to go when the page has no row and nothing was opened", () => {
    expect(zoomIn([PRODUCTS, LANTERN, OUT2, REL2, FEA8, TSK6], null, kept())).toBeNull();
  });
});

describe("the minus and plus keys", () => {
  const key = (k: string, target: EventTarget = document.body, more: KeyboardEventInit = {}) => {
    const event = new KeyboardEvent("keydown", { key: k, ...more });
    Object.defineProperty(event, "target", { value: target });
    return event;
  };
  it("zoom out and in", () => {
    expect(zoomKey(key("-"))).toBe("out");
    expect(zoomKey(key("+"))).toBe("in");
    expect(zoomKey(key("="))).toBe("in");
    expect(zoomKey(key("a"))).toBeNull();
  });
  it("are his text while he types in a box, and the browser's with Ctrl", () => {
    for (const tag of ["input", "textarea", "select"]) {
      const box = document.createElement(tag);
      expect(typing(box)).toBe(true);
      expect(zoomKey(key("-", box))).toBeNull();
      expect(zoomKey(key("+", box))).toBeNull();
    }
    expect(zoomKey(key("-", document.body, { ctrlKey: true }))).toBeNull();
    expect(zoomKey(key("+", document.body, { metaKey: true }))).toBeNull();
  });
});

describe("the HUD's addresses", () => {
  it("are read as the contract writes them", () => {
    expect(parse("/", "")).toMatchObject({ name: "products", product: null, thing: null, line: null });
    expect(parse("/p/lantern", "")).toMatchObject({ name: "product", product: "lantern" });
    expect(parse("/p/lantern/o/OUT-2", "")).toMatchObject({ name: "outcome", product: "lantern", thing: "OUT-2" });
    expect(parse("/p/lantern/r/REL-2", "")).toMatchObject({ name: "release", thing: "REL-2" });
    expect(parse("/p/lantern/f/FEA-8", "?v=2")).toMatchObject({ name: "feature", thing: "FEA-8", line: 2, address: "/p/lantern/f/FEA-8?v=2" });
    expect(parse("/p/lantern/t/TSK-8", "?f=FEA-10")).toMatchObject({ name: "task", thing: "TSK-8", f: "FEA-10" });
    for (const page of ["needs", "measures", "cost", "report", "history"] as const) {
      expect(parse("/p/lantern/" + page, "")).toMatchObject({ name: page, product: "lantern" });
      expect(hangs(page)).toBe(true);
    }
    expect(parse("/p/lantern/history", "?thing=FEA-9")).toMatchObject({ name: "history", thing: "FEA-9" });
    expect(parse("/tokens", "")).toMatchObject({ name: "tokens" });
    expect(hangs("feature")).toBe(false);
  });
  it("know what is not one of them", () => {
    for (const path of ["/nowhere", "/p", "/p/lantern/x/FEA-1", "/p/lantern/f/OUT-1", "/p/lantern/f/FEA-1/more", "/p/lantern/%E0%A4%A"]) {
      expect(parse(path, "").name).toBe("notfound");
    }
  });
  it("name the file that draws each", () => {
    expect(pageFile("products")).toBe("Products");
    expect(pageFile("feature")).toBe("Feature");
    expect(pageFile("notfound")).toBe("NotFound");
  });
});

describe("his place, on a page that is not a stop of the rail", () => {
  it("is the path he last stood at in that Product, and Zoom out goes back to it", () => {
    const store = kept();
    expect(recallPlace([PRODUCTS, LANTERN], store)).toBeNull();
    keepPlace([PRODUCTS, LANTERN, OUT2, REL2, FEA8, TSK6], store);
    const place = recallPlace([PRODUCTS, LANTERN], store);
    expect(place?.map((crumb) => crumb.href)).toEqual([PRODUCTS, LANTERN, OUT2, REL2, FEA8, TSK6].map((crumb) => crumb.href));
    expect(zoomOut(place!, true)).toBe(TSK6.href);
  });
  it("is not taken from another Product, nor from what is not a path", () => {
    const store = kept();
    keepPlace([PRODUCTS, LANTERN, REL2], store);
    const quill = { stop: "product" as const, id: "quill", name: "Quill", href: "/p/quill" };
    expect(recallPlace([PRODUCTS, quill], store)).toBeNull();
    store.setItem("provost.place:/p/quill", JSON.stringify([PRODUCTS, LANTERN, REL2]));
    expect(recallPlace([PRODUCTS, quill], store)).toBeNull();
    store.setItem("provost.place:/p/quill", "{not json");
    expect(recallPlace([PRODUCTS, quill], store)).toBeNull();
    store.setItem("provost.place:/p/quill", JSON.stringify([PRODUCTS, quill, { stop: "feature", name: "x", href: "https://elsewhere.example/" }]));
    expect(recallPlace([PRODUCTS, quill], store)).toBeNull();
  });
});

describe("the stops below where he stands", () => {
  it("are where Zoom in goes, then what he last opened under that, for as far down as he has been", () => {
    const store = kept();
    // He has opened nothing: the first row down is the one stop below, and it is not said to be his.
    expect(stopsBelow([PRODUCTS, LANTERN], "/p/lantern/o/OUT-1", store)).toEqual([{ href: "/p/lantern/o/OUT-1", opened: false }]);
    expect(stopsBelow([PRODUCTS, LANTERN], null, store)).toEqual([]);
    remember([PRODUCTS, LANTERN, OUT2, REL2, FEA8, TSK6], store);
    const into = zoomIn([PRODUCTS, LANTERN], "/p/lantern/o/OUT-1", store);
    expect(stopsBelow([PRODUCTS, LANTERN], into, store)).toEqual([OUT2, REL2, FEA8, TSK6].map((crumb) => ({ href: crumb.href, opened: true })));
    expect(stopsBelow([PRODUCTS, LANTERN, OUT2, REL2, FEA8], TSK6.href, store)).toEqual([{ href: TSK6.href, opened: true }]);
  });
  it("end where what is kept turns back on itself", () => {
    const store = kept();
    store.setItem("provost.opened:" + LANTERN.href, OUT2.href);
    store.setItem("provost.opened:" + OUT2.href, LANTERN.href);
    expect(stopsBelow([PRODUCTS, LANTERN], OUT2.href, store)).toEqual([{ href: OUT2.href, opened: true }]);
  });
});

describe("his place, on a page that lists one thing", () => {
  const place = [PRODUCTS, LANTERN, OUT2, REL2, FEA8, TSK6];
  it("runs only as far down as the thing the address names, and to the Product when it names none", () => {
    expect(placeAt(place, "FEA-8").map((crumb) => crumb.href)).toEqual([PRODUCTS, LANTERN, OUT2, REL2, FEA8].map((crumb) => crumb.href));
    expect(placeAt(place, "TSK-6")).toEqual(place);
    expect(placeAt(place, null)).toEqual([PRODUCTS, LANTERN]);
    // A thing he did not come by: the Product, which the page hangs from.
    expect(placeAt(place, "FEA-9")).toEqual([PRODUCTS, LANTERN]);
  });
  it("is asked of what changed, the history and the side-by-side view, and of no other page", () => {
    expect((["changed", "history", "variations"] as const).map(ofAThing)).toEqual([true, true, true]);
    expect((["measures", "cost", "report", "needs", "leaving", "configure", "product", "feature"] as const).map(ofAThing)).toEqual([false, false, false, false, false, false, false, false]);
    expect(parse("/p/lantern/variations", "?of=FEA-8").thing).toBe("FEA-8");
    expect(parse("/p/lantern/changed", "").thing).toBeNull();
  });
});
