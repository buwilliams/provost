import { render, type ComponentChildren } from "preact";
import { act } from "preact/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { InDetailsRail } from "../src/frame/detailContext";
import { railParent } from "../src/frame/detailLinks";
import { page as brought } from "../src/pages/Brought";
import { page as leaving } from "../src/pages/Leaving";
import { MeasureTab, type Measure } from "../src/pages/Measures";
import { page as outside } from "../src/pages/Outside";
import { page as report } from "../src/pages/Report";
import { parse } from "../src/router";
import { bring, thimblePlace } from "./bring_made_up";
import { measuresRead, reportRead } from "./figures_made_up";
import { leavingRead } from "./leaving_made_up";
import { conversation, FEA8_LINK, kernelOf, reply, say } from "./speak_made_up";

let root: HTMLElement;
const again = vi.fn();
function draw(children: ComponentChildren) {
  act(() => render(<InDetailsRail.Provider value={true}>{children}</InDetailsRail.Provider>, root));
  return [...root.querySelectorAll(".detailGroup a.detailRow")].map(row => row.getAttribute("href"));
}
beforeEach(() => {
  root = document.createElement("div");
  document.body.append(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

describe("Supporting Product menus", () => {
  it("opens Release figures and a single Pace loop on the selected line", () => {
    const data = measuresRead();
    data.pace.loops[0]!.feature = "FEA-9";
    const route = (tab: Measure, tail = "") => parse("/p/lantern", "?v=3&tab=" + tab + tail);
    const show = (tab: Measure, tail = "") => draw(<MeasureTab data={data} tab={tab} route={route(tab, tail)} />);
    expect(show("velocity")).toContain("/p/lantern/r/REL-3?v=3&rail=velocity");
    expect(show("estimate")).toContain("/p/lantern/r/REL-3?v=3&rail=budget");
    const loops = show("pace");
    expect(loops[0]).toBe("/p/lantern?v=3&tab=pace&loop=LOOP-4");
    expect(loops.at(-1)).toBe("/p/lantern?v=3&tab=pace&loop=LOOP-1");
    expect(show("pace", "&loop=LOOP-1")).toEqual(["/p/lantern/f/FEA-9?v=3"]);
    expect(railParent(route("pace", "&loop=LOOP-1"))).toBe("/p/lantern?v=3&tab=pace");
  });

  it("separates the current work, record and spending views", () => {
    const data = leavingRead();
    const show = (query: string) => draw(<leaving.View data={data} route={parse("/p/lantern/leaving", "?v=3" + query)} again={again} />);
    expect(show("")).toContain("/p/lantern/leaving?work=goes&v=3");
    expect(show("&work=goes")).toContain("/machines?machine=here");
    expect(root.querySelectorAll("[data-section]")).toHaveLength(1);
    expect(show("&work=record")).toEqual(["/p/lantern/history?v=3#record"]);
    expect(show("&work=bill")).toContain("/p/lantern/limits?v=3");
  });

  it("keeps original feedback and its reply separate from sending a new submission", () => {
    const calls = kernelOf({});
    const placed = { ...FEA8_LINK, href: FEA8_LINK.href + "?v=3" };
    const talk = conversation([say(2, { line: 3, outside: true, replies: [reply(2, { placed })] })]);
    const show = (query: string) => draw(<outside.View data={{ talk }} route={parse("/p/lantern/outside", "?v=3" + query)} again={again} />);
    expect(show("")).toContain("/p/lantern/outside?say=SAY-2&v=3");
    expect(show("&say=SAY-2")).toContain(placed.href);
    expect([...root.querySelectorAll(".quote")].map(node => node.textContent)).toEqual(["Words 2.", "Reply 2."]);
    expect(root.querySelector("textarea")).toBeNull();
    show("&say=new");
    expect(root.querySelector("textarea")).toBeTruthy();
    expect(root.querySelector(".detailActions button:disabled")).toBeTruthy();
    expect(calls).toHaveLength(0);
  });

  it("opens a report snapshot on the same line and offers a route back", () => {
    const data = reportRead();
    const show = (query: string) => draw(<report.View data={data} route={parse("/p/lantern/report", "?v=3" + query)} again={again} />);
    const rows = show("");
    expect(rows).toContain("/p/lantern/report?at=142&v=3");
    expect(rows).toContain("/p/lantern?v=3&rail=measures");
    expect(root.querySelector(".detailActions .copy")).toBeTruthy();
    expect(show("&at=142")).toContain("/p/lantern/report?v=3");
  });

  it("opens the imported Product's questions, documents and comparison without confirming", () => {
    const calls = kernelOf({});
    const data = thimblePlace(bring());
    const show = (query: string) => draw(<brought.View data={data} route={parse("/p/thimble/brought", query)} again={again} />);
    expect(show("")).toContain("/p/thimble/brought?setup=questions");
    expect(root.querySelector(".detailActions .right")).toBeTruthy();
    expect(show("?setup=questions")).toContain("/p/thimble/needs/ASK-2");
    expect(show("?setup=documents")).toContain("/p/thimble/configure?tab=documents&doc=way%2Fworking.md");
    show("?setup=counts");
    expect(root.querySelector(".differs")).toBeTruthy();
    expect(root.querySelector(".detailActions .right")).toBeNull();
    expect(calls).toHaveLength(0);
  });
});
