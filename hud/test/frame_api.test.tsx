import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, browser, change, read } from "../src/api";
import { approx, clockOf, dayOf, minutes, money, signed, stampOf, standingWords, timeOf, velocityFigure } from "../src/format";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function answers(status: number, body: unknown) {
  const calls: { url: string; init: RequestInit }[] = [];
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
    calls.push({ url, init });
    return new Response(typeof body === "string" ? body : JSON.stringify(body), { status });
  });
  return calls;
}

describe("a read", () => {
  it("can read Runs while the previous server is still running, leaving current states and other records alone", async () => {
    const ended = (how: string) => ({ state: "ended", end: { how } });
    answers(200, { runs: [
      { state: "working" }, { state: "stalled" }, { state: "not_heard" },
      { state: "waiting", waiting_for: "pause" }, { state: "waiting", waiting_for: "subscription" },
      ended("turn"), ended("halted"), ended("crashed"),
      { state: "stopped", end: { how: "crashed" } },
    ] });
    const { runs } = await read<import("../src/api").Runs>("runs");
    expect(runs.map(row => row.state)).toEqual(["running", "running", "running", "paused", "waiting", "finished", "stopped", "failed", "stopped"]);
    expect(runs[1]?.warning).toBe("stalled");
    expect(runs[2]?.warning).toBe("not_heard");
    const page = { thing: { state: "working" }, runs: [ended("finished")] };
    answers(200, { page });
    expect(await read("place")).toMatchObject({ page: { thing: page.thing, runs: [{ state: "finished" }] } });
  });

  it("is a GET under /api with its query, sent with the cookie and nothing else", async () => {
    const calls = answers(200, { ok: 1 });
    expect(await read("place", { product: "lantern", thing: "FEA-8", line: null, f: undefined })).toEqual({ ok: 1 });
    expect(calls[0]!.url).toBe("/api/place?product=lantern&thing=FEA-8");
    expect(calls[0]!.init.method).toBe("GET");
    expect(calls[0]!.init.credentials).toBe("same-origin");
    expect(new Headers(calls[0]!.init.headers).has("Authorization")).toBe(false);
  });

  it("goes to /signin with next on 401", async () => {
    answers(401, { error: { code: "not_signed_in", message: "Sign in." } });
    const go = vi.spyOn(browser, "go").mockImplementation(() => {});
    vi.spyOn(browser, "here").mockReturnValue("/p/lantern/f/FEA-8?v=2");
    await expect(read("place")).rejects.toMatchObject({ code: "not_signed_in", status: 401 });
    expect(go).toHaveBeenCalledWith("/signin?next=%2Fp%2Flantern%2Ff%2FFEA-8%3Fv%3D2");
  });

  it("turns the contract's error body into a typed error", async () => {
    answers(409, { error: { code: "stale", message: "The thing moved on.", detail: { current: { id: "FEA-9" } } } });
    const error = await read("place").catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ status: 409, code: "stale", message: "The thing moved on.", detail: { current: { id: "FEA-9" } } });
  });

  it("says so when the answer cannot be read or the kernel cannot be reached", async () => {
    answers(502, "<html>bad gateway</html>");
    await expect(read("place")).rejects.toMatchObject({ code: "unreadable", status: 502 });
    answers(500, { nothing: true });
    await expect(read("place")).rejects.toMatchObject({ code: "unreadable", status: 500 });
    vi.stubGlobal("fetch", async () => {
      throw new TypeError("network down");
    });
    await expect(read("place")).rejects.toMatchObject({ code: "unreadable", message: "The kernel could not be reached." });
  });
});

describe("a change", () => {
  it("is a POST of JSON with a fresh Idempotency-Key each time", async () => {
    const calls = answers(200, { change: 143 });
    await change("give", { product: "lantern", what: "figure", parts: [] });
    await change("give", { product: "lantern", what: "figure", parts: [] });
    const first = new Headers(calls[0]!.init.headers);
    const second = new Headers(calls[1]!.init.headers);
    expect(calls[0]!.url).toBe("/api/give");
    expect(calls[0]!.init.method).toBe("POST");
    expect(first.get("Content-Type")).toBe("application/json");
    expect(first.get("Idempotency-Key")).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
    expect(second.get("Idempotency-Key")).not.toBe(first.get("Idempotency-Key"));
    expect(JSON.parse(String(calls[0]!.init.body))).toEqual({ product: "lantern", what: "figure", parts: [] });
  });
});

describe("figures in words", () => {
  it("writes Velocity to three decimals with its sign, and its standing", () => {
    expect(velocityFigure(0.116167)).toBe("+0.116");
    expect(velocityFigure(0.270, "behind", 2)).toBe("+0.27");
    expect(velocityFigure(-0.001, "behind", 2)).toBe("0.00");
    expect(velocityFigure(-0.196759)).toBe("−0.197");
    expect(velocityFigure(0)).toBe("0.000");
    expect(velocityFigure(-0.0004)).toBe("0.000");
    expect(velocityFigure(null)).toBeNull();
    expect(standingWords("on_plan")).toBe("on plan");
    expect(standingWords("ahead")).toBe("ahead");
    expect(standingWords("behind")).toBe("behind");
  });
  it("writes minutes whole, money from cents, and ~ where a figure is approximate", () => {
    expect(minutes(54.6)).toBe("55 min");
    expect(money(123456)).toBe("$1,234.56");
    expect(money(69950)).toBe("$699.50");
    expect(money(5)).toBe("$0.05");
    expect(money(100000000)).toBe("$1,000,000.00");
    expect(approx("$699.50", true)).toBe("$699.50 ~");
    expect(approx("$699.50", false)).toBe("$699.50");
    expect(signed(2)).toBe("+2");
    expect(signed(0)).toBe("0");
    expect(signed(-1)).toBe("−1");
  });
  it("writes a time and a day in the kernel's zone", () => {
    const at = Date.UTC(2026, 2, 21, 3, 5);
    expect(timeOf(at, "UTC")).toBe("03:05");
    expect(timeOf(at, "America/New_York")).toBe("23:05");
    expect(stampOf(at, "America/New_York")).toBe("03-20 23:05");
    expect(clockOf(at, "UTC")).toEqual({ moment: "Sat 03-21 03:05", zone: "UTC" });
    expect(dayOf("2026-04-10")).toBe("04-10");
  });
});
