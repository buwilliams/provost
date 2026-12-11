// Made-up side-by-side views for the tests: the lines of the made-up Lantern, of OUT-3 and of FEA-9 as columns,
// the two made-up sizes of a variation's DEV, and the previews of putting one there and of choosing one. Nothing is real.

import type { Compare, CompareColumn, CompareStanding, Compared, DevForm, DevPreview, Frame, LineDev, LineRow, MainPreview } from "../src/api";
import { banner, frame, LANTERN, OUT2, PRODUCTS, REL2, velocity } from "./frame_made_up";
import { FEA9_THING, LANTERN_THING, OUT3_THING, mainLine, variation } from "./lines_made_up";
import { featurePlace, outcomePlace, productPlace } from "./pages_made_up";

export const SINCE = Date.UTC(2026, 2, 20, 13, 5);
export const FEA9_CRUMB = { stop: "feature" as const, id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" };
export const FEA9_PAGE = "/p/lantern/f/FEA-9";
export const FEA9_COMPARE = "/p/lantern/variations?of=FEA-9";

export function devOf(state: LineDev["state"], over: Partial<LineDev> = {}): LineDev {
  const up = state === "on_dev" || state === "behind" || state === "stopping";
  const asked = state !== "not_on_dev";
  return {
    state,
    his: true,
    address: up ? "http://127.0.0.1:8797" : null,
    form: asked ? "small, sample data" : null,
    month_cents: asked ? 2400 : null,
    hour_cents: asked ? 4 : null,
    since_ms: asked ? SINCE : null,
    owed: state === "putting" ? "Agents deploy it by Lantern's own steps; it reads on DEV when its address answers." : null,
    spent_cents: 0,
    ...over,
  };
}

export const FORMS: DevForm[] = [
  { name: "like the main DEV", text: "The whole product with a copy of your own data.", month_cents: 6000, hour_cents: 9, leaves_out: "nothing", source: "made up for the test", as_of: "2026-03-20" },
  { name: "small, sample data", text: "The smallest size, with sample data.", month_cents: 2400, hour_cents: 4, leaves_out: "your own data", source: "made up for the test", as_of: "2026-03-20" },
];

export const NOTE = "These prices were recorded by the agents on 2026-03-20. The host's bill is the truth.";

export function devPreview(line: LineRow, over: Partial<DevPreview> = {}): DevPreview {
  return { preview: true, line, forms: FORMS, room: { cap: { release: "REL-2", cap_cents: 100000, room_cents: 62050 }, enough: true }, last_loop_cents: 2310, refused: null, note: NOTE, ...over };
}

export function mainPreview(line: LineRow, over: Partial<MainPreview> = {}): MainPreview {
  return { preview: true, line, level: "feature", at_once: false, landings_not_in_it: null, sets_aside: [], comes_off_dev: [], dev: "unchanged", ...over };
}

export const feaBase = (over: Partial<LineRow> = {}) => mainLine(FEA9_PAGE, { compare_href: FEA9_COMPARE, ...over });
export const feaA = (over: Partial<LineRow> = {}) => variation(4, "A", FEA9_THING, "Fold each list to one line", { dev: devOf("on_dev"), ...over });
export const feaB = (over: Partial<LineRow> = {}) => variation(5, "B", FEA9_THING, "One table for the whole list", over);

export function column(line: LineRow, standing: CompareStanding, over: Partial<CompareColumn> = {}): CompareColumn {
  const own = !line.main && line.of !== null;
  return {
    line,
    tries: own ? line.words : null,
    standing,
    differs: own ? { commits: 0, documents: [], things: [] } : null,
    can_choose: own && line.state === "live" && line.chosen === null,
    can_undo: false,
    can_bring_back: own && line.state === "set_aside",
    can_delete: own && line.state === "set_aside",
    ...over,
  };
}

const featureStanding = (over: Partial<Extract<CompareStanding, { level: "feature" }>> = {}): CompareStanding => ({ level: "feature", status: "building", tasks_done: 0, tasks_total: 3, tasks_own: 0, tasks_open: 1, check: "none", ...over });

/** FEA-9 side by side: the main line, A on DEV, B not on DEV; `more` adds columns after them. */
export function featureCompare(columns?: CompareColumn[], frameOver: Partial<Frame> = {}): Compared {
  const drawn = columns ?? [
    column(feaBase(), featureStanding()),
    column(feaA(), featureStanding({ tasks_done: 1, tasks_total: 4, tasks_own: 1, tasks_open: 0 }), { differs: { commits: 3, documents: ["features/FEA-9.md"], things: [{ kind: "task", id: "TSK-8", name: "Invitations", href: "/p/lantern/t/TSK-8?v=4" }] } }),
    column(feaB(), featureStanding({ tasks_total: 4, tasks_own: 1 }), { differs: { commits: null, documents: [], things: [] } }),
  ];
  const place = featurePlace({ lines: drawn.map((c) => c.line) });
  const compare: Compare = { of: FEA9_THING, level: "feature", columns: drawn, below: [] };
  return { ...place, frame: frame([PRODUCTS, LANTERN, OUT2, REL2, FEA9_CRUMB], frameOver), compare };
}

export { featureStanding };

/** OUT-3 side by side: the main line and A, not on DEV. */
export function outcomeCompare(): Compared {
  const base = mainLine("/p/lantern/o/OUT-3", { compare_href: "/p/lantern/variations?of=OUT-3" });
  const a = variation(3, "A", OUT3_THING, "Try keeping the whole shelf offline, not page by page.");
  const columns = [
    column(base, { level: "outcome", features_done: 0, features_total: 3, achieved: false, test: "none" }),
    column(a, { level: "outcome", features_done: 1, features_total: 3, achieved: false, test: "failed" }, { differs: { commits: 6, documents: ["outcomes/OUT-3.md"], things: [] } }),
  ];
  const compare: Compare = { of: OUT3_THING, level: "outcome", columns, below: [{ thing: { kind: "feature", id: "FEA-11", name: "Read with no connection", href: "/p/lantern/f/FEA-11" }, variations: 1, on_dev: 0, href: "/p/lantern/variations?of=FEA-11" }] };
  return { ...outcomePlace({ lines: columns.map((c) => c.line) }), frame: frame([PRODUCTS, LANTERN, { stop: "outcome", id: "OUT-3", name: "Offline", href: "/p/lantern/o/OUT-3" }]), compare };
}

/** Lantern side by side: the main line with figures, and A with none yet. */
export function productCompare(): Compared {
  const a = variation(2, "A", LANTERN_THING, "Try the reading list as a week planner.");
  const none = velocity({ value: null, standing: "none", approx: false });
  const columns = [
    column(mainLine(), { level: "product", velocity: velocity(), pace: banner().pace, estimate: banner().estimate }),
    column(a, { level: "product", velocity: none, pace: { standard_minutes: 60, label: "loop", last: null, loops: [] }, estimate: { ...banner().estimate, date: null, reason: "no_dated_release", due: null } }),
  ];
  const compare: Compare = {
    of: LANTERN_THING,
    level: "product",
    columns,
    below: [
      { thing: OUT3_THING, variations: 1, on_dev: 0, href: "/p/lantern/variations?of=OUT-3" },
      { thing: FEA9_THING, variations: 2, on_dev: 1, href: FEA9_COMPARE },
    ],
  };
  return { ...productPlace({ lines: columns.map((c) => c.line) }), compare };
}
