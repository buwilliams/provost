// The mic beside the box: Chrome's own speech recognition fills the box with his words, for him to send.
// The recognition here is made up: it records what it was asked and says what the test tells it to.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { joined, SPEECH_NOTICE } from "../src/frame/speak";
import { Held } from "./rail_made_up";
import { parse } from "../src/router";
import { FEA8, frame, LANTERN, OUT2, PRODUCTS, REL2 } from "./frame_made_up";
import { conversation, enter, kernelOf, say, type, until } from "./speak_made_up";

let root: HTMLElement;
let made: FakeRecognition[];

class FakeRecognition {
  continuous = false;
  interimResults = false;
  lang = "";
  onresult: ((event: { results: { transcript: string }[][] }) => void) | null = null;
  onerror: ((event: { error: string }) => void) | null = null;
  onend: (() => void) | null = null;
  started = 0;
  constructor() {
    made.push(this);
  }
  start(): void {
    this.started++;
  }
  stop(): void {
    this.onend?.();
  }
  abort(): void {
    this.onend?.();
  }
  hears(...parts: string[]): void {
    this.onresult?.({ results: parts.map((transcript) => [{ transcript }]) });
  }
}

beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  made = [];
  window.localStorage.clear();
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const box = () => root.querySelector<HTMLTextAreaElement>("#talk textarea")!;
const mic = () => root.querySelector<HTMLButtonElement>("#talk button.mic");
const text = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent?.replace(/\s+/g, " ").trim());
const tick = () => new Promise((done) => setTimeout(done, 0));

async function draw() {
  const calls = kernelOf({
    "GET /api/conversation": () => conversation([]),
    "POST /api/say": (call) => ({ kind: "say", id: "SAY-1", thing: say(1, { text: String(call.body?.text) }), change: 143 }),
  });
  render(<Held frame={frame([PRODUCTS, LANTERN, OUT2, REL2, FEA8])} route={parse("/p/lantern/f/FEA-8", "")} />, root);
  await until("the rail has read", () => root.querySelector("#talk .hint") !== null && !text("#talk .hint")[0]!.startsWith("Reading"));
  return calls;
}

