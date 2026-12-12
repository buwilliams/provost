import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Frame, Spent } from "../src/api";
import { Held } from "./rail_made_up";
import type { Live } from "../src/live";
import { parse } from "../src/router";
import { banner, FEA8, frame, glance, LANTERN, OUT2, PRODUCTS, productsRow, REL2 } from "./frame_made_up";
import { conversation, enter, kernelOf, say, stream, type, until } from "./speak_made_up";

let root: HTMLElement;
let live: Live;
beforeEach(() => {
  window.localStorage.clear();
  root = document.createElement("div");
  document.body.appendChild(root);
  ({ live } = stream());
});
afterEach(() => {
  render(null, root);
  root.remove();
  live.stop();
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

const clean = (words: string | null | undefined) => (words ?? "").replace(/\s+/g, " ").trim();
const line = () => root.querySelector<HTMLElement>("#talk .t-f p.spent");
const WORDS = "The budget of REL-2 is spent. The agents' work has stopped; Provost still answers you here, and what each answer costs is counted. Raise it on the Release's page, under Budget and dates.";

function spentOf(cap: Spent["nearest_cap"]): Spent {
  return { ...banner().spent, nearest_cap: cap };
}
function at(cap: Spent["nearest_cap"], path = [PRODUCTS, LANTERN, OUT2, REL2, FEA8]): Frame {
  return frame(path, { banner: banner({ spent: spentOf(cap) }) });
}
async function draw(of: Frame, address = "/p/lantern/f/FEA-8"): Promise<void> {
  render(<Held frame={of} route={parse(address, "")} />, root);
  await until("the conversation is drawn", () => root.querySelector("#talk .me, #talk .hint") !== null && !clean(root.querySelector("#talk .hint")?.textContent).startsWith("Reading"));
}

describe("a spent budget, said by the box", () => {
  it("is said once, in one standing line above the box, with the link to where it is raised", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([say(1), say(2), say(3)]) });
    await draw(at({ release: "REL-2", cap_cents: 100000, room_cents: 0 }));
    expect(root.querySelectorAll("#talk p.spent").length).toBe(1);
    expect(clean(line()!.textContent)).toBe(WORDS);
    expect(line()!.getAttribute("role")).toBe("status");
    const link = line()!.querySelector("a")!;
    expect(link.textContent).toBe("Budget and dates");
    // The Release's own page, at its "Budget and dates" (item 250).
    expect(link.getAttribute("href")).toBe("/p/lantern/r/REL-2#budget");
    // It stands above the box he writes in, and the box is there to be used.
    expect(line()!.compareDocumentPosition(root.querySelector("#talk textarea")!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(root.querySelector<HTMLTextAreaElement>("#talk textarea")!.readOnly).toBe(false);
  });

  it("is said where more than the budget is spent, and his words are still sent", async () => {
    const calls = kernelOf({
      "GET /api/conversation": () => conversation([]),
      "POST /api/say": () => ({ change: 143, thing: say(4, { text: "Still here?", turn: { state: "waiting", run: "RUN-20", href: "/p/lantern/run/RUN-20" } }) }),
    });
    await draw(at({ release: "REL-2", cap_cents: 100000, room_cents: -2350 }));
    expect(clean(line()!.textContent)).toBe(WORDS);
    const box = root.querySelector<HTMLTextAreaElement>("#talk textarea")!;
    type(box, "Still here?");
    enter(box);
    await until("his words are sent", () => calls.some((call) => call.path === "/api/say"));
    expect(calls.find((call) => call.path === "/api/say")!.body).toMatchObject({ product: "lantern", text: "Still here?" });
    await until("his words are drawn", () => clean(root.querySelector("#talk .me .you")?.textContent) === "Still here?");
    // Still one line: not one for each of his words or each reply.
    expect(root.querySelectorAll("#talk p.spent").length).toBe(1);
    expect(root.querySelector("#talk .err")).toBeNull();
  });

  it("is not said while there is room, or where no Release has a budget", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw(at({ release: "REL-2", cap_cents: 100000, room_cents: 1 }));
    expect(line()).toBeNull();
    render(null, root);
    await draw(at(null));
    expect(line()).toBeNull();
  });

  it("names the Product where the budget reached is its own, the nearer of the two, and links to its Budget part", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    const own = (product_cap: { cap_cents: number; room_cents: number; nearest: boolean }, cap: Spent["nearest_cap"]) => frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { banner: banner({ spent: spentOf(cap), product_cap }) });
    // The Product's own is spent; the Release's has room.
    await draw(own({ cap_cents: 60000, room_cents: -9950, nearest: true }, { release: "REL-2", cap_cents: 100000, room_cents: 30050 }));
    expect(clean(line()!.textContent)).toBe("The budget of Lantern is spent. The agents' work has stopped; Provost still answers you here, and what each answer costs is counted. Raise it on the Product's page, under Budget.");
    expect(line()!.querySelector("a")!.textContent).toBe("Budget");
    expect(line()!.querySelector("a")!.getAttribute("href")).toBe("/p/lantern#budget");
    expect(root.querySelector<HTMLTextAreaElement>("#talk textarea")!.readOnly).toBe(false);
    // The Release's is the nearer and spent: it is the one named, as before.
    render(<Held frame={own({ cap_cents: 300000, room_cents: 200000, nearest: false }, { release: "REL-2", cap_cents: 100000, room_cents: 0 })} route={parse("/p/lantern/f/FEA-8", "")} />, root);
    expect(clean(line()!.textContent)).toBe(WORDS);
    // The Product's own with room, and no Release's spent: nothing is said.
    render(<Held frame={own({ cap_cents: 300000, room_cents: 230050, nearest: false }, { release: "REL-2", cap_cents: 100000, room_cents: 30050 })} route={parse("/p/lantern/f/FEA-8", "")} />, root);
    expect(line()).toBeNull();
  });

  it("goes when the budget is raised: the frame read again has room", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    await draw(at({ release: "REL-2", cap_cents: 100000, room_cents: 0 }));
    expect(line()).not.toBeNull();
    render(<Held frame={at({ release: "REL-2", cap_cents: 150000, room_cents: 50000 })} route={parse("/p/lantern/f/FEA-8", "")} />, root);
    expect(line()).toBeNull();
  });

  it("at the glance, is said from the frame the conversation's own read gave, for the Product his words go to", async () => {
    kernelOf({
      "GET /api/place": () => glance([productsRow()], 0),
      "GET /api/conversation": () => conversation([], { frame: frame([PRODUCTS, LANTERN], { banner: banner({ spent: spentOf({ release: "REL-2", cap_cents: 100000, room_cents: -1 }) }) }) }),
    });
    await draw(frame([PRODUCTS], { change: null }), "/");
    await until("the Product can be selected",()=>root.querySelectorAll("#talk .lvm button").length===2);
    root.querySelectorAll<HTMLButtonElement>("#talk .lvm button")[1]!.click();
    await until("the line is drawn", () => line() !== null);
    expect(clean(line()!.textContent)).toBe(WORDS);
    expect(line()!.querySelector("a")!.getAttribute("href")).toBe("/p/lantern/r/REL-2#budget");
  });

  it("under a halt does not say that Provost answers, since a turn is not started then", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    const halted = banner({ spent: spentOf({ release: "REL-2", cap_cents: 100000, room_cents: 0 }) });
    halted.product = { ...halted.product, halted: true };
    await draw(frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8], { banner: halted }));
    expect(clean(line()!.textContent)).toBe("The budget of REL-2 is spent. The work is halted too, and while it is, Provost does not answer you here. Raise the budget on the Release's page, under Budget and dates.");
    expect(line()!.querySelector("a")!.getAttribute("href")).toBe("/p/lantern/r/REL-2#budget");
    // Resumed, it says again that he is answered.
    render(<Held frame={at({ release: "REL-2", cap_cents: 100000, room_cents: 0 })} route={parse("/p/lantern/f/FEA-8", "")} />, root);
    expect(clean(line()!.textContent)).toBe(WORDS);
  });

  it("keeps the line of the variation in view in its link", async () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    const lantern3 = { ...LANTERN, href: "/p/lantern?v=3" };
    await draw(frame([PRODUCTS, lantern3], { banner: banner({ spent: spentOf({ release: "REL-2", cap_cents: 100000, room_cents: 0 }) }) }), "/p/lantern");
    expect(line()!.querySelector("a")!.getAttribute("href")).toBe("/p/lantern/r/REL-2?v=3#budget");
  });
});
