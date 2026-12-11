// The rail drawn as a scale (item 141): the line, the ticks and the marker, placed by measuring the stops.
// No window lays these tests out, so the stops' places are made up here: each stop's box is given a top and a height.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Rail } from "../src/frame/Rail";
import { tabs } from "../src/parts/changes";
import { FEA8, LANTERN, OUT2, PRODUCTS, REL2, TSK6, frame } from "./frame_made_up";
import { BEHIND } from "./vet_made_up";

/** The rail's own top in the made-up window: under the breadcrumb. */
const RAIL_TOP = 44;
/** Where each stop's box stands, from the rail's top, and how tall it is. A fraction of a pixel, as a real layout gives. */
let tops: number[];
let heights: number[];
/** The right edge of every stop's box: 144 in the rail at its full width, 136 in a narrow window. */
let right: number;

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  tops = [70, 160.4, 260.6, 360, 460.5, 560, 640];
  heights = [41, 41, 41, 41, 41, 41, 41];
  right = 144;
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    const stops = [...root.querySelectorAll("#stops > li > .s")];
    const i = stops.indexOf(this);
    const top = RAIL_TOP + (i >= 0 ? tops[i]! : 0);
    const height = i >= 0 ? heights[i]! : 0;
    // A stop's box runs from 37 to `right`; the rail itself starts at the window's left edge.
    const left = i >= 0 ? 37 : 0;
    return { x: left, y: top, left, top, width: right - left, height, right, bottom: top + height, toJSON: () => ({}) } as DOMRect;
  });
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.restoreAllMocks();
});

/** The measuring asks for one more drawing; in a browser that is done before the window is painted. */
const settled = () => new Promise((done) => setTimeout(done, 0));

const marks = (selector: string) => [...root.querySelectorAll<SVGElement>("#rail svg.scale " + selector)];
const ys = (selector: string) => marks(selector).map((mark) => Number(mark.getAttribute("y")));
const classes = (selector: string) => marks(selector).map((mark) => mark.getAttribute("class"));
const marker = () => root.querySelector<SVGElement>("#rail svg.scale .mk");

