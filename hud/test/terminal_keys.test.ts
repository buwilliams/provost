// What he types on its way to the session: one call at a time, in order, what came meanwhile joined,
// at most 64 KB a call, and nothing after the session ended.

import { describe, expect, it } from "vitest";
import { MOST_BYTES, bytesOfBinary, bytesOfText, startKeys, toBase64 } from "../src/terminal/keys";
import type { Typed } from "../src/terminal/keys";
import { fromBase64 } from "../src/terminal/stream";

/** A kernel whose every call waits until the test lets it go. */
function slowKernel() {
  const calls: Typed[] = [];
  const waiting: { done: () => void; fail: (error: unknown) => void }[] = [];
  const send = (body: Typed) =>
    new Promise<void>((done, fail) => {
      calls.push(body);
      waiting.push({ done, fail });
    });
  const settle = async (fail?: unknown) => {
    const next = waiting.shift()!;
    if (fail !== undefined) next.fail(fail);
    else next.done();
    await new Promise((r) => setTimeout(r, 0));
  };
  return { calls, send, settle, inFlight: () => waiting.length };
}

const typed = (call: Typed) => new TextDecoder().decode(fromBase64(call.keys ?? ""));

describe("keys on their way to the session", () => {
  it("sends keys typed while a call is in flight after it, in order, joined in one call", async () => {
    const k = slowKernel();
    const keys = startKeys(k.send, () => {});
    keys.type(bytesOfText("a"));
    keys.type(bytesOfText("b"));
    keys.type(bytesOfText("c"));
    keys.type(bytesOfText("d"));
    expect(k.calls.length).toBe(1);
    expect(k.inFlight()).toBe(1);
    expect(typed(k.calls[0]!)).toBe("a");
    await k.settle();
    expect(k.calls.length).toBe(2);
    expect(typed(k.calls[1]!)).toBe("bcd");
    keys.type(bytesOfText("e"));
    expect(k.calls.length).toBe(2);
    await k.settle();
    expect(k.calls.map(typed)).toEqual(["a", "bcd", "e"]);
    await k.settle();
    expect(k.calls.length).toBe(3);
  });

  it("never has two calls in flight", async () => {
    const k = slowKernel();
    const keys = startKeys(k.send, () => {});
    for (let i = 0; i < 20; i++) {
      keys.type(bytesOfText(String(i % 10)));
      expect(k.inFlight()).toBeLessThanOrEqual(1);
    }
    await k.settle();
    expect(k.inFlight()).toBe(1);
    expect(typed(k.calls[1]!)).toBe("1234567890123456789");
  });

  it("a paste goes the same way, cut into calls of at most 64 KB, every byte once and in order", async () => {
    const k = slowKernel();
    const keys = startKeys(k.send, () => {});
    const paste = new Uint8Array(MOST_BYTES * 2 + 1000).map((_, i) => i % 251);
    keys.type(paste);
    const got: number[] = [];
    for (let i = 0; i < 3; i++) {
      const bytes = fromBase64(k.calls[i]!.keys!);
      expect(bytes.length).toBeLessThanOrEqual(MOST_BYTES);
      got.push(...bytes);
      await k.settle();
    }
    expect(k.calls.length).toBe(3);
    expect(got.length).toBe(paste.length);
    expect(got.every((b, i) => b === paste[i])).toBe(true);
  });

  it("sends a size with the keys that wait, and only the newest of several sizes", async () => {
    const k = slowKernel();
    const keys = startKeys(k.send, () => {});
    keys.size(80, 24);
    expect(k.calls[0]).toEqual({ cols: 80, rows: 24 });
    keys.size(90, 30);
    keys.type(bytesOfText("x"));
    keys.size(100, 40);
    await k.settle();
    expect(k.calls[1]).toEqual({ cols: 100, rows: 40, keys: toBase64(bytesOfText("x")) });
    await k.settle();
    expect(k.calls.length).toBe(2);
  });

  it("sends nothing after it is stopped, and drops what waited", async () => {
    const k = slowKernel();
    const keys = startKeys(k.send, () => {});
    keys.type(bytesOfText("a"));
    keys.type(bytesOfText("b"));
    keys.stop();
    await k.settle();
    keys.type(bytesOfText("c"));
    keys.size(80, 24);
    expect(k.calls.map(typed)).toEqual(["a"]);
  });

  it("tells a failed call, drops what waited behind it, and goes on with what is typed after", async () => {
    const k = slowKernel();
    const failed: unknown[] = [];
    const keys = startKeys(k.send, (error) => failed.push(error));
    keys.type(bytesOfText("a"));
    keys.type(bytesOfText("b"));
    await k.settle(new Error("the kernel could not be reached"));
    expect(failed.length).toBe(1);
    expect(k.calls.length).toBe(1);
    keys.type(bytesOfText("c"));
    expect(k.calls.map(typed)).toEqual(["a", "c"]);
  });

  it("makes bytes of text as UTF-8 and of xterm's binary one byte a character", () => {
    expect([...bytesOfText("é❯")]).toEqual([0xc3, 0xa9, 0xe2, 0x9d, 0xaf]);
    expect([...bytesOfBinary("\x1b[M\xff\x80")]).toEqual([0x1b, 0x5b, 0x4d, 0xff, 0x80]);
    const all = new Uint8Array(256).map((_, i) => i);
    expect([...fromBase64(toBase64(all))]).toEqual([...all]);
  });
});