describe("the mic beside the box", () => {
  it("is not drawn where the browser has no speech recognition: nothing is drawn that does nothing", async () => {
    await draw();
    expect(root.querySelector("#talk .mic:not(.send)")).toBeNull();
  });

  it("says in plain words, before the first use, that Chrome sends the sound to its maker, and listens only at his press", async () => {
    vi.stubGlobal("webkitSpeechRecognition", FakeRecognition);
    await draw();
    expect(mic()?.getAttribute("aria-label")).toBe("Speak");
    mic()!.click();
    await tick();
    expect(made.length).toBe(0);
    expect(text("#talk .speech")[0]).toContain(SPEECH_NOTICE);
    expect(SPEECH_NOTICE).toContain("Chrome sends the sound to Google, its maker, to be turned into words");
    expect(text("#talk .speech button")).toEqual(["Start listening", "Not now"]);

    // "Not now" starts nothing and keeps nothing: he is asked again.
    root.querySelectorAll<HTMLButtonElement>("#talk .speech button")[1]!.click();
    await tick();
    expect(root.querySelector("#talk .speech")).toBeNull();
    expect(made.length).toBe(0);
    mic()!.click();
    await tick();
    root.querySelectorAll<HTMLButtonElement>("#talk .speech button")[0]!.click();
    await tick();
    expect(made.length).toBe(1);
    expect(made[0]!.started).toBe(1);
    expect(mic()?.getAttribute("aria-pressed")).toBe("true");
    expect(text("#talk .speech")).toEqual(["Listening. Chrome sends the sound to Google to be turned into words. Press the mic to stop."]);

    // He was told once on this browser: the next press starts at once.
    mic()!.click();
    await tick();
    expect(mic()?.getAttribute("aria-pressed")).toBe("false");
    mic()!.click();
    await tick();
    expect(made.length).toBe(2);
    expect(root.querySelector("#talk .speech button")).toBeNull();
  });

  it("fills the box with his words after what it held, and sends nothing until he does", async () => {
    vi.stubGlobal("webkitSpeechRecognition", FakeRecognition);
    window.localStorage.setItem("provost.speech.told", "1");
    const calls = await draw();
    type(box(), "About the list:");
    await tick();
    mic()!.click();
    await tick();
    made[0]!.hears("put the newest page", " first");
    await until("the box holds his words", () => box().value === "About the list: put the newest page first");
    made[0]!.hears("put the newest page first,", " not second");
    await until("the box follows what Chrome heard", () => box().value === "About the list: put the newest page first, not second");
    mic()!.click();
    await tick();
    expect(calls.filter((call) => call.path === "/api/say")).toEqual([]);
    expect(box().value).toBe("About the list: put the newest page first, not second");

    enter(box());
    await until("his words are sent as the box held them", () => calls.some((call) => call.path === "/api/say"));
    expect(calls.find((call) => call.path === "/api/say")!.body).toMatchObject({ text: "About the list: put the newest page first, not second", about: "FEA-8" });
  });

  it("stops listening when he sends, so the words sent do not come back into the box", async () => {
    vi.stubGlobal("webkitSpeechRecognition", FakeRecognition);
    window.localStorage.setItem("provost.speech.told", "1");
    const calls = await draw();
    mic()!.click();
    await tick();
    made[0]!.hears("put the newest page first");
    await until("the box holds his words", () => box().value === "put the newest page first");
    // He presses Enter with the mic still on.
    enter(box());
    await until("his words are sent and the box is empty", () => calls.some((call) => call.path === "/api/say") && box().value === "");
    expect(mic()?.getAttribute("aria-pressed")).toBe("false");
    // Chrome hears him go on: nothing of it reaches the box, and what was sent is not back in it.
    made[0]!.hears("put the newest page first", " and also the oldest last");
    await tick();
    expect(box().value).toBe("");
    // The mic pressed again starts from the empty box.
    mic()!.click();
    await tick();
    expect(made.length).toBe(2);
    made[1]!.hears("and also the oldest last");
    await until("only the new words are in the box", () => box().value === "and also the oldest last");
  });

  it("stops listening when he types in the box, and leaves what he typed", async () => {
    vi.stubGlobal("webkitSpeechRecognition", FakeRecognition);
    window.localStorage.setItem("provost.speech.told", "1");
    await draw();
    mic()!.click();
    await tick();
    made[0]!.hears("one");
    await until("the box holds his word", () => box().value === "one");
    type(box(), "one, corrected by hand");
    await tick();
    made[0]!.hears("one", " two");
    await tick();
    expect(box().value).toBe("one, corrected by hand");
    expect(mic()?.getAttribute("aria-pressed")).toBe("false");
    // Pressed again, he speaks on after what he typed.
    mic()!.click();
    await tick();
    made[1]!.hears("two");
    await until("his words follow what he typed", () => box().value === "one, corrected by hand two");
  });

  it("says why when Chrome may not use the microphone, and stays quiet about silence", async () => {
    vi.stubGlobal("webkitSpeechRecognition", FakeRecognition);
    window.localStorage.setItem("provost.speech.told", "1");
    await draw();
    mic()!.click();
    await tick();
    made[0]!.onerror?.({ error: "no-speech" });
    made[0]!.onend?.();
    await tick();
    expect(root.querySelector("#talk .err")).toBeNull();
    mic()!.click();
    await tick();
    made[1]!.onerror?.({ error: "not-allowed" });
    made[1]!.onend?.();
    await tick();
    expect(text("#talk .err")).toEqual(["Chrome is not allowed to use the microphone here. Allow it from the address bar, then press the mic again."]);
    expect(mic()?.getAttribute("aria-pressed")).toBe("false");
  });

  it("joins what he says to what the box held with one space, and none after a new line", () => {
    expect(joined("", " hello there ")).toBe("hello there");
    expect(joined("First.", "second")).toBe("First. second");
    expect(joined("First.\n", "second")).toBe("First.\nsecond");
    expect(joined("kept", "  ")).toBe("kept");
  });
});
