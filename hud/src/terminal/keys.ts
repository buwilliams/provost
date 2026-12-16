// What he types, pastes or resizes, on its way to the session: bytes, in base64, by `session/type`,
// ONE call at a time and in order. What comes while a call is in flight is joined and sent after it.
// Nothing typed is kept here past its call: no storage, no log.

/** The most bytes of keys one call carries. */
export const MOST_BYTES = 64 * 1024;

/** One call's body, without the Product and the run. */
export interface Typed {
  data?: string;
  cols?: number;
  rows?: number;
}

/** What xterm gives as text (keys, a paste), as the bytes the program reads: UTF-8. */
export function bytesOfText(text: string): Uint8Array {
  return new TextEncoder().encode(text);
}

/** What xterm gives as "binary" (some mouse reports): each character is one byte. */
export function bytesOfBinary(text: string): Uint8Array {
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i) & 0xff;
  return bytes;
}

export function toBase64(bytes: Uint8Array): string {
  let text = "";
  const step = 0x8000;
  for (let i = 0; i < bytes.length; i += step) text += String.fromCharCode(...bytes.subarray(i, i + step));
  return btoa(text);
}

export interface Keys {
  /** Bytes he typed or pasted. */
  type(bytes: Uint8Array): void;
  /** His window's size; of several that wait, only the newest is sent. */
  size(cols: number, rows: number): void;
  /** The session ended or the page is left: nothing more is sent, and what waited is dropped. */
  stop(): void;
}

/**
 * `send` makes one call and settles when the kernel has answered it. When a call fails, what waited behind
 * it is dropped with it (keys that follow lost keys would mean something else) and `failed` is told.
 */
export function startKeys(send: (body: Typed) => Promise<void>, failed: (error: unknown) => void): Keys {
  let waiting: Uint8Array[] = [];
  let size: { cols: number; rows: number } | null = null;
  let inFlight = false;
  let stopped = false;

  /** Up to 64 KB of what waits, joined in the order it came. */
  function take(): Uint8Array {
    let room = MOST_BYTES;
    const parts: Uint8Array[] = [];
    while (waiting.length > 0 && room > 0) {
      const next = waiting[0]!;
      if (next.length <= room) {
        parts.push(next);
        waiting.shift();
        room -= next.length;
      } else {
        parts.push(next.subarray(0, room));
        waiting[0] = next.subarray(room);
        room = 0;
      }
    }
    const joined = new Uint8Array(MOST_BYTES - room);
    let at = 0;
    for (const part of parts) {
      joined.set(part, at);
      at += part.length;
    }
    return joined;
  }

  async function pump(): Promise<void> {
    if (inFlight) return;
    inFlight = true;
    try {
      while (!stopped && (waiting.length > 0 || size !== null)) {
        const body: Typed = {};
        if (size !== null) {
          body.cols = size.cols;
          body.rows = size.rows;
          size = null;
        }
        const bytes = take();
        if (bytes.length > 0) body.data = toBase64(bytes);
        try {
          await send(body);
        } catch (error) {
          waiting = [];
          size = null;
          if (!stopped) failed(error);
        }
      }
    } finally {
      inFlight = false;
    }
  }

  return {
    type(bytes: Uint8Array): void {
      if (stopped || bytes.length === 0) return;
      waiting.push(bytes);
      void pump();
    },
    size(cols: number, rows: number): void {
      if (stopped) return;
      size = { cols, rows };
      void pump();
    },
    stop(): void {
      stopped = true;
      waiting = [];
      size = null;
    },
  };
}

export function fromBase64(text: string): Uint8Array {
  return Uint8Array.from(atob(text), character => character.charCodeAt(0));
}
