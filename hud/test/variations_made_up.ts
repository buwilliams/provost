// Fictional Product copies and DEV options for browser tests.
import type {CompareColumn, Compared, DevForm, DevPreview, Frame, LineDev, LineRow} from "../src/api";
import {banner, velocity} from "./frame_made_up";
import {LANTERN_THING,mainLine,variation} from "./lines_made_up";
import {productPlace} from "./pages_made_up";

export const SINCE = Date.UTC(2026, 2, 20, 13, 5);
export const FEA9_CRUMB = { stop: "feature" as const, id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" };
export const FEA9_PAGE = "/p/lantern/f/FEA-9";
export const FEA9_COMPARE = "/p/lantern/variations?at=FEA-9";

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

export const feaBase = (over: Partial<LineRow> = {}) => mainLine(FEA9_PAGE, { compare_href: FEA9_COMPARE, ...over });
export const feaA = (over: Partial<LineRow> = {}) => variation(4, "A", LANTERN_THING, "Fold each list to one line", { dev: devOf("on_dev"), ...over });
export const feaB = (over: Partial<LineRow> = {}) => variation(5, "B", LANTERN_THING, "One table for the whole list", over);

export function column(line:LineRow):CompareColumn {
  const own=!line.main;
  return {
    line, tries:line.words,
    standing:{level:"product",velocity:velocity(),pace:banner().pace,estimate:banner().estimate},
    differs:own?{commits:0,documents:[],things:[]}:null,
    can_choose:own && line.dev.state==="not_on_dev",
    can_bring_back:line.state==="set_aside",
    can_delete:own && line.state==="set_aside",
  };
}

export function productCompare(
  columns=[column(mainLine()),column(variation(2,"A",LANTERN_THING,"Try the reading list as a week planner."))],
  frameOver:Partial<Frame>={}
):Compared {
  const place=productPlace({lines:columns.map(c=>c.line)});
  return {...place,frame:{...place.frame,...frameOver},compare:{of:LANTERN_THING,level:"product",columns}};
}

export function copies(columns=[column(feaBase()),column(feaA()),column(feaB())],over:Partial<Frame>={}) {
  return productCompare(columns,over);
}
