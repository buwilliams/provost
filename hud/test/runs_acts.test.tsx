// His commands over what runs: Halt on a run (on the Product's Runs tab), and Pause, Resume and "Halt everything
// here" on a Product (in the one Menu), each posted as the contract says, once, and the page read again after it.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as productPage } from "../src/pages/Product";
import { page as runPage } from "../src/pages/Run";
import { parse } from "../src/router";
import { taking } from "./figures_made_up";
import { productPlace } from "./pages_made_up";
import { ended, run, runRead, work } from "./runs_made_up";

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

const press = (selector: string) => root.querySelector<HTMLButtonElement>(selector)!.click();
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const RUNS = parse("/p/lantern", "?tab=runs");

/** The Product's own entries of the one Menu, drawn alone, as the frame draws them under "Here". */
function menu(data: ReturnType<typeof productPlace>, at: { again: () => void; close: () => void }) {
  render(<div id="menu">{productPage.menu?.(data, parse("/p/lantern", ""), at)}</div>, root);
}

describe("Halt on a run", () => {
  it("posts halt with the Product and the run, with a fresh key, and reads the page again", async () => {
    const k = taking(() => ({ status: 200, body: { halted: ["RUN-7"], terminals: [], held: false, devs_left_up: 0 } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    render(<productPage.View data={productPlace({ runs: [run(7), ended(5, "finished")] })} route={RUNS} again={again} />, root);
    expect(root.querySelectorAll("button.halt").length).toBe(1);
    press("button.halt");
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(1));
    expect(k.calls.length).toBe(1);
    expect([k.calls[0]!.method, k.calls[0]!.url]).toEqual(["POST", "/api/halt"]);
    expect(k.calls[0]!.body).toEqual({ product: "lantern", run: "RUN-7" });
    expect(k.calls[0]!.headers["Idempotency-Key"]).toMatch(UUID);
  });

  it("is at the head of the run's own page, and names the run's own Product", async () => {
    const k = taking(() => ({ status: 200, body: { halted: [], terminals: [], held: false, devs_left_up: 0 } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    render(<runPage.View data={runRead({ run: run(8, { product: { id: "quill", name: "Quill", href: "/p/quill" } }) })} route={parse("/p/quill/run/RUN-8", "")} again={again} />, root);
    press(".hd-r button.halt");
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(1));
    expect(k.calls[0]!.body).toEqual({ product: "quill", run: "RUN-8" });
  });

  it("shows the kernel's words when it is refused, and does not read again", async () => {
    const k = taking(() => ({ status: 403, body: { error: { code: "not_allowed", message: "Only you may halt a run.", detail: {} } } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    render(<productPage.View data={productPlace({ runs: [run(7)] })} route={RUNS} again={again} />, root);
    press("button.halt");
    await vi.waitFor(() => expect(root.querySelector(".runs.bare .err")?.textContent).toBe("Only you may halt a run."));
    expect(again).not.toHaveBeenCalled();
  });
});

describe("Pause, Resume and Halt everything here", () => {
  async function pressed(hold: "none" | "paused" | "halted", selector: string, running = 1) {
    const k = taking(() => ({ status: 200, body: { change: 143, halted: [], terminals: [], held: true, devs_left_up: 0 } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    const close = vi.fn();
    menu(productPlace({ work: work({ hold, running }) }), { again, close });
    press("#menu " + selector);
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(1));
    // It went through: the page is read again and the Menu closes.
    expect(close).toHaveBeenCalledTimes(1);
    expect(k.calls.length).toBe(1);
    expect(k.calls[0]!.method).toBe("POST");
    expect(k.calls[0]!.headers["Idempotency-Key"]).toMatch(UUID);
    return k.calls[0]!;
  }

  it("Pause posts pause with the Product", async () => {
    const call = await pressed("none", "button.pause");
    expect([call.url, call.body]).toEqual(["/api/pause", { product: "lantern" }]);
  });

  it("Resume posts resume with the Product: after a pause and after a halt", async () => {
    for (const hold of ["paused", "halted"] as const) {
      const call = await pressed(hold, "button.resume", 1);
      expect([call.url, call.body]).toEqual(["/api/resume", { product: "lantern" }]);
      render(null, root);
    }
  });

  it("Pause posts pause while nothing runs too: nothing then starts until he resumes", async () => {
    const call = await pressed("none", "button.pause", 0);
    expect([call.url, call.body]).toEqual(["/api/pause", { product: "lantern" }]);
  });

  it("Halt everything here posts halt with the Product alone", async () => {
    const call = await pressed("none", "button.haltall");
    expect([call.url, call.body]).toEqual(["/api/halt", { product: "lantern" }]);
  });

  it("offers Pause whenever the work is not held, the halt only while runs are going, nothing to start the work, and no second halt once it is held at his word", () => {
    const buttons = (hold: "none" | "paused" | "halted", running: number) => {
      menu(productPlace({ work: work({ hold, running }) }), { again: () => {}, close: () => {} });
      return [...root.querySelectorAll("#menu button.go")].map((b) => b.textContent);
    };
    expect(buttons("none", 1)).toEqual(["Pause", "Halt everything here"]);
    expect(buttons("none", 0)).toEqual(["Pause"]);
    expect(buttons("paused", 1)).toEqual(["Resume", "Halt everything here"]);
    expect(buttons("paused", 0)).toEqual(["Resume"]);
    expect(buttons("halted", 0)).toEqual(["Resume"]);
    // None of them is on the page any more, on any tab.
    for (const tab of ["", "?tab=outcomes", "?tab=releases", "?tab=features", "?tab=runs"]) {
      render(<productPage.View data={productPlace({ work: work({ running: 1 }) })} route={parse("/p/lantern", tab)} again={() => {}} />, root);
      expect(root.querySelector("button.pause, button.resume, button.haltall")).toBeNull();
    }
  });

  it("shows the kernel's words when a command is refused", async () => {
    const k = taking(() => ({ status: 503, body: { error: { code: "read_only", message: "This Product can only be read here.", detail: {} } } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    const close = vi.fn();
    menu(productPlace({ work: work({ running: 1 }) }), { again, close });
    press("#menu button.pause");
    await vi.waitFor(() => expect(root.querySelector("#menu .err")?.textContent).toBe("This Product can only be read here."));
    // A refusal leaves the Menu open, with the kernel's words in it.
    expect(again).not.toHaveBeenCalled();
    expect(close).not.toHaveBeenCalled();
  });
});
