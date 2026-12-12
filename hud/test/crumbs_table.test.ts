// The breadcrumb, route by route: every part is a link going back, the last is where he is, and the line in view
// (`?v=`) is kept on every part. A run reads "Products › Lantern › Runs › RUN-7", as he wrote it (item 247).

import { describe, expect, it } from "vitest";
import type { Crumb, Frame } from "../src/api";
import { crumbsOf, placeOf } from "../src/frame/crumbs";
import { parse } from "../src/router";
import { banner, frame, LANTERN, PRODUCTS } from "./frame_made_up";
import { FEA9_THING, variation } from "./lines_made_up";

const OUT2: Crumb = { stop: "outcome", id: "OUT-2", name: "Sharing", href: "/p/lantern/o/OUT-2" };
const OUT3: Crumb = { stop: "outcome", id: "OUT-3", name: "Offline", href: "/p/lantern/o/OUT-3" };
const REL2: Crumb = { stop: "release", id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" };
const FEA9: Crumb = { stop: "feature", id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" };
const TSK9: Crumb = { stop: "task", id: "TSK-9", name: "The reader's name on the link", href: "/p/lantern/t/TSK-9" };
const THIMBLE: Crumb = { stop: "product", id: "thimble", name: "Thimble", href: "/p/thimble" };
const DEEP = [PRODUCTS, LANTERN, OUT2, REL2, FEA9];

const at = (address: string) => {
  const [path, query] = address.split("?");
  return parse(path!, query !== undefined ? "?" + query : "");
};
/** The parts as he reads them, and where each goes. */
const shown = (f: Frame, address: string, title: string | null = null) => crumbsOf(f, at(address), title).map((part) => part.label + (part.line !== null ? " · " + part.line : "") + " " + part.href);
const read = (f: Frame, address: string) => crumbsOf(f, at(address)).map((part) => part.label).join(" › ");

describe("the breadcrumb's table", () => {
  it("the six levels: the kernel's path, each stop to its first tab", () => {
    expect(read(frame([PRODUCTS]), "/")).toBe("Products");
    expect(shown(frame([PRODUCTS, LANTERN]), "/p/lantern")).toEqual(["Products /", "Lantern /p/lantern"]);
    expect(read(frame([PRODUCTS, LANTERN, OUT3]), "/p/lantern/o/OUT-3")).toBe("Products › Lantern › OUT-3");
    expect(read(frame([PRODUCTS, LANTERN, REL2]), "/p/lantern/r/REL-2")).toBe("Products › Lantern › REL-2");
    expect(shown(frame(DEEP), "/p/lantern/f/FEA-9")).toEqual(["Products /", "Lantern /p/lantern", "OUT-2 /p/lantern/o/OUT-2", "REL-2 /p/lantern/r/REL-2", "FEA-9 /p/lantern/f/FEA-9"]);
    expect(read(frame([...DEEP, TSK9]), "/p/lantern/t/TSK-9")).toBe("Products › Lantern › OUT-2 › REL-2 › FEA-9 › TSK-9");
  });

  it("a tab other than the first is the last part, and the level before it goes back to its first tab", () => {
    for (const [tab, label] of [["outcomes", "Outcomes"], ["releases", "Releases"], ["features", "Features"], ["runs", "Runs"]] as const) {
      expect(shown(frame([PRODUCTS, LANTERN]), "/p/lantern?tab=" + tab)).toEqual(["Products /", "Lantern /p/lantern", label + " /p/lantern?tab=" + tab]);
    }
    expect(read(frame([PRODUCTS, LANTERN, OUT3]), "/p/lantern/o/OUT-3?tab=features")).toBe("Products › Lantern › OUT-3 › Features");
    expect(read(frame([PRODUCTS, LANTERN, OUT3]), "/p/lantern/o/OUT-3?tab=runs")).toBe("Products › Lantern › OUT-3 › Runs");
    expect(read(frame([PRODUCTS, LANTERN, REL2]), "/p/lantern/r/REL-2?tab=features")).toBe("Products › Lantern › REL-2 › Features");
    expect(read(frame([PRODUCTS, LANTERN, REL2]), "/p/lantern/r/REL-2?tab=runs")).toBe("Products › Lantern › REL-2 › Runs");
    expect(read(frame(DEEP), "/p/lantern/f/FEA-9?tab=tasks")).toBe("Products › Lantern › OUT-2 › REL-2 › FEA-9 › Tasks");
    expect(read(frame(DEEP), "/p/lantern/f/FEA-9?tab=runs")).toBe("Products › Lantern › OUT-2 › REL-2 › FEA-9 › Runs");
    expect(shown(frame([...DEEP, TSK9]), "/p/lantern/t/TSK-9?tab=runs").slice(-2)).toEqual(["TSK-9 /p/lantern/t/TSK-9", "Runs /p/lantern/t/TSK-9?tab=runs"]);
    // The first tab by its own name, and a tab the level has not, add no part.
    expect(read(frame([PRODUCTS, LANTERN]), "/p/lantern?tab=product")).toBe("Products › Lantern");
    expect(read(frame([PRODUCTS, LANTERN]), "/p/lantern?tab=tasks")).toBe("Products › Lantern › Tasks");
    expect(read(frame([...DEEP, TSK9]), "/p/lantern/t/TSK-9?tab=features")).toBe("Products › Lantern › OUT-2 › REL-2 › FEA-9 › TSK-9");
  });

  it("a run or a session always reads Products › Product › Runs › RUN-n, however it was reached", () => {
    // The frame of a run's page holds the place he came from; the breadcrumb does not follow it.
    expect(shown(frame(DEEP), "/p/lantern/run/RUN-7")).toEqual(["Products /", "Lantern /p/lantern", "Runs /p/lantern?tab=runs", "RUN-7 /p/lantern/run/RUN-7"]);
    expect(shown(frame([PRODUCTS, LANTERN]), "/p/lantern/terminal/RUN-10")).toEqual(["Products /", "Lantern /p/lantern", "Runs /p/lantern?tab=runs", "RUN-10 /p/lantern/terminal/RUN-10"]);
    expect(crumbsOf(frame(DEEP), at("/p/lantern/run/RUN-7")).at(-1)?.title).toBe("A run, and its technical detail");
  });

  it("the pages about the whole Product hang under the Product, not under the place he last stood", () => {
    const rows: [string, string][] = [
      ["/p/lantern/changed", "Change details"],
      ["/p/lantern/history", "Activity"],
      ["/p/lantern/variations", "Variations"],
    ];
    for (const [address, label] of rows) expect(shown(frame(DEEP), address), address).toEqual(["Products /", "Lantern /p/lantern", label + " " + address]);
    expect(read(frame(DEEP), "/p/lantern/outside")).toBe("Products › Lantern › Activity › From outside");
    expect(read(frame(DEEP), "/p/lantern/report")).toBe("Products › Lantern › Activity › Report");
    expect(read(frame(DEEP), "/p/lantern/leaving")).toBe("Products › Lantern › Settings › Unattended work");
    expect(read(frame(DEEP), "/p/lantern/limits")).toBe("Products › Lantern › Settings › Cost and limits › Edit limits");
    expect(read(frame(DEEP), "/p/lantern/cost")).toBe("Products › Lantern › Settings › Cost and limits › Record a bill");
    expect(shown(frame([PRODUCTS, THIMBLE]), "/p/thimble/brought")).toEqual(["Products /", "Thimble /p/thimble", "What Provost made of it /p/thimble/brought"]);
  });

  it("the four tabs the banner's cells open are tabs of the Product, a part after it (item 273)", () => {
    const atProduct = frame([PRODUCTS, LANTERN]);
    expect(shown(atProduct, "/p/lantern?tab=velocity")).toEqual(["Products /", "Lantern /p/lantern", "Velocity /p/lantern?tab=velocity"]);
    expect(read(atProduct, "/p/lantern?tab=pace")).toBe("Products › Lantern › Pace");
    expect(read(atProduct, "/p/lantern?tab=estimate")).toBe("Products › Lantern › Estimate");
    expect(shown(atProduct, "/p/lantern?tab=needs")).toEqual(["Products /", "Lantern /p/lantern", "Needs you /p/lantern?tab=needs"]);
    expect(crumbsOf(atProduct, at("/p/lantern?tab=needs")).at(-1)?.tab).toBe(true);
  });

  it("one thing that needs him stands under the Product's Needs you tab, the question as its hover", () => {
    expect(shown(frame(DEEP), "/p/lantern/needs/ASK-1", "needs you: sort by title or by date added?")).toEqual(["Products /", "Lantern /p/lantern", "Needs you /p/lantern?tab=needs", "ASK-1 /p/lantern/needs/ASK-1"]);
    expect(crumbsOf(frame(DEEP), at("/p/lantern/needs/ASK-1"), "needs you: sort by title or by date added?").at(-1)?.title).toBe("needs you: sort by title or by date added?");
  });

  it("the pages about one thing hang under that thing: by his path where he came by it, by its own address where he did not", () => {
    expect(shown(frame(DEEP), "/p/lantern/changed?thing=FEA-9")).toEqual(["Products /", "Lantern /p/lantern", "OUT-2 /p/lantern/o/OUT-2", "REL-2 /p/lantern/r/REL-2", "FEA-9 /p/lantern/f/FEA-9", "Change details /p/lantern/changed?thing=FEA-9"]);
    expect(read(frame(DEEP), "/p/lantern/history?thing=FEA-9")).toBe("Products › Lantern › OUT-2 › REL-2 › FEA-9 › Activity");
    expect(read(frame(DEEP), "/p/lantern/variations?of=FEA-9")).toBe("Products › Lantern › OUT-2 › REL-2 › FEA-9 › Variations");
    // A thing higher on his path: only as far down as it.
    expect(read(frame(DEEP), "/p/lantern/history?thing=REL-2")).toBe("Products › Lantern › OUT-2 › REL-2 › Activity");
    // A pasted link, with no place kept: the thing is still a part, and goes to its page.
    expect(shown(frame([PRODUCTS, LANTERN]), "/p/lantern/history?thing=FEA-9")).toEqual(["Products /", "Lantern /p/lantern", "FEA-9 /p/lantern/f/FEA-9", "Activity /p/lantern/history?thing=FEA-9"]);
    expect(shown(frame([PRODUCTS, LANTERN]), "/p/lantern/changed?thing=TSK-9").at(-2)).toBe("TSK-9 /p/lantern/t/TSK-9");
    // What is no thing with a page of its own adds no part.
    expect(read(frame([PRODUCTS, LANTERN]), "/p/lantern/history?thing=RUN-7")).toBe("Products › Lantern › Activity");
  });

  it("puts editors under their records and configuration pages under Settings", () => {
    expect(shown(frame(DEEP), "/p/lantern/configure?tab=releases&record=REL-2")).toEqual(["Products /", "Lantern /p/lantern", "Releases /p/lantern?tab=releases", "REL-2 /p/lantern/r/REL-2", "Change /p/lantern/configure?tab=releases&record=REL-2"]);
    expect(read(frame(DEEP), "/p/lantern/configure?tab=stands")).toBe("Products › Lantern › Settings › Standing instructions");
    expect(read(frame(DEEP), "/p/lantern/configure?tab=documents")).toBe("Products › Lantern › Settings › Documents");
    expect(read(frame(DEEP), "/p/lantern/configure?tab=budget")).toBe("Products › Lantern › Settings › Budget and dates");
  });

  it("the tabs of a page that is not a level are a part after the page, and the page goes back to its first tab", () => {
    expect(shown(frame(DEEP), "/p/lantern/cost?tab=budgets")).toEqual(["Products /", "Lantern /p/lantern", "Settings /p/lantern?tab=settings", "Cost and limits /p/lantern/cost?tab=comes", "Budget balances /p/lantern/cost?tab=budgets"]);
    expect(read(frame(DEEP), "/p/lantern/cost?tab=comes")).toBe("Products › Lantern › Settings › Cost and limits");
    expect(read(frame(DEEP), "/p/lantern/cost?tab=machines")).toBe("Products › Lantern › Settings › Cost and limits › Machines");
    expect(read(frame(DEEP), "/p/lantern/changed?tab=management")).toBe("Products › Lantern › Change details › Plan");
    // About one thing, the page's part is still about that thing; a change open on the tab is left behind.
    expect(shown(frame(DEEP), "/p/lantern/changed?thing=FEA-9&tab=management&change=41").slice(-3)).toEqual(["FEA-9 /p/lantern/f/FEA-9", "Change details /p/lantern/changed?thing=FEA-9", "Plan /p/lantern/changed?thing=FEA-9&tab=management&change=41"]);
    // The first tab by its own name, and a tab the page has not, add no part.
    expect(read(frame(DEEP), "/p/lantern/cost?tab=last")).toBe("Products › Lantern › Settings › Cost and limits › Record a bill");
    expect(read(frame(DEEP), "/p/lantern/cost?tab=pace")).toBe("Products › Lantern › Settings › Cost and limits › Record a bill");
    expect(placeOf(crumbsOf(frame(DEEP), at("/p/lantern/cost?tab=budgets")))).toBe("Budget balances");
  });

  it("a run's tabs after its first are a part after RUN-n", () => {
    expect(shown(frame(DEEP), "/p/lantern/run/RUN-7?tab=package")).toEqual(["Products /", "Lantern /p/lantern", "Runs /p/lantern?tab=runs", "RUN-7 /p/lantern/run/RUN-7", "Package /p/lantern/run/RUN-7?tab=package"]);
    expect(read(frame(DEEP), "/p/lantern/run/RUN-7?tab=commands")).toBe("Products › Lantern › Runs › RUN-7 › Commands");
    expect(read(frame(DEEP), "/p/lantern/run/RUN-7?tab=run")).toBe("Products › Lantern › Runs › RUN-7");
    expect(read(frame(DEEP), "/p/lantern/terminal/RUN-10?tab=package")).toBe("Products › Lantern › Runs › RUN-10");
    expect(placeOf(crumbsOf(frame(DEEP), at("/p/lantern/run/RUN-7?tab=package")))).toBe("RUN-7");
  });

  it("what belongs to no one Product stands under Products", () => {
    expect(shown(frame([PRODUCTS]), "/tokens")).toEqual(["Products /", "Tokens /tokens"]);
    expect(read(frame([PRODUCTS]), "/machines")).toBe("Products › Machines");
    expect(read(frame([PRODUCTS]), "/terminals")).toBe("Products › Coding agent sessions");
  });

  it("a thing that is not found says so after the Product, or after Products where there is none", () => {
    expect(read(frame([PRODUCTS, LANTERN]), "/p/lantern/f/FEA-999x")).toBe("Products › Lantern › Not found");
    expect(read(frame([PRODUCTS]), "/nowhere")).toBe("Products › Not found");
  });

  it("names the Product from the banner where the frame's path does not reach it", () => {
    const b = banner();
    const f = frame([PRODUCTS], { banner: { ...b, product: { ...b.product, id: "thimble", name: "Thimble", href: "/p/thimble" } } });
    expect(shown(f, "/p/thimble/brought")).toEqual(["Products /", "Thimble /p/thimble", "What Provost made of it /p/thimble/brought"]);
  });

  it("keeps the line in view on every part, and says the variation after the thing it is of", () => {
    const v = (crumb: Crumb): Crumb => ({ ...crumb, href: crumb.href + "?v=4" });
    const path = [PRODUCTS, v(LANTERN), v(OUT2), v(REL2), v(FEA9)];
    const f = frame(path, { line: 4, in_view: variation(4, "A", FEA9_THING, "Fold each list to one line", { in_view: true }) });
    expect(shown(f, "/p/lantern/f/FEA-9?v=4")).toEqual(["Products /", "Lantern /p/lantern?v=4", "OUT-2 /p/lantern/o/OUT-2?v=4", "REL-2 /p/lantern/r/REL-2?v=4", "FEA-9 · A /p/lantern/f/FEA-9?v=4"]);
    expect(shown(f, "/p/lantern/f/FEA-9?v=4&tab=runs").at(-1)).toBe("Runs /p/lantern/f/FEA-9?v=4&tab=runs");
    expect(shown(f, "/p/lantern/run/RUN-7?v=4")).toEqual(["Products /", "Lantern /p/lantern?v=4", "Runs /p/lantern?v=4&tab=runs", "RUN-7 /p/lantern/run/RUN-7?v=4"]);
    expect(shown(f, "/p/lantern/needs/ASK-1?v=4").slice(1, 3)).toEqual(["Lantern /p/lantern?v=4", "Needs you /p/lantern?v=4&tab=needs"]);
    expect(shown(f, "/p/lantern/configure?v=4&tab=budget").slice(1, 3)).toEqual(["Lantern /p/lantern?v=4", "Settings /p/lantern?v=4&tab=settings"]);
    expect(shown(frame([PRODUCTS, v(LANTERN)]), "/p/lantern/history?thing=FEA-9&v=4").at(-2)).toBe("FEA-9 /p/lantern/f/FEA-9?v=4");
    // A path that came without the line (a run's page read on its own) is given it: no part drops him to the main line.
    expect(shown(frame([PRODUCTS, LANTERN, FEA9]), "/p/lantern/run/RUN-7?v=4")).toEqual(["Products /", "Lantern /p/lantern?v=4", "Runs /p/lantern?tab=runs&v=4", "RUN-7 /p/lantern/run/RUN-7?v=4"]);
    expect(shown(frame([PRODUCTS, LANTERN]), "/p/lantern/history?thing=FEA-9&v=4").slice(1)).toEqual(["Lantern /p/lantern?v=4", "FEA-9 /p/lantern/f/FEA-9?v=4", "Activity /p/lantern/history?thing=FEA-9&v=4"]);
  });

  it("with no address, is the kernel's path alone; and the place of the Menu's 'Here' is the last part that is no tab", () => {
    expect(crumbsOf(frame(DEEP), null).map((part) => part.label)).toEqual(["Products", "Lantern", "OUT-2", "REL-2", "FEA-9"]);
    expect(placeOf(crumbsOf(frame(DEEP), at("/p/lantern/f/FEA-9?tab=runs")))).toBe("FEA-9");
    expect(placeOf(crumbsOf(frame([PRODUCTS, LANTERN]), at("/p/lantern")))).toBe("Lantern");
    expect(placeOf(crumbsOf(frame([PRODUCTS]), at("/terminals")))).toBe("Coding agent sessions");
    expect(placeOf([])).toBeNull();
  });
});
