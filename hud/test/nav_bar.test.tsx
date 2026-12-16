// Page tabs, the Product navigation and switching lines from a breadcrumb.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { NavBar } from "../src/frame/NavBar";
import { keepTab } from "../src/frame/crumbs";
import type { NavDef } from "../src/frame/page";
import { Shell } from "../src/frame/Shell";
import { TopBar } from "../src/frame/TopBar";
import { parse } from "../src/router";
import { LANTERN, PRODUCTS, banner, frame } from "./frame_made_up";
import { FEA9_THING, LANTERN_THING, mainLine, variation } from "./lines_made_up";
import { productPlace } from "./pages_made_up";
import { conversation, kernelOf } from "./speak_made_up";
import { FEA9_CRUMB } from "./variations_made_up";

let root: HTMLElement;

beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  kernelOf({ "GET /api/conversation": () => conversation([]), "GET /api/place": () => productPlace() });
});

afterEach(async () => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
  await new Promise((done) => setTimeout(done, 0));
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const hrefs = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.getAttribute("href"));
const F = frame([PRODUCTS, LANTERN], { banner: banner() });
const TABS: NavDef["tabs"] = [
  { key: "product", label: "Product" },
  { key: "features", label: "Features", count: 0 },
  { key: "runs", label: "Runs", count: 3, loud: true },
];
const bar = (def: NavDef, search = "") => render(<NavBar def={def} route={parse("/p/lantern", search)} />, root);

describe("the bar belongs to the frame", () => {
  it("keeps local view switches inside the page and out of the Product tab bar", () => {
    const route = parse("/p/lantern", "");
    render(
      <Shell frame={F} live={true} out={null} into={null} route={route} nav={{ def: { tabs: TABS }, route }}>
        <p id="the-page">the page</p>
      </Shell>,
      root,
    );
    const space = root.querySelector("#space")!;
    const order = [...space.children].map((child) => child.id);
    expect(order).toEqual(["", "field"]);
    expect(root.querySelector("#field .main .localViews #navbar")).not.toBeNull();
    expect(root.querySelector("#navbar")!.tagName).toBe("NAV");
    expect(root.querySelector("#navbar")!.getAttribute("aria-label")).toBe("This place");
    render(null, root);
    render(
      <Shell frame={F} live={true} out={null} into={null} route={route}>
        <p>the page</p>
      </Shell>,
      root,
    );
    expect(root.querySelector("#navbar")).toBeNull();
  });
});

describe("the local tabs", () => {
  it("are links that keep the address, the first one bare; the one on view is marked; a count and a dot where given", () => {
    bar({ tabs: TABS }, "?v=4&tab=runs");
    expect(root.querySelector("#navbar .tabs")!.getAttribute("role")).toBe("tablist");
    expect(text('#navbar .tabs a[role="tab"]')).toEqual(["Product", "Features", "Runs3, something here needs a look"]);
    expect(hrefs("#navbar .tabs a")).toEqual(["/p/lantern?v=4", "/p/lantern?v=4&tab=features", "/p/lantern?v=4&tab=runs"]);
    expect([...root.querySelectorAll("#navbar .tabs a")].map((a) => [a.className, a.getAttribute("aria-selected")])).toEqual([
      ["", "false"],
      ["", "false"],
      ["on", "true"],
    ]);
    // A count of none is not drawn; the dot is on the tab that asked for it only.
    expect(text("#navbar .tabs a .n")).toEqual(["3"]);
    expect(root.querySelectorAll("#navbar .tabs a .dot").length).toBe(1);
    expect(root.querySelector("#navbar .tabs a:last-child .dot")).not.toBeNull();
  });

  it("a tab the page does not have opens the first", () => {
    bar({ tabs: TABS }, "?tab=zzz");
    expect(text("#navbar .tabs a.on")).toEqual(["Product"]);
  });

  it("a page whose bare address may open another tab names the first tab too, and may give the address the links are made from", () => {
    bar({ tabs: TABS, named: true, address: "/p/lantern/changed?tab=features" });
    expect(hrefs("#navbar .tabs a")).toEqual(["/p/lantern/changed?tab=product", "/p/lantern/changed?tab=features", "/p/lantern/changed?tab=runs"]);
    expect(text("#navbar .tabs a.on")).toEqual(["Features"]);
  });
});