describe("the rail's scale", () => {
  it("is not drawn where nothing is laid out, and the seven stops stand without it", async () => {
    tops = [0, 0, 0, 0, 0, 0, 0];
    render(<Rail frame={frame([PRODUCTS, LANTERN])} out="/" into={null} />, root);
    await settled();
    expect(root.querySelector("#rail svg")).toBeNull();
    expect(root.querySelectorAll("#stops > li").length).toBe(7);
  });

  it("draws a long tick at each stop on a whole pixel, the line from the first to the last, and one more short tick in each space down", async () => {
    render(<Rail frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8])} out={REL2.href} into={null} />, root);
    await settled();
    // Each tick is the 21st row of its stop's box.
    expect(ys(".mj")).toEqual([90, 180, 281, 380, 481, 580, 660]);
    expect(marks(".mj").every((tick) => tick.getAttribute("x") === "14" && tick.getAttribute("width") === "10" && tick.getAttribute("height") === "1")).toBe(true);
    const line = marks(".ax")[0]!;
    expect([line.getAttribute("x"), line.getAttribute("y"), line.getAttribute("width"), line.getAttribute("height")]).toEqual(["24", "90", "1", "571"]);
    // 1 + 2 + 3 + 4 + 5 + 6 short ticks, each between its two stops and on a whole pixel.
    const short = ys(".mn");
    expect(short.length).toBe(21);
    const long = ys(".mj");
    let n = 0;
    for (let space = 0; space < 6; space++) {
      for (let k = 0; k <= space; k++, n++) {
        expect(Number.isInteger(short[n])).toBe(true);
        expect(short[n]).toBeGreaterThan(long[space]!);
        expect(short[n]).toBeLessThan(long[space + 1]!);
      }
    }
    expect(short.slice(0, 3)).toEqual([135, 214, 247]);
    // The scale is a drawing: nothing in it is read out or pressed.
    expect(root.querySelector("#rail svg.scale")?.getAttribute("aria-hidden")).toBe("true");
    expect(root.querySelector("#rail svg.scale a, #rail svg.scale button")).toBeNull();
  });

  it("lights the scale down to where he stands and leaves the rest dim; a stop with nothing to go to is the dimmest", async () => {
    const below = [{ href: "/p/lantern/t/TSK-6", opened: true }];
    render(<Rail frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8])} out={REL2.href} into="/p/lantern/t/TSK-6" below={below} />, root);
    await settled();
    // Above him lit; his own tick is under the marker's needle; the Task below can be gone to; Screen on DEV has no address.
    expect(classes(".mj")).toEqual(["mj on", "mj on", "mj on", "mj on", "mj", "mj", "mj none"]);
    expect(classes(".mn").filter((c) => c === "mn on").length).toBe(1 + 2 + 3 + 4);
    expect(classes(".mn").slice(10).every((c) => c === "mn")).toBe(true);
    const lit = marks(".axon")[0]!;
    expect(lit.getAttribute("height")).toBe("571");
    expect(lit.style.transform).toBe("translate(24px,90px) scaleY(" + (481 - 90 + 1) / 571 + ")");

    // With a DEV address, Screen on DEV is a thing to press and its tick says so.
    render(<Rail frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { dev: BEHIND })} out={REL2.href} into={null} />, root);
    await settled();
    expect(classes(".mj")).toEqual(["mj on", "mj on", "mj on", "mj on", "mj", "mj none", "mj"]);
  });

  it("is all dim at the glance, where nothing is above him, with the marker at the first stop", async () => {
    render(<Rail frame={frame([PRODUCTS])} out={null} into={null} />, root);
    await settled();
    expect(marks(".axon")).toEqual([]);
    expect(marks(".on")).toEqual([]);
    expect(marker()?.style.transform).toBe("translateY(90px)");
  });

  it("has no marker before any read has answered", async () => {
    render(<Rail frame={null} out={null} into={null} />, root);
    await settled();
    expect(ys(".mj").length).toBe(7);
    expect(marker()).toBeNull();
  });

  it("puts the marker's needle on his stop's tick and its plate on the box of that stop's words", async () => {
    render(<Rail frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8])} out={REL2.href} into={null} />, root);
    await settled();
    expect(marker()?.style.transform).toBe("translateY(481px)");
    const needle = marker()!.querySelector("rect")!;
    expect([needle.getAttribute("x"), needle.getAttribute("y"), needle.getAttribute("width"), needle.getAttribute("height")]).toEqual(["9", "0", "18", "1"]);
    // The plate: from 20 rows above the tick to 20 below (a box 41 high), its point on the line's side.
    const d = marker()!.querySelector("path")!.getAttribute("d")!;
    expect(d.startsWith("M39.5,-19.5H141.5")).toBe(true);
    expect(d).toContain("V18.5");
    expect(d).toContain("L27.5,0.5L37.5,-6.5");
  });

  it("ends the marker's plate where its stop's box ends: the rail is narrower in a narrow window", async () => {
    right = 136;
    render(<Rail frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8])} out={REL2.href} into={null} />, root);
    await settled();
    expect(marker()!.querySelector("path")!.getAttribute("d")!.startsWith("M39.5,-19.5H133.5")).toBe(true);
    // The window is made wider: the plate follows, with no slide.
    right = 144;
    render(<Rail frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8])} out={REL2.href} into={null} />, root);
    await settled();
    expect(marker()!.querySelector("path")!.getAttribute("d")!.startsWith("M39.5,-19.5H141.5")).toBe(true);
    expect(marker()?.getAttribute("class")).toBe("mk still");
  });

  it("slides the marker only when his place changes: not when the same place is drawn again, and not when the scale is measured anew", async () => {
    const at = async (path: Parameters<typeof frame>[0]) => {
      render(<Rail frame={frame(path)} out="/" into={null} />, root);
      await settled();
    };
    await at([PRODUCTS, LANTERN]);
    // The first drawing puts it in place at once.
    expect(marker()?.getAttribute("class")).toBe("mk still");
    expect(marker()?.style.transform).toBe("translateY(180px)");
    const drawn = marker();

    await at([PRODUCTS, LANTERN, OUT2]);
    expect(marker()).toBe(drawn);
    expect(marker()?.getAttribute("class")).toBe("mk");
    expect(marker()?.style.transform).toBe("translateY(281px)");
    expect(marks(".axon")[0]?.getAttribute("class")).toBe("axon");

    // A live update of the page draws the rail again: the same marker, the same place, nothing to replay.
    await at([PRODUCTS, LANTERN, OUT2]);
    expect(marker()).toBe(drawn);
    expect(marker()?.getAttribute("class")).toBe("mk");
    expect(marker()?.style.transform).toBe("translateY(281px)");

    // The stops moved under him (the window's height): it is put where it belongs with no slide.
    tops = tops.map((top) => top + 12);
    await at([PRODUCTS, LANTERN, OUT2]);
    expect(marker()?.getAttribute("class")).toBe("mk still");
    expect(marker()?.style.transform).toBe("translateY(293px)");
    expect(marks(".axon")[0]?.getAttribute("class")).toBe("axon still");

    // And his next move slides again.
    await at([PRODUCTS, LANTERN]);
    expect(marker()?.getAttribute("class")).toBe("mk");
    expect(marker()?.style.transform).toBe("translateY(192px)");
  });

  it("slides the marker when his move itself changes a row's height: a Product whose long name takes two lines", async () => {
    render(<Rail frame={frame([PRODUCTS])} out={null} into={null} />, root);
    await settled();
    expect(marker()?.getAttribute("class")).toBe("mk still");
    expect(marker()?.style.transform).toBe("translateY(90px)");
    const drawn = marker();

    // From the glance to a Product with a long name: its row is taller, and the scale is measured anew with the move.
    const long = { ...LANTERN, name: "Household ledger for two people" };
    tops = [70, 153, 260.6, 360, 460.5, 560, 640];
    heights = [41, 55, 41, 41, 41, 41, 41];
    render(<Rail frame={frame([PRODUCTS, long])} out="/" into={null} />, root);
    await settled();
    expect(marker()).toBe(drawn);
    expect(marker()?.getAttribute("class")).toBe("mk");
    expect(marker()?.style.transform).toBe("translateY(173px)");
    expect(marker()!.querySelector("path")!.getAttribute("d")).toContain("V32.5");
    expect(marks(".axon")[0]?.getAttribute("class")).toBe("axon");

    // The same place drawn again leaves it be; a measuring that is not a move's still puts it in place at once.
    render(<Rail frame={frame([PRODUCTS, long])} out="/" into={null} />, root);
    await settled();
    expect(marker()?.getAttribute("class")).toBe("mk");
    tops = tops.map((top) => top + 8);
    render(<Rail frame={frame([PRODUCTS, long])} out="/" into={null} />, root);
    await settled();
    expect(marker()?.getAttribute("class")).toBe("mk still");
    expect(marker()?.style.transform).toBe("translateY(181px)");

    // And back out to the glance, where the row closes up again: it slides.
    tops = [70, 160.4, 260.6, 360, 460.5, 560, 640];
    heights = [41, 41, 41, 41, 41, 41, 41];
    render(<Rail frame={frame([PRODUCTS])} out={null} into={null} />, root);
    await settled();
    expect(marker()).toBe(drawn);
    expect(marker()?.getAttribute("class")).toBe("mk");
    expect(marker()?.style.transform).toBe("translateY(90px)");
  });

  it("is measured again when the words under a stop change: the ticks follow the stops and the plate takes the box's height", async () => {
    render(<Rail frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8, TSK6])} out={FEA8.href} into={null} />, root);
    await settled();
    expect(ys(".mj")[6]).toBe(660);
    expect(marker()!.querySelector("path")!.getAttribute("d")).toContain("V18.5");
    // Longer words under the last stop and under his own: the rows above give way.
    tops = [70, 150, 240, 330, 420, 510, 600];
    heights = [41, 41, 41, 41, 41, 55, 97];
    render(<Rail frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8, { ...TSK6, id: "TSK-6 with a long number that runs on" }])} out={FEA8.href} into={null} />, root);
    await settled();
    expect(ys(".mj")).toEqual([90, 170, 260, 350, 440, 530, 620]);
    expect(marker()?.style.transform).toBe("translateY(530px)");
    expect(marker()!.querySelector("path")!.getAttribute("d")).toContain("V32.5");
  });

  it("keeps the minus and the plus as letters in Zoom out and Zoom in, and the two words at the rail's ends", async () => {
    render(<Rail frame={frame([PRODUCTS, LANTERN])} out="/" into="/p/lantern/o/OUT-2" />, root);
    await settled();
    expect(root.querySelector("#zout")?.textContent).toBe("\u2212Zoom out");
    expect(root.querySelector("#zin")?.textContent).toBe("+Zoom in");
    expect([...root.querySelectorAll("#rail > .cap")].map((cap) => cap.textContent)).toEqual(["High picture", "Low level"]);
    // In the rail's order: the scale (a drawing), High picture, Zoom out, the stops, Zoom in, Low level.
    expect([...root.querySelector("#rail")!.children].map((part) => part.id || part.getAttribute("class"))).toEqual(["scale", "cap", "zout", "stops", "zin", "cap"]);
  });

  it("says a refusal under Screen on DEV in the stop itself, and the scale is measured again for its longer words", async () => {
    vi.spyOn(tabs, "open").mockReturnValue(null);
    render(<Rail frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { dev: BEHIND })} out={REL2.href} into={null} />, root);
    await settled();
    const stop = root.querySelector<HTMLButtonElement>("#stops li:last-child button.s")!;
    expect(stop.className).toBe("s dev");
    expect(stop.textContent).toBe("Screen on DEVopen it");
    tops = [70, 150, 240, 330, 420, 510, 570];
    heights = [41, 41, 41, 41, 41, 41, 111];
    stop.click();
    await settled();
    await settled();
    const after = root.querySelector<HTMLButtonElement>("#stops li:last-child button.s")!;
    expect(after.className).toBe("s dev refused");
    expect(after.querySelector("b")?.textContent).toBe("Screen on DEV");
    expect(after.querySelector("em")?.textContent).not.toBe("open it");
    expect(after.querySelector("em")?.textContent?.length).toBeGreaterThan(20);
    expect(ys(".mj")).toEqual([90, 170, 260, 350, 440, 530, 590]);
    // He has not moved: the marker is put at its new place with no slide.
    expect(marker()?.getAttribute("class")).toBe("mk still");
    expect(marker()?.style.transform).toBe("translateY(440px)");
  });
});
