// The frame names the line in view: the breadcrumb, the rail's stop, "About" on the right, and, for a Product's
// variation, the banner. And no page tests a line's number against 1 any more. Made-up data only.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Crumb } from "../src/api";
import { crumbLine, lineName, lineWords, variationInView } from "../src/frame/page";
import { Shell } from "../src/frame/Shell";
import { parse } from "../src/router";
import { banner, frame, LANTERN, OUT2, PRODUCTS, REL2 } from "./frame_made_up";
import { FEA9_THING, LANTERN_THING, mainLine, variation } from "./lines_made_up";
import { conversation, kernelOf, until } from "./speak_made_up";

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const hrefs = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.getAttribute("href"));

const v = (href: string, n: number) => href + "?v=" + n;
const FEA9 = { stop: "feature" as const, id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" };
const TSK8 = { stop: "task" as const, id: "TSK-8", name: "The reader's name on the link", href: "/p/lantern/t/TSK-8" };
const A_OF_FEA9 = variation(4, "A", FEA9_THING, "Fold each list to one line", { in_view: true });
const A_OF_LANTERN = variation(2, "A", LANTERN_THING, "Try the list as a week planner.", { in_view: true });

/** The path as the kernel gives it with a line in view: every address carries it. */
const inLine = (n: number, ...crumbs: Crumb[]): Crumb[] => [PRODUCTS, ...crumbs.map((crumb) => ({ ...crumb, href: v(crumb.href, n) }))];

async function draw(f: ReturnType<typeof frame>, address: [string, string]): Promise<void> {
  kernelOf({ "GET /api/conversation": () => conversation([]) });
  render(
    <Shell frame={f} live={true} out={null} into={null} route={parse(address[0], address[1])}>
      <p>the page</p>
    </Shell>,
    root,
  );
  await until("the rail has read", () => root.querySelector("#talk .hint") !== null && !text("#talk .hint")[0]!.startsWith("Reading"));
}

describe("the frame, with a variation in view", () => {
  it("names a Feature's variation at the Feature: in the breadcrumb, under the rail's stop, and in About", async () => {
    const f = frame(inLine(4, LANTERN, OUT2, REL2, FEA9), { line: 4, in_view: A_OF_FEA9 });
    await draw(f, ["/p/lantern/f/FEA-9", "?v=4"]);
    expect(text(".crumbs a")).toEqual(["Products", "Lantern", "OUT-2", "REL-2", "FEA-9 · A"]);
    // The breadcrumb and the rail keep the line in view as he moves: the addresses are the kernel's, with v.
    expect(hrefs(".crumbs a")).toEqual(["/", "/p/lantern?v=4", "/p/lantern/o/OUT-2?v=4", "/p/lantern/r/REL-2?v=4", "/p/lantern/f/FEA-9?v=4"]);
    expect(text("#stops li.here em")).toEqual(["FEA-9 · A"]);
    expect(text("#stops li.passed em")).toEqual(["All Products", "Lantern", "OUT-2", "REL-2"]);
    expect(hrefs("#stops li.passed a.s")).toEqual(["/", "/p/lantern?v=4", "/p/lantern/o/OUT-2?v=4", "/p/lantern/r/REL-2?v=4"]);
    expect(text("#talk .lvb .l1")).toEqual(["AboutFEA-9 · A"]);
    expect(text("#talk .lvb .l2")).toEqual(["the Feature · selected for you"]);
    // The banner is the base line's, and says nothing more.
    expect(text("#banner .subj .name")).toEqual(["Lantern"]);
    expect(root.querySelector("#banner .of-line")).toBeNull();
  });

  it("holds below the thing: at a Task of the Feature, the Feature's stop carries the letter and About says where the Task is", async () => {
    const f = frame(inLine(4, LANTERN, OUT2, REL2, FEA9, TSK8), { line: 4, in_view: { ...A_OF_FEA9, href: "/p/lantern/f/FEA-9?v=4" } });
    await draw(f, ["/p/lantern/t/TSK-8", "?v=4&f=FEA-9"]);
    expect(text(".crumbs a")).toEqual(["Products", "Lantern", "OUT-2", "REL-2", "FEA-9 · A", "TSK-8"]);
    expect(text("#stops li.here em")).toEqual(["TSK-8"]);
    expect(text("#talk .lvb .l1")).toEqual(["AboutTSK-8"]);
    expect(text("#talk .lvb .l2")).toEqual(["the Task · in FEA-9 A · selected for you"]);
  });

  it("names a Product's variation at the Product, and the banner says whose figures it shows", async () => {
    const f = frame(inLine(2, LANTERN, OUT2), { line: 2, in_view: { ...A_OF_LANTERN, href: "/p/lantern?v=2" }, banner: banner({ of_line: { n: 2, main: false, letter: "A" } }) });
    await draw(f, ["/p/lantern/o/OUT-2", "?v=2"]);
    expect(text(".crumbs a")).toEqual(["Products", "Lantern · A", "OUT-2"]);
    expect(text("#stops li.passed em")).toEqual(["All Products", "Lantern · A"]);
    expect(text("#banner .subj .name")).toEqual(["Lanternvariation A"]);
    expect(root.querySelector("#banner .of-line")!.getAttribute("title")).toBe("These are the figures of variation A of Lantern.");
    expect(text("#talk .lvb .l2")).toEqual(["the Outcome · in Lantern A · selected for you"]);
  });

  it("names both where a Feature's variation was made from a variation of the Product", () => {
    const nested = variation(9, "B", FEA9_THING, "One table", { in_view: true, made_from: { line: 2, change: 140, letter: "A", main: false } });
    const f = frame(inLine(9, LANTERN, FEA9), { line: 9, in_view: nested });
    expect(f.path.map((crumb) => crumbLine(f, crumb))).toEqual([null, "A", "B"]);
  });

  it("names nothing on the main line and at the glance", async () => {
    const f = frame([PRODUCTS, LANTERN, OUT2, REL2, FEA9]);
    await draw(f, ["/p/lantern/f/FEA-9", ""]);
    expect(text(".crumbs a")).toEqual(["Products", "Lantern", "OUT-2", "REL-2", "FEA-9"]);
    expect(text("#stops li.here em")).toEqual(["FEA-9"]);
    expect(text("#talk .lvb .l1")).toEqual(["AboutFEA-9"]);
    expect(root.querySelector("#banner .of-line")).toBeNull();
    expect(variationInView(f)).toBeNull();
    expect(variationInView(frame([PRODUCTS]))).toBeNull();
    expect(variationInView(null)).toBeNull();
  });
});

describe("a line in words", () => {
  it("is the main line, a variation by its letter, or the earlier main line", () => {
    expect(lineName({ main: true, letter: null })).toBe("the main line");
    expect(lineName({ main: false, letter: "B" })).toBe("variation B");
    // A line that began as the main line and is not it now: he chose a variation of the Product.
    expect(lineName({ main: false, letter: null })).toBe("the earlier main line");
  });

  it("on a row known only by its line's number: nothing on the main line, the letter of the line in view, the number otherwise", () => {
    const main = frame([PRODUCTS, LANTERN]);
    expect(lineWords(1, main)).toBeNull();
    expect(lineWords(4, main)).toBe("line 4");
    const inA = frame([PRODUCTS, LANTERN, FEA9], { line: 4, in_view: A_OF_FEA9 });
    expect(lineWords(4, inA)).toBe("variation A");
    // The line it was made from is the main line: nothing is said of a row on it.
    expect(lineWords(1, inA)).toBeNull();
    expect(lineWords(5, inA)).toBe("line 5");
    // After he chose a variation of the Product, the main line is no longer line 1.
    const chosen = frame([PRODUCTS, LANTERN], { line: 2, in_view: mainLine("/p/lantern", { n: 2, letter: "A", of: LANTERN_THING }) });
    expect(lineWords(2, chosen)).toBeNull();
    expect(lineWords(1, chosen)).toBe("line 1");
  });
});

describe("the HUD's own code", () => {
  it("nowhere tests a line's number against 1: the frame's in_view says whether a variation is in view", () => {
    const src = join(dirname(fileURLToPath(import.meta.url)), "..", "src");
    const files = (readdirSync(src, { recursive: true }) as string[]).filter((name) => /\.tsx?$/.test(name));
    expect(files.length).toBeGreaterThan(40);
    const found = files.filter((name) => /line\s*[!=]==?\s*1\b/.test(readFileSync(join(src, name), "utf8")));
    expect(found).toEqual([]);
  });
});
