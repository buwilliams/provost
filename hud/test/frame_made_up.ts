// Made-up data for the frame's tests: a Product named Lantern that exists nowhere.

import { mainLine } from "./lines_made_up";
import type { Banner, Crumb, Frame, LoopFigure, PlaceAt, ProductsRow, Velocity } from "../src/api";

export const T0 = Date.UTC(2026, 2, 21, 12, 0);

export function velocity(over: Partial<Velocity> = {}): Velocity {
  return {
    of: { kind: "product", id: "lantern", name: "Lantern" },
    value: 0.116167,
    standing: "behind",
    approx: true,
    frozen: false,
    time: { value: 0.5, days_gone: 20.5, days_total: 41, starts: "2026-03-01", due: "2026-04-10" },
    cost: { value: 0.6995, spent_cents: 69950, spent_at_start_cents: 0, cap_cents: 100000, approx: true },
    scope: { value: 0.75, done: 9, of: 12 },
    quality: {
      value: 0.777778,
      measured: true,
      correctness: { value: 0.888889, passed: 8, done: 9, measured: true },
      speed: { value: 0.875, measured: true, kinds: [{ kind: "screens", passed: 8, of: 10, value: 0.8 }] },
    },
    ...over,
  };
}

export function loop(n: number, minutes: number, convergence: number): LoopFigure {
  const launched = Date.UTC(2026, 2, 16 + n, 8, 0);
  return {
    id: "LOOP-" + n,
    launched_ms: launched,
    landed_ms: launched + minutes * 60000,
    minutes,
    paused_minutes: 0,
    within: minutes <= 60,
    claimed: false,
    feature: null,
    tasks_made: Math.max(0, convergence),
    convergence,
  };
}

export function banner(over: Partial<Banner> = {}): Banner {
  const loops = [loop(1, 50, 2), loop(2, 45, -1), loop(3, 80, 0), loop(4, 55, -1)];
  return {
    product: { id: "lantern", name: "Lantern", href: "/p/lantern", paused: false, halted: false, running: 0 },
    velocity: velocity(),
    pace: { standard_minutes: 60, label: "loop", last: loops[3]!, loops },
    estimate: { date: "2026-03-26", reason: "ok", left: 3, done_3d: 3, regressed_3d: 1, rate_per_day: 0.666667, due: "2026-04-10", needed_per_day: 0.146341 },
    needs: { open: 2, holding: 1, href: "/p/lantern/needs" },
    spent: { total_cents: 69950, approx: true, figure_cents: 59600, figure_as_of_ms: T0, estimated_since_cents: 9750, hosting_since_cents: 600, nearest_cap: null },
    record: { state: "stored", pushed_change: 142, pushed_ms: Date.UTC(2026, 2, 21, 11, 58), waiting: 0, waiting_since_ms: null, reason: null, read_only: false, holder: "provost-dev" },
    of_line: { n: 1, main: true, letter: null },
    ...over,
  };
}

export const PRODUCTS: Crumb = { stop: "products", id: null, name: "Products", href: "/" };
export const LANTERN: Crumb = { stop: "product", id: "lantern", name: "Lantern", href: "/p/lantern" };
export const OUT2: Crumb = { stop: "outcome", id: "OUT-2", name: "Sharing", href: "/p/lantern/o/OUT-2" };
export const REL2: Crumb = { stop: "release", id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" };
export const FEA8: Crumb = { stop: "feature", id: "FEA-8", name: "Comments on a shared book", href: "/p/lantern/f/FEA-8" };
export const TSK6: Crumb = { stop: "task", id: "TSK-6", name: "Comments under a shared book", href: "/p/lantern/t/TSK-6" };

/** The coding agent of the made-up Products: Provost's default, and the other tool he may choose. */
export const CLAUDE_CODE = { name: "claude", shown: "Claude Code", cost_about: false };
export const CODEX = { name: "codex", shown: "Codex", cost_about: true };

export function frame(path: Crumb[], over: Partial<Frame> = {}): Frame {
  return { provost: "provost-dev", zone: "UTC", now_ms: T0, line: 1, in_view: path.length > 1 ? mainLine(path[path.length - 1]!.href) : null, change: 142, path, banner: path.length > 1 ? banner() : null, changed: null, dev: null, agent: path.length > 1 ? CLAUDE_CODE : null, ...over };
}

export function productsRow(over: Partial<ProductsRow> = {}): ProductsRow {
  return {
    id: "lantern",
    name: "Lantern",
    text: "A made-up reading-list app.",
    href: "/p/lantern",
    banner: banner(),
    trend: [
      { at_ms: T0 - 2 * 86400000, value: 0.09 },
      { at_ms: T0 - 86400000, value: 0.13 },
      { at_ms: T0, value: 0.116167 },
    ],
    variations_live: 0,
    current_release: null,
    running: 0,
    changed: { total: 0, not_seen: 0, href: "/p/lantern/changed" },
    bring: null,
    ...over,
  };
}

export function glance(products: ProductsRow[], holding: number, running = 0): PlaceAt<"products"> {
  return { frame: frame([PRODUCTS], { change: null }), stop: "products", page: { holding, running, products, shut: [] } };
}

/** A sessionStorage for a test. */
export function kept(): { getItem(key: string): string | null; setItem(key: string, value: string): void } {
  const held = new Map<string, string>();
  return { getItem: (key) => held.get(key) ?? null, setItem: (key, value) => void held.set(key, value) };
}
