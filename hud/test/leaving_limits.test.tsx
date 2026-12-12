// The boxes of a limit: his limit for a stretch away, each run's caps and a machine's limits.
// A press posts only what he changed, as the contract says; the boxes refuse nothing themselves,
// and the kernel's refusal is shown at the box its field names.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { titles } from "./open_support";
import type { Leaving } from "../src/api";
import { page as leavingPage } from "../src/pages/Leaving";
import { page as limitsPage } from "../src/pages/Limits";
import { asCents, asNumber } from "../src/parts/boxes";
import { parse } from "../src/router";
import { banner } from "./frame_made_up";
import { taking } from "./figures_made_up";
import { kernel } from "./pages_made_up";
import { STRETCH, leavingRead } from "./leaving_made_up";

let root: HTMLElement;
beforeEach(() => {

  root = document.createElement("div");
  document.body.appendChild(root);
});
afterEach(() => {
  vi.restoreAllMocks();
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const clean = (value: string | null | undefined) => (value ?? "").replace(/\s+/g, " ").trim();
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => clean(e.textContent));
const tick = () => new Promise((done) => setTimeout(done, 0));
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const Limits = limitsPage.View;
const at = parse("/p/lantern/limits", "");
const withStretch = (over: Partial<Leaving> = {}) => leavingRead({ limits: { ...leavingRead().limits, stretch: STRETCH }, ...over });

async function type(selector: string, value: string) {
  const box = root.querySelector<HTMLInputElement>(selector)!;
  box.value = value;
  box.dispatchEvent(new Event("input", { bubbles: true }));
  await tick();
}
async function submit(selector: string) {
  root.querySelector<HTMLFormElement>(selector)!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
  await tick();
  await tick();
}
const RUNS = ".card.lmt form.boxes:not(.stretch)";

describe("what he typed, as the kernel takes it", () => {
  it("reads dollars to whole cents and minutes to whole numbers, and leaves anything else as he typed it", () => {
    expect([asCents("5"), asCents("5.5"), asCents("1,000.25"), asCents("$7.00"), asCents(" 0.07 ")]).toEqual([500, 550, 100025, 700, 7]);
    expect([asCents("five"), asCents("-3"), asCents("1.234")]).toEqual(["five", "-3", "1.234"]);
    expect([asNumber("90"), asNumber(" 15 "), asNumber("1.5"), asNumber("-2"), asNumber("many")]).toEqual([90, 15, "1.5", "-2", "many"]);
  });
});

describe("the limits page", () => {
  it("reads `leaving`, the same address as the leaving page", async () => {
    const k = kernel(() => leavingRead());
    vi.stubGlobal("fetch", k.fetch);
    await limitsPage.read(at);
    expect(k.asked).toEqual(["/api/leaving?product=lantern"]);
  });

  it("shows every limit as the kernel gave it: the stretch, the minutes of silence, the Releases' budgets and the fixed figures; no run has a sum of its own", () => {
    render(<Limits data={withStretch()} route={at} again={() => {}} />, root);
    expect(text(".stretch p.now")).toEqual(["Your limit is $20.00, set 03-21 11:50. $5.00 is spent since; $15.00 is left."]);
    expect([...root.querySelectorAll<HTMLInputElement>("form.boxes input")].map((box) => [box.name, box.value])).toEqual([
      ["cents", "20.00"],
      ["stall_minutes", "15"],
    ]);
    expect(text(".overviewHead h1")).toEqual(["Edit limits"]);
    expect(text(".overviewHead a")).toEqual(["Budget balances", "Back to Cost and limits"]);
    expect(root.querySelector("table.caps")).toBeNull();
    expect(clean(root.textContent)).toContain("Provost marks a session stalled");
    expect(text("p.fixed")[0]).toContain("At most 4 runs start a minute. An open Claude Code session of yours is closed after 30 idle minutes.");
    expect(root.querySelector("#navbar")).toBeNull();
    expect(titles(root)).toEqual(["Unattended spending", "Stalled sessions", "Fixed limits"]);
    // 0 is "none": the sentence is left out, and does not read as if nothing may start.
    render(null, root);
    const none = withStretch();
    render(<Limits data={{ ...none, limits: { ...none.limits, starts_per_minute: 0 } }} route={at} again={() => {}} />, root);
    expect(text("p.fixed")[0]).toMatch(/^An open Claude Code session of yours is closed after 30 idle minutes\./);
    expect(text("p.fixed")[0]).not.toContain("start a minute");
  });

  it("posts nothing while nothing is changed", async () => {
    const k = taking(() => ({ status: 200, body: { change: 143 } }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Limits data={withStretch()} route={at} again={() => {}} />, root);
    expect(root.querySelector<HTMLButtonElement>(RUNS + " button")!.disabled).toBe(true);
    await submit(RUNS);
    // Typing the figure that stands changes nothing.
    await type('input[name="stall_minutes"]', "15");
    await submit(RUNS);
    expect(k.calls.length).toBe(0);
  });

  it("posts the box he changed, with the Product and a fresh key, and reads the page again", async () => {
    const k = taking(() => ({ status: 200, body: { change: 143 } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    render(<Limits data={withStretch()} route={at} again={again} />, root);
    await type('input[name="stall_minutes"]', "20");
    await submit(RUNS);
    expect(k.calls.length).toBe(1);
    expect([k.calls[0]!.method, k.calls[0]!.url]).toEqual(["POST", "/api/limit"]);
    expect(k.calls[0]!.body).toEqual({ product: "lantern", stall_minutes: 20 });
    expect(k.calls[0]!.headers["Idempotency-Key"]).toMatch(UUID);
    expect(again).toHaveBeenCalledTimes(1);
  });

  it("refuses nothing itself: what is not a number goes as typed, and the kernel's refusal is shown at the box its field names", async () => {
    const k = taking(() => ({ status: 400, body: { error: { code: "invalid", message: "The silent minutes are a whole number above 0.", detail: { field: "stall_minutes" } } } }));
    vi.stubGlobal("fetch", k.fetch);
    const again = vi.fn();
    render(<Limits data={withStretch()} route={at} again={again} />, root);
    await type('input[name="stall_minutes"]', "0");
    await submit(RUNS);
    expect(k.calls[0]!.body).toEqual({ product: "lantern", stall_minutes: 0 });
    expect(text(RUNS + " .err")).toEqual(["The silent minutes are a whole number above 0."]);
    expect([...root.querySelectorAll<HTMLInputElement>(RUNS + " input.bad")].map((box) => box.name)).toEqual(["stall_minutes"]);
    expect(root.querySelector<HTMLInputElement>('input[name="stall_minutes"]')!.value).toBe("0");
    expect(again).not.toHaveBeenCalled();
  });

  it("takes no change while the record can only be read", () => {
    render(<Limits data={withStretch({ record: { ...banner().record, read_only: true } })} route={at} again={() => {}} />, root);
    expect([...root.querySelectorAll<HTMLInputElement>("form.boxes input")].every((box) => box.disabled)).toBe(true);
    expect(text(".err")).toEqual(["This Product's record can only be read now, so no limit can be changed here."]);
  });
});

describe("budget navigation", () => {
  it("keeps the variation in links to balances and the overview", () => {
    render(<Limits data={leavingRead()} route={parse("/p/lantern/limits", "?v=3")} again={() => {}} />, root);
    expect([...root.querySelectorAll(".overviewHead a")].map(a => a.getAttribute("href"))).toEqual([
      "/p/lantern/cost?v=3&tab=budgets", "/p/lantern/cost?v=3&tab=comes",
    ]);
  });
});

describe("his limit for a stretch away", () => {
  it("is said on the leaving page, and set on Limits: the leaving page holds no box for it", () => {
    render(<leavingPage.View data={withStretch()} route={parse("/p/lantern/leaving", "")} again={() => {}} />, root);
    expect(text("dd.stretch p.now")).toEqual(["Your limit is $20.00, set 03-21 11:50. $5.00 is spent since; $15.00 is left."]);
    expect(root.querySelector("form.stretch")).toBeNull();
    expect(root.querySelector(".bill-card input")).toBeNull();
    expect(root.querySelector(".bill-card a.tolimits")?.getAttribute("href")).toBe("/p/lantern/limits");
  });

  for (const [name, View, route] of [["the limits page", limitsPage.View, at]] as const) {
    it("is set from " + name + " by posting the cents, and lifted by posting lift", async () => {
      const k = taking(() => ({ status: 200, body: { change: 143 } }));
      vi.stubGlobal("fetch", k.fetch);
      const again = vi.fn();
      render(<View data={leavingRead()} route={route} again={again} />, root);
      expect(text("form.stretch button")).toEqual(["Set limit"]);
      expect(root.querySelector<HTMLButtonElement>("form.stretch button.set")!.disabled).toBe(true);
      await type("form.stretch input", "20");
      await submit("form.stretch");
      expect(k.calls[0]!.body).toEqual({ product: "lantern", cents: 2000 });
      expect(k.calls[0]!.headers["Idempotency-Key"]).toMatch(UUID);
      expect(again).toHaveBeenCalledTimes(1);

      render(null, root);
      render(<View data={withStretch()} route={route} again={again} />, root);
      expect(text("form.stretch button")).toEqual(["Reset limit", "Remove limit"]);
      root.querySelector<HTMLButtonElement>("form.stretch button.lift")!.click();
      await tick();
      await tick();
      expect(k.calls[1]!.body).toEqual({ product: "lantern", lift: true });
      expect(again).toHaveBeenCalledTimes(2);
    });
  }

  it("sends what is not an amount as typed and shows the kernel's refusal at the box", async () => {
    const k = taking(() => ({ status: 400, body: { error: { code: "invalid", message: "A limit is a whole number of cents above 0.", detail: { field: "cents" } } } }));
    vi.stubGlobal("fetch", k.fetch);
    render(<Limits data={leavingRead()} route={at} again={() => {}} />, root);
    await type("form.stretch input", "a lot");
    await submit("form.stretch");
    expect(k.calls[0]!.body).toEqual({ product: "lantern", cents: "a lot" });
    expect(text("form.stretch .err")).toEqual(["A limit is a whole number of cents above 0."]);
    expect(root.querySelector("form.stretch input.bad")).not.toBeNull();
  });
});
