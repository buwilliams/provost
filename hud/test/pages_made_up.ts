// Made-up rows for the tests of the pages down the rail: the Product named Lantern, which exists nowhere.

import type { AskRow, CheckRow, DocRef, FeatureRow, History, HistoryRow, LineRow, Needs, OutcomeRow, PlaceAt, ReleaseRow, TaskRow } from "../src/api";
import { mainLine } from "./lines_made_up";
import { work } from "./runs_made_up";
import { FEA8, LANTERN, OUT2, PRODUCTS, REL2, T0, TSK6, banner, frame, velocity } from "./frame_made_up";

export const MAIN: LineRow[] = [mainLine()];

export function outcome(n: number, over: Partial<OutcomeRow> = {}): OutcomeRow {
  return { id: "OUT-" + n, name: "Outcome " + n, href: "/p/lantern/o/OUT-" + n, features_done: 1, features_total: 2, achieved: false, test: "none", needs: 0, variations: 0, ...over };
}

export function release(n: number, over: Partial<ReleaseRow> = {}): ReleaseRow {
  return {
    id: "REL-" + n,
    name: "Release " + n,
    href: "/p/lantern/r/REL-" + n,
    state: "open",
    starts: "2026-03-11",
    due: "2026-03-30",
    met_ms: null,
    current: false,
    features_done: 4,
    features_total: 6,
    cap_cents: 100000,
    spent_cents: 37950,
    spent_whole_cents: 69950,
    needs: 0,
    ...over,
  };
}

export function feature(n: number, over: Partial<FeatureRow> = {}): FeatureRow {
  return {
    id: "FEA-" + n,
    name: "Feature " + n,
    href: "/p/lantern/f/FEA-" + n,
    outcome: "OUT-2",
    release: "REL-2",
    status: "done",
    since_ms: Date.UTC(2026, 2, 19, 9, 0),
    check: "passed",
    tasks_open: 0,
    tasks_done: 0,
    tasks_total: 0,
    needs: 0,
    variations: 0,
    ...over,
  };
}

export function task(n: number, over: Partial<TaskRow> = {}): TaskRow {
  return {
    id: "TSK-" + n,
    name: "Task " + n,
    href: "/p/lantern/t/TSK-" + n,
    role: "builder",
    loop: "LOOP-4",
    state: "finished",
    result: "Built.",
    landed_ms: Date.UTC(2026, 2, 20, 9, 0),
    claimed: false,
    open: false,
    ...over,
  };
}

export function check(n: number, over: Partial<CheckRow> = {}): CheckRow {
  return { id: "CHK-" + n, name: "The full check", kind: "full", passed: true, at_ms: Date.UTC(2026, 2, 19, 10, 0), by: "checker", minutes: 14, ...over };
}

export function doc(name: string): DocRef {
  return { name, revision: 3, bytes: 120, changed_ms: Date.UTC(2026, 2, 19, 16, 0) };
}

