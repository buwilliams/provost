// Made-up lines for the tests: the main line of the made-up Lantern and its variations. Nothing here is real.

import type { LineDev, LineRow, ThingLink } from "../src/api";

const MADE = Date.UTC(2026, 2, 20, 9, 0);

export const NOT_ON_DEV: LineDev = { state: "not_on_dev", his: true, address: null, form: null, month_cents: null, hour_cents: null, since_ms: null, owed: null, spent_cents: 0 };
export const MAIN_DEV: LineDev = { state: "no_dev", his: false, address: null, form: null, month_cents: null, hour_cents: null, since_ms: null, owed: null, spent_cents: 0 };

export const LANTERN_THING: ThingLink = { kind: "product", id: "lantern", name: "Lantern", href: "/p/lantern" };
export const OUT3_THING: ThingLink = { kind: "outcome", id: "OUT-3", name: "Offline", href: "/p/lantern/o/OUT-3" };
export const FEA9_THING: ThingLink = { kind: "feature", id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" };

/** The main line, as a page of `href` gives it: the base line of every list of lines. */
export function mainLine(href = "/p/lantern", over: Partial<LineRow> = {}): LineRow {
  return {
    n: 1,
    main: true,
    letter: null,
    words: null,
    state: "live",
    of: null,
    href,
    compare_href: "/p/lantern/variations",
    made_ms: null,
    made_from: null,
    in_view: true,
    running: 0,
    waiting_for_room: false,
    behind: null,
    chosen: null,
    set_aside_ms: null,
    dev: MAIN_DEV,
    ...over,
  };
}

/** A variation of a thing: line `n`, named `letter`, made from the main line, live and not on DEV unless said otherwise. */
export function variation(n: number, letter: string, of: ThingLink, words: string, over: Partial<LineRow> = {}): LineRow {
  return {
    n,
    main: false,
    letter,
    words,
    state: "live",
    of,
    href: of.href + "?v=" + n,
    compare_href: "/p/lantern/variations" + (of.kind === "product" ? "" : "?of=" + of.id),
    made_ms: MADE,
    made_from: { line: 1, change: 140, letter: null, main: true },
    in_view: false,
    running: 0,
    waiting_for_room: false,
    behind: null,
    chosen: null,
    set_aside_ms: null,
    dev: NOT_ON_DEV,
    ...over,
  };
}
