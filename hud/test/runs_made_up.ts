// Made-up runs for the tests: runs of the Product named Lantern, which exists nowhere. No model was ever called for them.

import type { AgentPackage, CommitRow, DevServes, RunEvent, RunRead, RunRow, Work } from "../src/api";
import { LANTERN, PRODUCTS, T0, frame } from "./frame_made_up";

export function run(n: number, over: Partial<RunRow> = {}): RunRow {
  return {
    id: "RUN-" + n,
    product: { id: "lantern", name: "Lantern", href: "/p/lantern" },
    href: "/p/lantern/run/RUN-" + n,
    kind: "worker",
    line: 1,
    task: { id: "TSK-8", name: "Invitations: the reader's name on the link", href: "/p/lantern/t/TSK-8" },
    at: null,
    role: "builder",
    machine: { id: "here", name: "this machine", here: true },
    state: "running",
    waiting_for: null,
    made_ms: T0 - 5 * 60000,
    started_ms: T0 - 4 * 60000,
    ended_ms: null,
    last_heard_ms: T0 - 20000,
    in_flight: "cargo test",
    attempts: 1,
    woke: null,
    end: null,
    cost_cents: null,
    cost_counted: false,
    paid_by: "sign_in",
    session: "0b1e6f6e-7a0c-4f3e-9d53-1c2a4a6f0e11",
    of_run: null,
    held_by: null,
    can: { halt: true, open_session: false, open_session_why: "live" },
    ...over,
  };
}

/** A run that has ended, with a cost. */
export function ended(n: number, how: NonNullable<RunRow["end"]>["how"], over: Partial<RunRow> = {}): RunRow {
  return run(n, {
    state: how === "finished" || how === "turn" ? "finished"
      : over.end?.at_its_limit || ["halted", "parked", "idle", "closed", "dollar_cap", "time_cap"].includes(how) ? "stopped" : "failed",
    in_flight: null,
    ended_ms: T0 - 60 * 60000,
    end: { how, turn: null, note: null },
    cost_cents: 42,
    cost_counted: true,
    can: { halt: false, open_session: true, open_session_why: null },
    ...over,
  });
}

export function work(over: Partial<Work> = {}): Work {
  return {
    running: 0,
    waiting: 0,
    hold: "none",
    hold_since_ms: null,
    hold_from_start: false,
    coordinating: { at_work: null, last: null, wake_at_ms: null, wake_reason: null },
    owed: { ready: 0, his: 0, stopped: 0, idle_sessions: 0, last_end_ms: null },
    again_at_ms: null,
    machine: { id: "here", name: "this machine", here: true, state: "heard" },
    nothing_left: false,
    parked_features: 0,
    parked: [],
    features_left: 0,
    short: null,
    not_pushed: null,
    ...over,
  };
}

export function event(seq: number, over: Partial<RunEvent> = {}): RunEvent {
  return { seq, at_ms: T0 - 4 * 60000 + seq * 1000, runner_ms: null, kind: "command", tool: "Bash", text: "step " + seq, seconds: 2, ok: true, cut: false, ...over };
}

export function commit(n: number, over: Partial<CommitRow> = {}): CommitRow {
  const hash = String(n).repeat(40).slice(0, 40);
  return { commit: hash, short: hash.slice(0, 9), subject: "Commit " + n, at_ms: T0 - 2 * 60000, run: "RUN-7", branch: "provost/line-1", pushed: true, on_main: false, files: 2, added: 14, removed: 3, ...over };
}

export const DEV: DevServes = { commit: "9".repeat(40), at_ms: T0 - 30 * 60000, claimed: false, same_as_main: true };

export function agentPackage(over: Partial<AgentPackage> = {}): AgentPackage {
  return {
    sent_ms: T0 - 4 * 60000,
    bytes: 2140,
    text: "# Your Task: TSK-8\n\nPut the reader's name on the link.",
    made_of: { task: "TSK-8", docs: [{ name: "features/FEA-9.md", revision: 3, bytes: 1200, whole: true }, { name: "vision.md", revision: 2, bytes: 800, whole: false }], words: [], on_dev: false },
    ...over,
  };
}

export function runRead(over: Partial<RunRead> = {}): RunRead {
  return {
    frame: frame([PRODUCTS, LANTERN]),
    run: run(7),
    package: agentPackage(),
    events: [event(1, { kind: "start", tool: null, text: "started", seconds: null, ok: null }), event(2), event(3)],
    events_total: 3,
    events_more: false,
    commits: [],
    checks: [],
    dev: null,
    diff: null,
    ...over,
  };
}