export function ask(n: number, over: Partial<AskRow> = {}): AskRow {
  return {
    id: "ASK-" + n,
    state: "open",
    holds: false,
    kind: "choice",
    question: "Question " + n + "?",
    default: null,
    means: null,
    ran_on_default: false,
    line: 1,
    raised_ms: Date.UTC(2026, 2, 20, 14, 20),
    raised_by: "builder",
    thing: { kind: "feature", id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" },
    href: "/p/lantern/needs/ASK-" + n,
    his_alone: false,
    answer: null,
    decided_ms: null,
    settled_by: null,
    vetted_ms: null,
    gives: null,
    secret_name: null,
    ...over,
  };
}

export function entry(n: number, over: Partial<HistoryRow> = {}): HistoryRow {
  return {
    n,
    at_ms: T0 - (200 - n) * 60000,
    happened_ms: null,
    line: 1,
    command: "feature status",
    cause: null,
    who: { kind: "agent", name: "builder on the main line" },
    things: [{ kind: "feature", id: "FEA-8", name: "Comments on a shared book", href: "/p/lantern/f/FEA-8" }],
    changed: [{ kind: "feature", id: "FEA-8", field: "status", from: "building", to: "done" }],
    ...over,
  };
}

export function productPlace(over: Partial<PlaceAt<"product">["page"]> = {}): PlaceAt<"product"> {
  return {
    frame: frame([PRODUCTS, LANTERN]),
    stop: "product",
    page: {
      thing: { id: "lantern", name: "Lantern", text: "A made-up reading-list app.", remote: null, main_branch: "main" },
      lines: MAIN,
      outcomes: [outcome(1, { name: "Reading list", features_done: 5, features_total: 5, achieved: true, test: "passed" }), outcome(2, { name: "Sharing", features_done: 4, features_total: 6 }), outcome(3, { test: "failed" })],
      releases: [
        release(1, { name: "First light", state: "met", starts: "2026-03-01", due: "2026-03-10", met_ms: Date.UTC(2026, 2, 10, 18, 0), features_done: 4, features_total: 4, cap_cents: 40000, spent_cents: 32000, spent_whole_cents: 32000 }),
        release(2, { name: "Shelves", current: true, needs: 1 }),
        release(3, { name: "Later", starts: null, due: null, features_done: 0, features_total: 2, cap_cents: 150000, spent_cents: 37950 }),
        release(4, { name: "Sync", starts: "2026-03-15", due: "2026-04-10", features_done: 1, features_total: 2, cap_cents: null, spent_cents: null, spent_whole_cents: null }),
      ],
      features: [feature(7), feature(8, { check: "none" }), feature(9, { status: "building", check: "none", tasks_open: 1, needs: 1 }), feature(11, { outcome: "OUT-3", release: "REL-3", status: "planned", check: "none" })],
      doc: null,
      work: work(),
      runs: [],
      terminals: [],
      bring: null,
      ...over,
    },
  };
}

export function outcomePlace(over: Partial<PlaceAt<"outcome">["page"]> = {}): PlaceAt<"outcome"> {
  return {
    frame: frame([PRODUCTS, LANTERN, OUT2]),
    stop: "outcome",
    page: {
      thing: outcome(2, { name: "Sharing", features_done: 4, features_total: 6, needs: 1 }),
      lines: MAIN,
      // Given in the order of their numbers; FEA-3 and FEA-12 sit in other Releases than their neighbours.
      features: [feature(3, { release: "REL-1" }), feature(7), feature(8), feature(9, { status: "building" }), feature(12, { release: null, status: "planned" }), feature(15, { release: "REL-1" })],
      doc: null,
      ...over,
    },
  };
}

export function releasePlace(over: Partial<PlaceAt<"release">["page"]> = {}): PlaceAt<"release"> {
  const own = velocity({ of: { kind: "release", id: "REL-2", name: "Shelves" }, value: 0.120588, time: { value: 0.525, days_gone: 10.5, days_total: 20, starts: "2026-03-11", due: "2026-03-30" }, cost: { value: 0.558088, spent_cents: 69950, spent_at_start_cents: 32000, cap_cents: 100000, approx: true }, scope: { value: 0.666667, done: 4, of: 6 } });
  return {
    frame: frame([PRODUCTS, LANTERN, REL2]),
    stop: "release",
    page: { thing: release(2, { name: "Shelves", current: true }), features: [feature(7), feature(8, { outcome: "OUT-1" })], doc: null, velocity: own, ...over },
  };
}

export function featurePlace(over: Partial<PlaceAt<"feature">["page"]> = {}): PlaceAt<"feature"> {
  return {
    frame: frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8]),
    stop: "feature",
    page: {
      thing: feature(8, { name: "Comments on a shared book", since_ms: Date.UTC(2026, 2, 20, 9, 0), check: "none", tasks_done: 2, tasks_total: 2 }),
      outcome: { id: "OUT-2", name: "Sharing", href: "/p/lantern/o/OUT-2" },
      release: { id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" },
      lines: MAIN,
      tasks: [task(6, { name: "Comments under a shared book" }), task(7)],
      passes: [],
      checks: [check(5)],
      doc: null,
      runs: [],
      ...over,
    },
  };
}

export function taskPlace(over: Partial<PlaceAt<"task">["page"]> = {}): PlaceAt<"task"> {
  return {
    frame: frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8, TSK6]),
    stop: "task",
    page: {
      thing: { ...task(6, { name: "Comments under a shared book" }), text: "A reader who has the link can write a comment." },
      features: [
        { id: "FEA-8", name: "Comments on a shared book", href: "/p/lantern/f/FEA-8" },
        { id: "FEA-10", name: "Stop sharing a list", href: "/p/lantern/f/FEA-10" },
      ],
      feature: "FEA-8",
      loop: banner().pace.last,
      siblings: [task(6, { name: "Comments under a shared book" }), task(7)],
      ...over,
    },
  };
}

export function needsRead(asks: AskRow[]): Needs {
  return { frame: frame([PRODUCTS, LANTERN]), asks, vet: { defaults: [], changes: { not_seen: 0, not_vetted: 0, href: "/p/lantern/changed" }, variations: [], brought: null } };
}

export function historyRead(entries: HistoryRow[], more = false): History {
  return { frame: frame([PRODUCTS, LANTERN]), entries, more };
}

/** A kernel for a test: answers each GET by its path and query from `answers`, and remembers what was asked. */
export function kernel(answers: (address: string) => unknown): { asked: string[]; fetch: typeof fetch } {
  const asked: string[] = [];
  const stand = async (input: RequestInfo | URL): Promise<Response> => {
    const address = String(input);
    asked.push(address);
    const body = answers(address);
    if (body === undefined) return new Response(JSON.stringify({ error: { code: "not_found", message: "text not found" } }), { status: 404 });
    return new Response(JSON.stringify(body), { status: 200 });
  };
  return { asked, fetch: stand as typeof fetch };
}
