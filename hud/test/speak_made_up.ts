// Made-up words for the right rail's tests, a kernel that answers them, and a stream driven by hand.

import { vi } from "vitest";
import type { Conversation, ReplyRow, SayRow, ThingLink } from "../src/api";
import { startLive } from "../src/live";
import type { Live, Source } from "../src/live";
import { frame, LANTERN, PRODUCTS, T0 } from "./frame_made_up";

export const LANTERN_LINK: ThingLink = { kind: "product", id: "lantern", name: "Lantern", href: "/p/lantern" };
export const FEA8_LINK: ThingLink = { kind: "feature", id: "FEA-8", name: "Comments on a shared book", href: "/p/lantern/f/FEA-8" };

export function reply(n: number, over: Partial<ReplyRow> = {}): ReplyRow {
  return { id: "RPL-" + n, at_ms: T0 + n * 60000, by: "provost", text: "Reply " + n + ".", will: null, intervention: "none", placed: null, did: [], offers: [], can_take_back: false, ...over };
}

export function say(n: number, over: Partial<SayRow> = {}): SayRow {
  return {
    id: "SAY-" + n,
    line: 1,
    text: "Words " + n + ".",
    said_ms: T0 + n * 60000,
    from: "hud",
    level: FEA8_LINK,
    at: FEA8_LINK,
    ask: null,
    pointed: null,
    outside: false,
    taken_back_ms: null,
    turn: { state: "answered", run: null, href: null },
    replies: [],
    ...over,
  };
}

export function conversation(says: SayRow[], over: Partial<Conversation> = {}): Conversation {
  return { frame: frame([PRODUCTS, LANTERN]), about: null, says, more: false, ...over };
}

export interface Called {
  method: string;
  /** The address without its query: "/api/say". */
  path: string;
  query: URLSearchParams;
  body: Record<string, unknown> | null;
  key: string | null;
}

type Answer = unknown | { status: number; body: unknown };

/**
 * A kernel for one test: every call is kept, and answered by the handler for its "<METHOD> <path>".
 * A handler may return a promise, so a test can hold an answer back.
 */
export function kernelOf(handlers: Record<string, (call: Called) => Answer | Promise<Answer>>): Called[] {
  const calls: Called[] = [];
  vi.stubGlobal("fetch", async (input: RequestInfo | URL, init: RequestInit = {}) => {
    const url = new URL(String(input), "http://provost.test");
    const headers = (init.headers ?? {}) as Record<string, string>;
    const call: Called = { method: init.method ?? "GET", path: url.pathname, query: url.searchParams, body: typeof init.body === "string" ? JSON.parse(init.body) : null, key: headers["Idempotency-Key"] ?? null };
    calls.push(call);
    const handler = handlers[call.method + " " + call.path];
    if (handler === undefined) return new Response(JSON.stringify({ error: { code: "not_found", message: "The test's kernel has no " + call.path + "." } }), { status: 404 });
    const answer = await handler(call);
    if (answer !== null && typeof answer === "object" && "status" in answer && "body" in answer) {
      const refused = answer as { status: number; body: unknown };
      return new Response(JSON.stringify(refused.body), { status: refused.status });
    }
    return new Response(JSON.stringify(answer), { status: 200 });
  });
  return calls;
}

/** A stream the test drives by hand. */
export class FakeSource implements Source {
  onopen: ((event: Event) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  readyState = 1;
  private heard = new Map<string, (event: MessageEvent) => void>();
  addEventListener(type: string, listener: (event: MessageEvent) => void): void {
    this.heard.set(type, listener);
  }
  close(): void {}
  tell(type: string, data: unknown): void {
    this.heard.get(type)?.({ data: JSON.stringify(data) } as MessageEvent);
  }
}

/** The live stream as main.tsx starts it, with a page that reads nothing: only the rail's listeners are under test. */
export function stream(): { source: FakeSource; live: Live } {
  const source = new FakeSource();
  const live = startLive({ open: () => source, view: () => ({ product: "lantern", every: false, products: false }), again: () => {}, since: async () => ({ product: "lantern", change: 0, gap: false, changes: [] }), live: () => {} });
  return { source, live };
}

/** Wait until what is asked for holds, or fail saying what was waited for. */
export async function until(what: string, holds: () => boolean): Promise<void> {
  for (let i = 0; i < 200; i++) {
    if (holds()) return;
    await new Promise((done) => setTimeout(done, 2));
  }
  throw new Error("never came: " + what);
}

export function type(box: HTMLTextAreaElement, text: string): void {
  box.value = text;
  box.dispatchEvent(new Event("input", { bubbles: true }));
}

/** Press Enter in the box; answers whether the box took the key for itself (so no new line is made). */
export function enter(box: HTMLTextAreaElement, shift = false): boolean {
  const key = new KeyboardEvent("keydown", { key: "Enter", shiftKey: shift, bubbles: true, cancelable: true });
  box.dispatchEvent(key);
  return key.defaultPrevented;
}