describe("switching lines in a breadcrumb", () => {
  const main = mainLine();
  const a = variation(4, "A", LANTERN_THING, "a darker reading room");
  const b = variation(5, "B", LANTERN_THING, "a paper-white reading room");

  function open(lines: typeof main[], search: string) {
    const route = parse("/p/lantern", search);
    const current = lines.find(line => line.in_view)!;
    const def: NavDef = { tabs: [{ key: "product", label: "Overview" }], lines: { lines, of: null } };
    render(
      <Shell frame={{ ...F, in_view: current, line: current.n }} live out={null} into={null} route={route} nav={{ def, route }}>
        <p id="the-page">the page</p>
      </Shell>,
      root,
    );
    const button = root.querySelector<HTMLElement>('.jump summary[aria-label="Jump from Lantern"]')!;
    expect(button.getAttribute("aria-expanded")).toBe("false");
    button.click();
    return button;
  }

  it("keeps the tab only when the link switches lines on the same page", async () => {
    open([main, a, b], "?tab=deploy");
    await vi.waitFor(() => expect(hrefs(".jump .nearby a")).toEqual(["/p/lantern?tab=deploy", "/p/lantern?v=4&tab=deploy", "/p/lantern?v=5&tab=deploy"]));
    const here = "/p/lantern?tab=deploy";
    expect(keepTab("/p/lantern/variations", here)).toBe("/p/lantern/variations");
    expect(keepTab("/p/lantern?tab=runs", here)).toBe("/p/lantern?tab=runs");
    expect(keepTab(a.href, "/p/lantern")).toBe(a.href);
  });

  it("lists active lines by name, marks the current one and closes the menu with Escape", async () => {
    const button = open([{ ...main, in_view: false }, { ...a, in_view: true }, b], "?v=4");
    await vi.waitFor(() => expect(button.getAttribute("aria-expanded")).toBe("true"));
    expect(text(".jump .nearby a")).toEqual(["Main line", "Variation A", "Variation B"]);
    expect(text(".jump .nearby a[aria-current]")).toEqual(["Variation A"]);
    expect(hrefs(".jump .nearby a")).toEqual([main.href, a.href, b.href]);
    expect(root.querySelector(".productnav a[href='/p/lantern/variations?v=4']")?.textContent).toBe("Variations");
    expect(root.querySelector("button.newvar, .variationsPanel")).toBeNull();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await vi.waitFor(() => expect(root.querySelector(".jumpPanel")).toBeNull());
    expect(button.getAttribute("aria-expanded")).toBe("false");
  });

  it("returns to the same Feature on its Product variation when both lines are called A", async () => {
    const base = variation(2, "A", LANTERN_THING, "a quieter reading room");
    const own = variation(4, "A", FEA9_THING, "a new invitation", {
      in_view: true,
      made_from: { main: false, line: base.n, letter: base.letter, change: 140 },
    });
    const at = frame([PRODUCTS, LANTERN, FEA9_CRUMB], { line: own.n, in_view: own });
    const route = parse(FEA9_CRUMB.href, "?v=4&tab=tasks");
    render(<TopBar live frame={at} route={route} lines={{ lines: [base, own], of: "FEA-9" }} />, root);
    root.querySelector<HTMLElement>('.jump summary[aria-label="Jump from FEA-9"]')!.click();
    const choices = '.jump [aria-label="Switch variation"] a';
    await vi.waitFor(() => expect(hrefs(choices)).toEqual(["/p/lantern/f/FEA-9?v=2&tab=tasks", "/p/lantern/f/FEA-9?v=4&tab=tasks"]));
    expect(text(choices)[0]).toMatch(/Product.*A/);
    expect(text(choices + "[aria-current]")).toEqual(["Variation A"]);
  });

  it("keeps every live line reachable in larger sets", async () => {
    const c = variation(6, "C", LANTERN_THING, "a third");
    open([main, a, b, c], "");
    await vi.waitFor(() => expect(hrefs(".jump .nearby a")).toEqual([main.href, a.href, b.href, c.href]));
  });

  it("offers the Variations tab even before the first variation is created", async () => {
    open([main], "");
    await vi.waitFor(() => expect(root.querySelector(".jumpPanel a[href='/p/lantern/variations']")?.textContent).toBe("Variations"));
    expect(root.querySelector(".productnav a[href='/p/lantern/variations']")?.textContent).toBe("Variations");
    expect(root.querySelector(".jump .nearby, .variationsPanel, button.newvar")).toBeNull();
  });
});
