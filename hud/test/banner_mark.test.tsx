// The banner's mark (item 262, his answer "a short mark in the banner"): one short loud word in the Needs you cell
// where work is stopped or held, a link to the place it is fixed. Nothing while the work goes.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { Banner as BannerData } from "../src/api";
import { Banner } from "../src/frame/Banner";
import { Mark, markOf } from "../src/frame/Mark";
import type { BannerStopped } from "../src/frame/Mark";
import { LANTERN, PRODUCTS, T0, banner, frame } from "./frame_made_up";

let root: HTMLElement;

beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
});

afterEach(() => {
  render(null, root);
  root.remove();
});

const REL2 = { id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" };
const FEA12 = { id: "FEA-12", name: "Export a shelf", href: "/p/lantern/f/FEA-12" };
const stopped = (over: Partial<BannerStopped> & Pick<BannerStopped, "what">): BannerStopped => ({ thing: null, since_ms: null, ...over });
const of = (over: Partial<BannerData>) => markOf(banner(over), "UTC");
const record = (over: Partial<BannerData["record"]>) => ({ ...banner().record, ...over });

describe("the word of the mark and where it leads", () => {
  it("is nothing while the work goes and the record is kept", () => {
    expect(of({})).toBeNull();
    expect(of({ stopped: null })).toBeNull();
    expect(of({ record: record({ state: "waiting", waiting: 3, waiting_since_ms: T0 }) })).toBeNull();
    expect(of({ record: record({ state: "no_remote", pushed_change: null, pushed_ms: null }) })).toBeNull();
    render(<Mark banner={banner()} zone="UTC" />, root);
    expect(root.innerHTML).toBe("");
  });

  it("each way the work is stopped: a short word, and a link to the place it is fixed", () => {
    const rows = (
      [
        stopped({ what: "paused", since_ms: T0 }),
        stopped({ what: "halted", since_ms: T0 }),
        stopped({ what: "halted", from_start: true }),
        stopped({ what: "product_cap", thing: { id: "lantern", name: "Lantern", href: "/p/lantern" } }),
        stopped({ what: "product_cap", thing: REL2 }),
        stopped({ what: "due", thing: REL2 }),
        stopped({ what: "stretch_limit" }),
        stopped({ what: "parked", thing: FEA12 }),
      ] as BannerStopped[]
    ).map((s) => {
      const mark = of({ stopped: s })!;
      return [mark.what, mark.word, mark.href];
    });
    expect(rows).toEqual([
      ["paused", "paused", "/p/lantern?tab=runs#work"],
      ["halted", "halted", "/p/lantern?tab=runs#work"],
      ["not_started", "not started", "/p/lantern?tab=runs#work"],
      ["product_cap", "stopped: budget", "/p/lantern#budget"],
      ["product_cap", "stopped: budget", "/p/lantern/r/REL-2#budget"],
      ["due", "stopped: due date", "/p/lantern/r/REL-2#budget"],
      ["stretch_limit", "stopped: your limit", "/p/lantern/limits"],
      ["parked", "parked", "/p/lantern/f/FEA-12#parked"],
    ]);
  });

  it("its hover says the whole of it, and the second thing that stops the work where there are two", () => {
    expect(of({ stopped: stopped({ what: "paused", since_ms: T0 }) })!.title).toBe("Paused by you since 12:00. What runs on another machine finishes. Resume lets the work go on.");
    expect(of({ stopped: stopped({ what: "paused", since_ms: T0, also: "product_cap" }) })!.title).toBe("Paused by you since 12:00. What runs on another machine finishes. Resume lets the work go on. Also: a budget is reached.");
    expect(of({ stopped: stopped({ what: "halted", also: "due" }) })!.title).toBe("Halted by you: everything was stopped. Resume lets the work go on. Also: a due date is reached.");
    expect(of({ stopped: stopped({ what: "halted", from_start: true }) })!.title).toBe("Paused by you, from the start: no work has started. Resume starts it.");
    expect(of({ stopped: stopped({ what: "due", thing: REL2 }) })!.title).toBe("Stopped: the due date of Shelves is reached. Move it here.");
    expect(of({ stopped: stopped({ what: "stretch_limit" }) })!.title).toBe("Stopped: your limit for this stretch is reached. Raise or lift it on Limits.");
    expect(of({ stopped: stopped({ what: "parked", thing: FEA12 }) })!.title).toBe("Parked: no agent works it, and nothing starts it again by itself. Set it building again here.");
  });

  it("a kernel that gives no `stopped` still has its pause and its halt said, from what the banner always carried", () => {
    const product = banner().product;
    expect(of({ product: { ...product, paused: true } })!.word).toBe("paused");
    expect(of({ product: { ...product, paused: true, halted: true } })!.word).toBe("halted");
  });

  it("a state this HUD does not know makes no mark: nothing is made up for it", () => {
    expect(of({ stopped: { what: "something_new", thing: null, since_ms: null } as unknown as BannerStopped })).toBeNull();
  });

  it("a record that takes no change comes first, leads to History, and names the other in its hover", () => {
    const words = (state: BannerData["record"]["state"], over: Partial<BannerData["record"]> = {}) => of({ record: record({ state, reason: "the remote did not answer", ...over }) })!;
    expect([words("cannot_reach").word, words("remote_moved").word, words("full").word, words("in_doubt").word, words("not_holder", { read_only: true }).word, words("stored", { read_only: true }).word]).toEqual([
      "record: unreachable",
      "record: moved",
      "record: full",
      "record: in doubt",
      "read only",
      "read only",
    ]);
    const both = of({ record: record({ state: "full", reason: "the disk is full" }), stopped: stopped({ what: "paused" }) })!;
    expect([both.what, both.href]).toEqual(["record", "/p/lantern/history"]);
    // Moved by another hand: the address opens History's Section for it.
    expect(of({ record: record({ state: "remote_moved" }) })!.href).toBe("/p/lantern/history#record");
    expect(both.title).toMatch(/ Also: paused\.$/);
    expect(words("remote_moved").title).toContain("See both ends and rule which stands.");
  });
});

describe("the mark, drawn in the banner", () => {
  const draw = (over: Partial<BannerData>) => render(<Banner banner={frame([PRODUCTS, LANTERN], { banner: banner(over) }).banner!} zone="UTC" />, root);

  it("is in the Needs you cell, a link in the accent's class, said whole to a screen reader", () => {
    draw({ stopped: stopped({ what: "due", thing: REL2 }) });
    const marks = root.querySelectorAll("#banner a.stopmark");
    expect(marks.length).toBe(1);
    const mark = marks[0]!;
    expect(mark.closest(".m.need")).not.toBeNull();
    expect(mark.textContent).toBe("stopped: due date");
    expect(mark.getAttribute("data-what")).toBe("due");
    expect(mark.getAttribute("href")).toBe("/p/lantern/r/REL-2#budget");
    expect(mark.getAttribute("aria-label")).toBe("stopped: due date. Stopped: the due date of Shelves is reached. Move it here.");
    // Not an alert: it is a standing fact of the place, read when he comes to it.
    expect(mark.closest('[role="alert"]')).toBeNull();
  });

  it("a record in trouble is told at once", () => {
    draw({ record: record({ state: "cannot_reach", reason: "the remote did not answer" }) });
    const mark = root.querySelector("#banner a.stopmark")!;
    expect(mark.textContent).toBe("record: unreachable");
    expect(mark.parentElement!.getAttribute("role")).toBe("alert");
  });

  it("the line under the banner is gone, and so is 'paused' under the name: the mark is the one place (item 263)", () => {
    draw({ product: { ...banner().product, paused: true }, stopped: stopped({ what: "paused", since_ms: T0 }) });
    expect(root.querySelector("#banner .rec")).toBeNull();
    expect(root.textContent).not.toContain("Record stored on the remote");
    expect(root.textContent).not.toContain("Figures marked");
    expect([...root.querySelectorAll("#banner *")].filter((e) => e.children.length === 0 && e.textContent === "paused").map((e) => e.className)).toEqual(["stopmark"]);
  });

  it("what he has to confirm is a link of its own in the cell, in his word", () => {
    draw({ needs: { open: 7, holding: 5, href: "/p/lantern/needs", to_vet: "/p/lantern/brought" } });
    const link = root.querySelector<HTMLAnchorElement>("#banner .m.need a.toconfirm")!;
    expect(link.textContent).toBe("1 to confirm");
    expect(link.getAttribute("href")).toBe("/p/lantern/brought");
    expect(root.querySelector("#banner")!.textContent).not.toMatch(/vet/i);
    draw({});
    expect(root.querySelector("#banner a.toconfirm")).toBeNull();
  });
});
