// A single Run can be stopped on its detail page. Product-wide actions live on Overview.
import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { page as productPage } from "../src/pages/Product";
import { page as runPage } from "../src/pages/Run";
import { Shell } from "../src/frame/Shell";
import { parse } from "../src/router";
import { taking } from "./figures_made_up";
import { page as featurePage } from "../src/pages/Feature";
import { page as outcomePage } from "../src/pages/Outcome";
import { page as releasePage } from "../src/pages/Release";
import { featurePlace, outcomePlace, releasePlace, productPlace } from "./pages_made_up";
import { ended, run, runRead, work } from "./runs_made_up";
import { conversation, kernelOf } from "./speak_made_up";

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

function overview(data: ReturnType<typeof productPlace>, again: () => void) {
  render(<productPage.View data={data} route={parse("/p/lantern", "")} again={again} />, root);
}


describe("Stop Run", () => {
  it("posts halt with the Product and the run, with a fresh key, and reads the page again", async () => {
    const k = taking(() => ({ status: 200, body: { halted: ["RUN-7"], terminals: [], held: false, devs_left_up: 0 } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    render(<productPage.View data={productPlace({ runs: [run(7), ended(5, "finished")] })} route={RUNS} again={again} />, root);
    expect(root.querySelector(".runs td button")).toBeNull();
    expect(k.calls).toHaveLength(0);
    render(<runPage.View data={runRead({ run: run(7) })} route={parse("/p/lantern/run/RUN-7", "")} again={again} />, root);
    expect(root.querySelector("button.stopRun")?.textContent).toBe("Stop Run");
    press("button.stopRun");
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
    press(".hd-r button.stopRun");
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(1));
    expect(k.calls[0]!.body).toEqual({ product: "quill", run: "RUN-8" });
  });

  it("shows the kernel's words when it is refused, and does not read again", async () => {
    const k = taking(() => ({ status: 403, body: { error: { code: "not_allowed", message: "Only you may stop a Run.", detail: {} } } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    render(<runPage.View data={runRead({ run: run(7) })} route={parse("/p/lantern/run/RUN-7", "")} again={again} />, root);
    press("button.stopRun");
    await vi.waitFor(() => expect(root.querySelector(".err")?.textContent).toBe("Only you may stop a Run."));
    expect(again).not.toHaveBeenCalled();
  });
});

describe("Scoped agent controls", () => {
  it("keeps Pause or Start and the record menu together in one header", () => {
    kernelOf({ "GET /api/conversation": () => conversation([]) });
    const control = { paused: false, inherited: null };
    const outcome = outcomePlace({ control });
    const release = releasePlace({ control: { ...control, paused: true } });
    const feature = featurePlace({ control: { ...control, inherited: "REL-2" } });
    const again = vi.fn();
    const o = parse("/p/lantern/o/OUT-2", "");
    const r = parse("/p/lantern/r/REL-2", "");
    const f = parse("/p/lantern/f/FEA-8", "");
    for (const [frame, route, view, label] of [
      [outcome.frame, o, <outcomePage.View data={outcome} route={o} again={again} />, "Pause"],
      [release.frame, r, <releasePage.View data={release} route={r} again={again} />, "Start"],
      [feature.frame, f, <featurePage.View data={feature} route={f} again={again} />, "Pause"],
    ] as const) {
      render(<Shell frame={frame} live out={null} into={null} route={route}>{view}</Shell>, root);
      expect(root.querySelectorAll(".recordActions")).toHaveLength(1);
      expect(root.querySelector(".recordActions .delete")?.getAttribute("href")).toBe(
        "/p/lantern/configure?tab=" + route.name + "s&record=" + route.thing + "&review=delete");
      expect(root.querySelector(".hd-r > .scopeControl > button.btn")?.textContent).toBe(label);
      expect(root.querySelector(".hd-r > .scopeControl + .recordActions > summary.btn")?.textContent).toContain("Record actions");
    }
  });

  it("keeps each pause with the selected record and its line, without removing an inherited pause", async () => {
    const k = taking(() => ({ status: 200, body: { change: 20 } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    const control = { paused: false, inherited: null };
    render(<outcomePage.View data={outcomePlace({ control })} route={parse("/p/lantern/o/OUT-2", "")} again={again} />, root);
    press(".hd-r .pause");
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(1));
    render(<releasePage.View data={releasePlace({ control })} route={parse("/p/lantern/r/REL-2", "")} again={again} />, root);
    press(".hd-r .pause");
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(2));
    const data = featurePlace({ control: { paused: true, inherited: "OUT-2" } });
    render(<featurePage.View data={data} route={parse("/p/lantern/f/FEA-8", "?v=4")} again={again} />, root);
    expect(root.querySelector(".scopeControl")?.textContent).toContain("OUT-2 is paused. Start clears only this pause.");
    press(".hd-r .resume");
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(3));
    expect(k.calls.map((c) => [c.url, c.body])).toEqual([
      ["/api/pause", { product: "lantern", thing: "OUT-2" }],
      ["/api/pause", { product: "lantern", thing: "REL-2" }],
      ["/api/resume", { product: "lantern", thing: "FEA-8", line: 4 }],
    ]);
    data.frame.banner!.record.read_only = true;
    render(<featurePage.View data={data} route={parse("/p/lantern/f/FEA-8", "")} again={again} />, root);
    expect(root.querySelector(".scopeControl button")).toBeNull();
  });
});

describe("Pause and Start on Overview", () => {
  async function pressed(hold: "none" | "paused" | "halted", selector: string, running = 1) {
    const k = taking(() => ({ status: 200, body: { change: 143, halted: [], terminals: [], held: true, devs_left_up: 0 } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    overview(productPlace({ work: work({ hold, running }) }), again);
    press(".scopeControl " + selector);
    await vi.waitFor(() => expect(again).toHaveBeenCalledTimes(1));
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

  it("shows exactly the kernel status and suggested action, even when the local counts are ambiguous", () => {
    for (const [text, action, control] of [
      ["Pausing. Waiting for the remote machine to confirm.", "resume", "Start"],
      ["Resuming. Waiting for the remote machine to confirm.", "pause", "Pause"],
      ["Work is waiting for your answer.", "needs", "Needs you (2)"],
      ["Subscription limit reached. Work retries automatically at 14:00.", null, null],
      ["All planned work is complete.", null, null],
    ] as const) {
      overview(productPlace({ work: work({ overview: { text, action }, running: 2, subscription_wait: "Old wait" }) }), () => {});
      expect(root.querySelector(".workStatus [role=status]")?.textContent).toBe(text);
      expect(root.querySelector(".scopeControl button")?.textContent).toBe(action === "resume" ? "Start" : "Pause");
      expect(root.querySelector(".workStatus a")?.textContent ?? null).toBe(action === "needs" ? control : null);
      expect(root.querySelector(".workStatus button")).toBeNull();
      expect(root.textContent).not.toContain("Old wait");
      if (action === "needs") {
        expect(root.querySelector(".workStatus a")?.getAttribute("href")).toBe("/p/lantern?tab=needs");
        expect(root.querySelector(".requestSummary")).toBeNull();
      }
    }
  });

  it("leads to the relevant budget, limit or Release due date on this variation", () => {
    const release = { id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" };
    for (const [action, short, label, href] of [
      ["budget", { what: "product_cap", release: null }, "Review budget", "/p/lantern?v=4#budget"],
      ["budget", { what: "product_cap", release }, "Review budget", "/p/lantern/r/REL-2?v=4#budget"],
      ["due", { what: "due", release }, "Review date", "/p/lantern/r/REL-2?v=4#budget"],
      ["limit", { what: "stretch_limit", release: null }, "Review limit", "/p/lantern/limits?v=4"],
    ] as const) {
      const data = productPlace({ work: work({ overview: { text: "Paused.", action }, short }) });
      render(<productPage.View data={data} route={parse("/p/lantern", "?v=4")} again={() => {}} />, root);
      const link = root.querySelector(".workStatus a");
      expect([link?.textContent, link?.getAttribute("href")]).toEqual([label, href]);
      expect(root.querySelector(".workStatus button")).toBeNull();
    }
  });

  it("keeps Product controls off the other tabs", () => {
    for (const tab of ["settings", "outcomes", "releases", "features", "runs"]) {
      render(<productPage.View data={productPlace({ work: work({ running: 1 }) })} route={parse("/p/lantern", "?tab=" + tab)} again={() => {}} />, root);
      expect(root.querySelector("button.pause, button.resume, button.stopAll, button.stopRun")).toBeNull();
    }
  });

  it("shows the kernel's words when a command is refused", async () => {
    const k = taking(() => ({ status: 503, body: { error: { code: "read_only", message: "This Product can only be read here.", detail: {} } } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    overview(productPlace({ work: work({ running: 1 }) }), again);
    press(".scopeControl button.pause");
    await vi.waitFor(() => expect(root.querySelector(".scopeControl .err")?.textContent).toBe("This Product can only be read here."));
    expect(again).not.toHaveBeenCalled();
  });
});
