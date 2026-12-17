// The window's door. It is a caller of its own kind: it trades a one-time code for a session, keeps the token in
// this frame's own sessionStorage (never a cookie), and sends it as a Bearer header on every call. The kernel lets
// it do only the window's few commands, for its own Product and line.

import { ApiError } from "../api";
import type { ErrorCode, Query, WindowSession } from "../api";

const KEY = "provost-window";
export const FEEDBACK_KEY = "provost-feedback";

function forgetFeedback() {
  try { sessionStorage.removeItem(FEEDBACK_KEY); } catch { /* Storage is optional. */ }
}

/** The session is over: the code was refused, or a call was answered 401. */
export class Ended extends Error {
  constructor() {
    super("This window's session has ended.");
    this.name = "Ended";
  }
}

// A browser may refuse a framed page its storage; the session is then held for this one page only.
let held: string | null = null;
const store = {
  get(): string | null {
    try {
      return window.sessionStorage.getItem(KEY);
    } catch {
      return held;
    }
  },
  set(value: string | null): void {
    held = value;
    try {
      if (value === null) window.sessionStorage.removeItem(KEY);
      else window.sessionStorage.setItem(KEY, value);
    } catch {
      // Held above instead.
    }
  },
};

function kept(): WindowSession | null {
  const text = store.get();
  if (text === null) return null;
  try {
    const session = JSON.parse(text) as WindowSession;
    return typeof session.token === "string" && typeof session.product === "string" && typeof session.dev_origin === "string" ? session : null;
  } catch {
    return null;
  }
}

/** The DEV origin of the session last held here, for the one message that says the window has ended. */
export function lastDevOrigin(): string | null {
  return kept()?.dev_origin ?? null;
}

/**
 * Come in: with a code in the address ("#code=..."), trade it once and keep the session; with none, use the session
 * this frame already holds. A refused code, or no session, is the end.
 */
export async function enter(hash: string): Promise<WindowSession> {
  const code = hash.startsWith("#code=") ? decodeURIComponent(hash.slice("#code=".length)) : null;
  if (code === null) {
    const session = kept();
    if (session === null) throw new Ended();
    return session;
  }
  forgetFeedback();
  // The code is good once: it leaves the address before it is sent.
  window.history.replaceState(null, "", window.location.pathname);
  let response: Response;
  try {
    response = await fetch("/window/session", { method: "POST", headers: { Accept: "application/json", "Content-Type": "application/json" }, body: JSON.stringify({ code }) });
  } catch {
    throw new ApiError(0, "unreadable", "Provost could not be reached.");
  }
  if (!response.ok) {
    store.set(null);
    throw new Ended();
  }
  const session = (await response.json()) as WindowSession;
  store.set(JSON.stringify(session));
  return session;
}

/** Forget the session held here. */
export function leave(): void {
  forgetFeedback();
  store.set(null);
}

async function answer<T>(response: Response): Promise<T> {
  if (response.status === 401) {
    leave();
    throw new Ended();
  }
  let body: unknown;
  try {
    body = await response.json();
  } catch {
    throw new ApiError(response.status, "unreadable", "Provost's answer could not be read (status " + response.status + ").");
  }
  if (response.ok) return body as T;
  const error = (body as { error?: { code?: ErrorCode; message?: string; detail?: Record<string, unknown> } }).error;
  if (!error || typeof error.code !== "string" || typeof error.message !== "string") {
    throw new ApiError(response.status, "unreadable", "Provost refused without saying why (status " + response.status + ").");
  }
  throw new ApiError(response.status, error.code, error.message, error.detail ?? {});
}

async function send(address: string, init: RequestInit): Promise<Response> {
  try {
    return await fetch(address, { credentials: "omit", ...init });
  } catch {
    throw new ApiError(0, "unreadable", "Provost could not be reached.");
  }
}

export interface Door {
  read<T>(name: string, query: Query): Promise<T>;
  change<T>(name: string, body: object): Promise<T>;
}

/** The calls of one session: every one carries its token, and names its Product and line. */
export function doorOf(session: WindowSession): Door {
  const bearer = { Accept: "application/json", Authorization: "Bearer " + session.token };
  return {
    async read<T>(name: string, query: Query): Promise<T> {
      const pairs = new URLSearchParams();
      for (const [key, value] of Object.entries(query)) {
        if (value !== null && value !== undefined && value !== "") pairs.set(key, String(value));
      }
      return answer<T>(await send("/api/" + name + "?" + pairs.toString(), { method: "GET", headers: bearer }));
    },
    async change<T>(name: string, body: object): Promise<T> {
      return answer<T>(
        await send("/api/" + name, {
          method: "POST",
          headers: { ...bearer, "Content-Type": "application/json", "Idempotency-Key": crypto.randomUUID() },
          body: JSON.stringify(body),
        }),
      );
    },
  };
}
