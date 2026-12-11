// The navigation bar (item 262, point 3): the tabs and the variations are one bar of the frame, directly under the
// banner and above the content, not parts floating in the page. A page gives what stands in it with `PageDef.nav`.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { NavBar, keepTab } from "../src/frame/NavBar";
import type { NavDef } from "../src/frame/page";
import { Shell } from "../src/frame/Shell";
import { parse } from "../src/router";
import { LANTERN, PRODUCTS, banner, frame } from "./frame_made_up";
import { LANTERN_THING, mainLine, variation } from "./lines_made_up";

let root: HTMLElement;

beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});

afterEach(async () => {
  render(null, root);
  root.remove();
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
const bar = (def: NavDef, search = "") => render(<NavBar def={def} route={parse("/p/lantern", search)} frame={F} />, root);

describe("the bar belongs to the frame", () => {
  it("is mounted between the banner and the content, outside what scrolls, and only where the page gives one", () => {
    const route = parse("/p/lantern", "");
    render(
      <Shell frame={F} live={true} out={null} into={null} route={route} nav={{ def: { tabs: TABS }, route }}>
        <p id="the-page">the page</p>
      </Shell>,
      root,
    );
    const space = root.querySelector("#space")!;
    const order = [...space.children].map((child) => child.id);
    expect(order.slice(order.indexOf("banner"))).toEqual(["banner", "navbar", "field"]);
    expect(root.querySelector("#field #navbar, .main #navbar")).toBeNull();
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

describe("the tabs, at the bar's left", () => {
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

describe("the variations, at the bar's right", () => {
  const main = mainLine();
  const a = variation(4, "A", LANTERN_THING, "a darker reading room");
  const b = variation(5, "B", LANTERN_THING, "a paper-white reading room");

  it("a page with no variations of its own has nothing there on the main line", () => {
    bar({ tabs: TABS });
    expect(root.querySelector("#navbar .lines")).toBeNull();
    expect([...root.querySelector("#navbar")!.children].map((child) => child.className)).toEqual(["tabs"]);
  });

  it("keeps the tab he is reading when he chooses another line in the switch", () => {
    // On the Deploy tab the bars are those of the line in view: choosing A shows A's bars, not the Product tab.
    window.history.replaceState(null, "", "/p/lantern?tab=deploy");
    bar({ tabs: TABS, lines: { lines: [main, a, b], of: null, locked: false } }, "?tab=deploy");
    expect(hrefs("#navbar .switch a")).toEqual([keepTab(main.href), keepTab(a.href), keepTab(b.href)]);
    expect(hrefs("#navbar .switch a").every((href) => new URLSearchParams(href!.split("?")[1]).get("tab") === "deploy")).toBe(true);
    expect(new URLSearchParams(keepTab(a.href).split("?")[1]).get("v")).toBe(String(a.n));
    // An address of another page, or one that names its own tab, is left as it is; and with no tab, nothing is added.
    expect([keepTab("/p/lantern/variations"), keepTab("/p/lantern?tab=runs")]).toEqual(["/p/lantern/variations", "/p/lantern?tab=runs"]);
    window.history.replaceState(null, "", "/p/lantern");
    expect(keepTab(a.href)).toBe(a.href);
    window.history.replaceState(null, "", "/");
  });

  it("holds the switch, Compare and '+ New variation', and nothing else", () => {
    bar({ tabs: TABS, lines: { lines: [main, a, b], of: null, locked: false } });
    expect([...root.querySelector("#navbar")!.children].map((child) => child.className)).toEqual(["tabs", "lines"]);
    expect([...root.querySelector("#navbar .lines")!.children].map((child) => child.className)).toEqual(["switch", "pick", "compare", "newvar"]);
    expect(text("#navbar .switch a")).toEqual(["Main line", "A", "B"]);
    expect(text("#navbar a.compare")).toEqual(["Compare"]);
    const make = root.querySelector("#navbar button.newvar")!;
    expect([make.getAttribute("aria-label"), make.getAttribute("aria-expanded")]).toEqual(["New variation", "false"]);
  });

  it("where the bar is narrow the switch is one button that lists the lines by their full names, and Esc closes the list", async () => {
    bar({ tabs: TABS, lines: { lines: [{ ...main, in_view: false }, { ...a, in_view: true }, b], of: null, locked: false } });
    const picked = root.querySelector<HTMLButtonElement>("#navbar .pick button.picked")!;
    expect(picked.textContent!.replace(/\s+/g, " ").trim()).toBe("Variation A ▾");
    expect([picked.getAttribute("aria-haspopup"), picked.getAttribute("aria-expanded")]).toEqual(["true", "false"]);
    expect(root.querySelector("#navbar .pick .list")).toBeNull();
    picked.click();
    await vi.waitFor(() => expect(root.querySelector("#navbar .pick .list")).not.toBeNull());
    expect(picked.getAttribute("aria-expanded")).toBe("true");
    expect(text("#navbar .pick .list a b")).toEqual(["Main line", "Variation A", "Variation B", "Compare side by side"]);
    expect(text("#navbar .pick .list a.on b")).toEqual(["Variation A"]);
    expect(hrefs("#navbar .pick .list a").slice(0, 3)).toEqual([main.href, a.href, b.href]);
    await vi.waitFor(() => {
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
      expect(root.querySelector("#navbar .pick .list")).toBeNull();
    });
  });

  it("more than three lines are the one button at any width", () => {
    const c = variation(6, "C", LANTERN_THING, "a third");
    bar({ tabs: TABS, lines: { lines: [main, a, b, c], of: null, locked: false } });
    expect(root.querySelector("#navbar .lines")!.className).toBe("lines many");
    bar({ tabs: TABS, lines: { lines: [main, a, b], of: null, locked: false } });
    expect(root.querySelector("#navbar .lines")!.className).toBe("lines");
  });

  it("offers no new variation where the Product can only be read", () => {
    bar({ tabs: TABS, lines: { lines: [main, a], of: null, locked: true } });
    expect(root.querySelector("#navbar button.newvar")).toBeNull();
    expect(text("#navbar .switch a")).toEqual(["Main line", "A"]);
  });
});
