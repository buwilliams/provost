// The terminal's output: one EventSource on /terminal/{run}/stream. The kernel sends the screen it holds
// first, then bytes as they come. Bytes stay bytes from the wire to xterm's write: a character whose bytes
// arrive in two events is put together by xterm, never cut here.

import type { RunHow, TerminalTop } from "../api";

export function fromBase64(text: string): Uint8Array {
  const raw = atob(text);
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  return bytes;
}

/** The first event of every connection: what the kernel holds of the screen. */
export interface Screen {
  cols: number;
  rows: number;
  bytes: Uint8Array;
  ended: boolean;
  top: TerminalTop;
}

/** The part of EventSource this file uses, so a test can stand in for it. */
export interface Source {
  addEventListener(type: string, listener: (event: MessageEvent) => void): void;
  onopen: ((event: Event) => void) | null;
  onerror: ((event: Event) => void) | null;
  readyState: number;
  close(): void;
}

export interface StreamOptions {
  open: () => Source;
  /** The screen as the kernel holds it: the page clears its own and writes this before anything else. */
  screen: (screen: Screen) => void;
  out: (bytes: Uint8Array) => void;
  top: (top: TerminalTop) => void;
  /** The session ended; the stream is closed and is not opened again. */
  end: (how: RunHow) => void;
  /** Told false when the stream has dropped and true when a screen has come again. */
  live: (on: boolean) => void;
  /** The kernel refused the stream outright. Answers whether to try again (false: it ended, or he must sign in again). */
  refused: () => Promise<boolean>;
  /** An event that could not be read. */
  unreadable: (what: string) => void;
}

export interface TerminalStream {
  stop(): void;
}

const CLOSED = 2;
const REOPEN_MS = 3000;

export function terminalAddress(product: string, run: string): string {
  return "/terminal/" + encodeURIComponent(run) + "/stream?product=" + encodeURIComponent(product);
}

export function startStream(options: StreamOptions): TerminalStream {
  let source: Source | null = null;
  let stopped = false;
  let reopening: ReturnType<typeof setTimeout> | null = null;

  /** An event's data, read; null (and said) when it cannot be. */
  function read<T>(event: MessageEvent, what: string): T | null {
    try {
      return JSON.parse(String(event.data)) as T;
    } catch {
      options.unreadable(what);
      return null;
    }
  }

  function bytesOf(data: unknown, what: string): Uint8Array | null {
    try {
      if (typeof data !== "string") throw new Error("no data");
      return fromBase64(data);
    } catch {
      options.unreadable(what);
      return null;
    }
  }

  function open(): void {
    const opened = options.open();
    source = opened;
    opened.addEventListener("screen", (event) => {
      const said = read<{ cols: number; rows: number; data: string; ended: boolean; top: TerminalTop }>(event, "screen");
      if (said === null) return;
      const bytes = bytesOf(said.data, "screen");
      if (bytes === null) return;
      options.live(true);
      options.screen({ cols: said.cols, rows: said.rows, bytes, ended: said.ended, top: said.top });
    });
    opened.addEventListener("out", (event) => {
      const said = read<{ data: string }>(event, "out");
      const bytes = said === null ? null : bytesOf(said.data, "out");
      if (bytes !== null) options.out(bytes);
    });
    opened.addEventListener("top", (event) => {
      const top = read<TerminalTop>(event, "top");
      if (top !== null) options.top(top);
    });
    opened.addEventListener("end", (event) => {
      const said = read<{ how: RunHow }>(event, "end");
      stop();
      options.end(said?.how ?? "closed");
    });
    opened.onerror = () => {
      if (stopped || source !== opened) return;
      options.live(false);
      // EventSource connects again by itself, and the new `screen` draws the terminal afresh.
      // It does not when the kernel refused it outright: then the page learns why and says whether to try again.
      if (opened.readyState !== CLOSED) return;
      void options.refused().then((again) => {
        if (stopped || source !== opened || !again) return;
        reopening = setTimeout(() => {
          reopening = null;
          if (!stopped && source === opened) open();
        }, REOPEN_MS);
      });
    };
  }

  function stop(): void {
    stopped = true;
    if (reopening !== null) clearTimeout(reopening);
    source?.close();
  }

  open();
  return { stop };
}
