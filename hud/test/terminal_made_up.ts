// Made-up terminals for the tests: a screen that stands in for xterm, a stream that stands in for EventSource,
// and a terminal's row. No program is run for them.

import type { RunRead, RunRow, TerminalTop } from "../src/api";
import { toBase64 } from "../src/terminal/keys";
import type { TermScreen } from "../src/terminal/screen";
import { LANTERN, PRODUCTS, frame } from "./frame_made_up";
import { run } from "./runs_made_up";

/** His terminal RUN-12, opened at FEA-9 of Lantern. */
export function terminal(n = 12, over: Partial<RunRow> = {}): RunRow {
  return run(n, {
    kind: "terminal",
    href: "/p/lantern/terminal/RUN-" + n,
    task: null,
    at: { id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" },
    role: null,
    in_flight: null,
    can: { halt: true, open_session: false, open_session_why: "live" },
    ...over,
  });
}

export function terminalRead(row: RunRow = terminal()): RunRead {
  return { frame: frame([PRODUCTS, LANTERN]), run: row, package: null, events: [], events_total: 0, events_more: false, commits: [], checks: [], dev: null, diff: null };
}

export function top(over: Partial<TerminalTop> = {}): TerminalTop {
  return { working_copy: "/srv/provost/work/lantern/line-1", line: 1, branch: "main", pushed_only: false, runs_at_work: [], of_run: null, idle_minutes: 30, deploy_soon: false, ...over };
}

/** What stands in for xterm: it remembers, in order, everything it was asked to do. */
export class FakeScreen implements TermScreen {
  did: string[] = [];
  written: Uint8Array[] = [];
  size = { cols: 120, rows: 40 };
  disposed = false;
  private keys: ((bytes: Uint8Array) => void) | null = null;
  private title: ((title: string) => void) | null = null;
  write(bytes: Uint8Array, then?: () => void): void {
    this.did.push("write " + bytes.length);
    this.written.push(bytes);
    then?.();
  }
  reset(): void {
    this.did.push("reset");
  }
  resize(cols: number, rows: number): void {
    this.did.push("resize " + cols + "x" + rows);
  }
  fit(): { cols: number; rows: number } {
    this.did.push("fit");
    return this.size;
  }
  onKeys(listener: (bytes: Uint8Array) => void): void {
    this.keys = listener;
  }
  onTitle(listener: (title: string) => void): void {
    this.title = listener;
  }
  focus(): void {}
  dispose(): void {
    this.disposed = true;
  }
  /** He types this. */
  typed(text: string): void {
    this.keys!(new TextEncoder().encode(text));
  }
  /** The program names its window. */
  titled(title: string): void {
    this.title!(title);
  }
  text(): string {
    return this.written.map((bytes) => new TextDecoder().decode(bytes)).join("");
  }
}

/** What stands in for EventSource: the test says what the kernel sends. */
export class FakeEvents {
  static made: FakeEvents[] = [];
  listeners = new Map<string, (event: MessageEvent) => void>();
  onopen: ((event: Event) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  readyState = 1;
  constructor(readonly url: string) {
    FakeEvents.made.push(this);
  }
  addEventListener(type: string, listener: (event: MessageEvent) => void): void {
    this.listeners.set(type, listener);
  }
  close(): void {
    this.readyState = 2;
  }
  say(type: string, data: unknown): void {
    this.listeners.get(type)!({ data: JSON.stringify(data) } as MessageEvent);
  }
  screen(text: string, over: { ended?: boolean; top?: TerminalTop; cols?: number; rows?: number } = {}): void {
    this.say("screen", { cols: over.cols ?? 80, rows: over.rows ?? 24, data: toBase64(new TextEncoder().encode(text)), ended: over.ended ?? false, top: over.top ?? top() });
  }
  out(text: string): void {
    this.say("out", { data: toBase64(new TextEncoder().encode(text)) });
  }
  drop(closed: boolean): void {
    this.readyState = closed ? 2 : 0;
    this.onerror?.({} as Event);
  }
}
