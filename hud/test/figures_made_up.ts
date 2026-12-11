// Made-up answers for the tests of the measures, the cost figure, the report and the tokens: Lantern, which exists nowhere.

import type { Cost, Estimate, Figure, Measures, Report, TokenRow } from "../src/api";
import { LANTERN, PRODUCTS, T0, banner, frame, velocity } from "./frame_made_up";
import { feature } from "./pages_made_up";

export function estimate(over: Partial<Estimate> = {}): Estimate {
  return { date: "2026-03-26", reason: "ok", left: 3, done_3d: 3, regressed_3d: 1, rate_per_day: 0.666667, due: "2026-04-10", needed_per_day: 0.146341, ...over };
}

const QUALITY_NONE = { value: 1, measured: false, correctness: { value: 1, passed: 0, done: 0, measured: false }, speed: { value: 1, measured: false, kinds: [] } };

/** One Velocity for every case the table must say in words. */
export const CASES = {
  product: velocity(),
  noDates: velocity({ of: { kind: "release", id: "REL-3", name: "Later" }, value: 0.32161, time: null, cost: { value: 0.32161, spent_cents: 69950, spent_at_start_cents: 32000, cap_cents: 150000, approx: true }, scope: { value: 0, done: 0, of: 2 } }),
  noCap: velocity({ of: { kind: "release", id: "REL-4", name: "Sync" }, value: -0.196759, standing: "ahead", approx: false, time: { value: 0.240741, days_gone: 6.5, days_total: 27, starts: "2026-03-15", due: "2026-04-10" }, cost: null, scope: { value: 0.5, done: 1, of: 2 } }),
  noFigures: velocity({ of: { kind: "release", id: "REL-5", name: "Empty" }, value: null, standing: "none", approx: false, time: null, cost: null, scope: { value: 0, done: 0, of: 0 }, quality: QUALITY_NONE }),
  notMeasured: velocity({ of: { kind: "release", id: "REL-6", name: "Unchecked" }, value: 0.25, approx: false, cost: null, quality: QUALITY_NONE }),
  frozen: velocity({ of: { kind: "release", id: "REL-1", name: "First light" }, value: 0.075, approx: false, frozen: true, time: { value: 0.975, days_gone: 9.75, days_total: 10, starts: "2026-03-01", due: "2026-03-10" }, cost: { value: 0.8, spent_cents: 32000, spent_at_start_cents: 0, cap_cents: 40000, approx: false }, scope: { value: 1, done: 4, of: 4 } }),
  onPlan: velocity({ of: { kind: "release", id: "REL-7", name: "Level" }, value: 0.002, standing: "on_plan", approx: false }),
};

export function measuresRead(over: Partial<Measures> = {}): Measures {
  const b = banner();
  return {
    frame: frame([PRODUCTS, LANTERN]),
    velocities: Object.values(CASES),
    trend: [
      { at_ms: T0 - 2 * 86400000, value: 0.09 },
      { at_ms: T0 - 86400000, value: -0.02 },
      { at_ms: T0, value: 0.116167 },
    ],
    pace: b.pace,
    estimate: estimate(),
    outside: [{ id: "REL-3", name: "Later", href: "/p/lantern/r/REL-3", features: 2 }],
    features: [feature(7), feature(8, { check: "none" }), feature(13, { outcome: "OUT-1", release: "REL-4" })],
    ...over,
  };
}

export function figure(n: number, over: Partial<Figure> = {}): Figure {
  return {
    id: "COST-" + n,
    given_ms: Date.UTC(2026, 2, 18, 12, 5),
    as_of_ms: Date.UTC(2026, 2, 18, 12, 0),
    total_cents: 59600,
    parts: [
      { label: "Model", kind: "model", cents: 56000 },
      { label: "Hosting", kind: "hosting", cents: 3600 },
    ],
    ...over,
  };
}

export function costRead(over: Partial<Cost> = {}): Cost {
  return {
    frame: frame([PRODUCTS, LANTERN]),
    spent: { total_cents: 69950, approx: true, figure_cents: 59600, figure_as_of_ms: Date.UTC(2026, 2, 18, 12, 0), estimated_since_cents: 9750, hosting_since_cents: 600, nearest_cap: { release: "REL-2", cap_cents: 100000, room_cents: 30050 } },
    figures: [figure(2), figure(1, { total_cents: 32000, as_of_ms: Date.UTC(2026, 2, 10, 12, 0), given_ms: Date.UTC(2026, 2, 10, 12, 10) })],
    caps: [
      { release: "REL-1", name: "First light", cap_cents: 40000, spent_at_start_cents: 0, room_cents: 8000, nearest: false },
      { release: "REL-2", name: "Shelves", cap_cents: 100000, spent_at_start_cents: 32000, room_cents: 30050, nearest: true },
    ],
    ...over,
  };
}

export function reportRead(over: Partial<Report> = {}): Report {
  return {
    frame: frame([PRODUCTS, LANTERN]),
    at_ms: T0,
    change: 142,
    velocity: velocity(),
    spent: costRead().spent,
    estimate: estimate(),
    progress: {
      done: 9,
      of: 12,
      outcomes_achieved: 1,
      outcomes_total: 3,
      releases: [
        { id: "REL-1", name: "First light", state: "met", done: 4, of: 4, due: "2026-03-10" },
        { id: "REL-2", name: "Shelves", state: "open", done: 4, of: 6, due: "2026-03-30" },
      ],
    },
    outside: [{ id: "REL-3", name: "Later", features: 2 }],
    ...over,
  };
}

export function token(n: number, over: Partial<TokenRow> = {}): TokenRow {
  return { id: "tok-" + n, kind: "agent", name: "agent " + n, product: "lantern", line: 1, made_ms: Date.UTC(2026, 2, 16, 9, 0), last_used_ms: null, struck_ms: null, ...over };
}

export interface Call {
  url: string;
  method: string;
  headers: Record<string, string>;
  body: unknown;
}

/** A kernel for a test of a change: remembers every call, and answers each POST with `answer`. */
export function taking(answer: (call: Call) => { status: number; body: unknown }): { calls: Call[]; fetch: typeof fetch } {
  const calls: Call[] = [];
  const stand = async (input: RequestInfo | URL, init: RequestInit = {}): Promise<Response> => {
    const call: Call = {
      url: String(input),
      method: init.method ?? "GET",
      headers: (init.headers ?? {}) as Record<string, string>,
      body: typeof init.body === "string" ? JSON.parse(init.body) : null,
    };
    calls.push(call);
    const { status, body } = answer(call);
    return new Response(JSON.stringify(body), { status });
  };
  return { calls, fetch: stand as typeof fetch };
}
