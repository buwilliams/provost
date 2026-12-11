// Made-up answers for the tests of Leaving, the limits and the machines: Lantern, which exists nowhere,
// and machines that exist nowhere. No model was ever called for them.

import type { Leaving, LeavingStop, MachineRow } from "../src/api";
import { LANTERN, PRODUCTS, T0, banner, frame } from "./frame_made_up";
import { token } from "./figures_made_up";
import { work } from "./runs_made_up";

export function stop(what: LeavingStop["what"], over: Partial<LeavingStop> = {}): LeavingStop {
  return { what, holds_now: false, room_cents: null, at_ms: null, ...over };
}

export function machine(n: number, over: Partial<MachineRow> = {}): MachineRow {
  const here = n === 0;
  return {
    id: here ? "here" : "mac-" + n,
    name: here ? "this machine" : "machine " + n,
    here,
    state: "heard",
    heard_ms: T0 - 60000,
    version: "0.1.0",
    free_memory_mb: 9120,
    free_disk_mb: 182400,
    unpushed_commits: 0,
    running: 0,
    waiting: 0,
    limits: { runs_at_once: 2, memory_floor_mb: 1536, disk_floor_mb: 5000, lost_minutes: 30 },
    lines: [],
    token: here ? null : token(100 + n, { kind: "runner", name: "machine " + n, product: "", line: 0 }),
    start_command: here ? null : "PROVOST_HOME=~/.provost-runner PROVOST_URL=http://127.0.0.1:8790 PROVOST_TOKEN=<the token> provost runner",
    ...over,
  };
}

export function leavingRead(over: Partial<Leaving> = {}): Leaving {
  return {
    frame: frame([PRODUCTS, LANTERN]),
    verdict: "nothing_runs",
    work: work(),
    goes_on: [],
    ready: [],
    stops: [],
    terminals: [],
    rate: { cents_per_hour: 64, from_ms: Date.UTC(2026, 2, 20, 8, 5), to_ms: Date.UTC(2026, 2, 20, 9, 41), runs: 3 },
    thrashing: { label: "batch", features: [], open_tasks: 1, idle_sessions: 0, problem: false },
    room: { nearest_cap: { release: "REL-2", cap_cents: 100000, room_cents: 29550 } },
    limits: {
      stretch: null,
      run: { stall_minutes: 15 },
      terminal_idle_minutes: 30,
      starts_per_minute: 4,
      caps: [
        { release: "REL-2", name: "Shelves", cap_cents: 100000, room_cents: 29550, nearest: true },
        { release: "REL-3", name: "Later", cap_cents: 150000, room_cents: 79550, nearest: false },
      ],
    },
    machines: [machine(0)],
    record: banner().record,
    devs_up: 0,
    ...over,
  };
}

export const STRETCH = { cents: 2000, set_ms: Date.UTC(2026, 2, 21, 11, 50), spent_since_cents: 500, room_cents: 1500 };
