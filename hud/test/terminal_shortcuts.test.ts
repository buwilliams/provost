import { describe, expect, it, vi } from "vitest";
import { bindScrollback, bindShortcuts } from "../src/terminal/shortcuts";

describe("session scrollback", () => {
  function setupWheel() {
    const element = document.createElement("div");
    Object.defineProperty(element, "clientHeight", { value: 400 });
    const target = document.createElement("div");
    element.append(target);
    const agent = vi.fn();
    target.addEventListener("wheel", agent);
    const active = { type: "normal" as "normal" | "alternate", baseY: 100 };
    const modes = { mouseTrackingMode: "vt200" as "vt200" | "none" };
    const scrollLines = vi.fn();
    const dispose = bindScrollback({ element, rows: 20, buffer: { active }, modes, scrollLines });
    function wheel(deltaY: number, init: WheelEventInit = {}) {
      const event = new WheelEvent("wheel", { bubbles: true, cancelable: true, deltaY, ...init });
      // happy-dom derives WheelEvent from UIEvent and drops mouse modifiers.
      if (init.ctrlKey) Object.defineProperty(event, "ctrlKey", { value: true });
      target.dispatchEvent(event);
      return event.defaultPrevented;
    }
    return { active, modes, scrollLines, agent, wheel, dispose };
  }

  it("scrolls local history in both directions without typing into a mouse-tracking agent", () => {
    const { scrollLines, agent, wheel, dispose } = setupWheel();
    expect(wheel(-3, { deltaMode: 1 })).toBe(true);
    wheel(1, { deltaMode: 2 });
    wheel(-8);
    wheel(-12);
    expect(scrollLines.mock.calls).toEqual([[-3], [20], [-1]]);
    expect(agent).not.toHaveBeenCalled();
    dispose();
    expect(wheel(-120)).toBe(false);
    expect(agent).toHaveBeenCalledTimes(1);
  });

  it("leaves native scrollback, alternate screens, zoom and programs without history alone", () => {
    const { active, modes, scrollLines, agent, wheel } = setupWheel();
    expect(wheel(-50, { ctrlKey: true })).toBe(false);
    expect(wheel(0, { deltaX: 200 })).toBe(false);
    active.type = "alternate";
    expect(wheel(-100)).toBe(false);
    active.type = "normal";
    active.baseY = 0;
    expect(wheel(-100)).toBe(false);
    active.baseY = 80;
    modes.mouseTrackingMode = "none";
    expect(wheel(-100)).toBe(false);
    expect(scrollLines).not.toHaveBeenCalled();
    expect(agent).toHaveBeenCalledTimes(5);
  });
});

function setup() {
  const element = document.createElement("div");
  const textarea = document.createElement("textarea");
  element.append(textarea);
  const input = vi.fn();
  const paste = vi.fn();
  const hasSelection = vi.fn(() => false);
  const modes = { bracketedPasteMode: true };
  let handle!: (event: KeyboardEvent) => boolean;
  bindShortcuts({ element, input, paste, modes, hasSelection, attachCustomKeyEventHandler: fn => { handle = fn; } });
  const key = (key: string, init: KeyboardEventInit = {}, type = "keydown") => {
    const event = new KeyboardEvent(type, { key, cancelable: true, ...init });
    return { forward: handle(event), prevented: event.defaultPrevented };
  };
  return { textarea, hasSelection, key, modes, input, paste };
}

describe("session terminal shortcuts", () => {
  it("allows the native paste event without sending Ctrl+V to the agent", () => {
    const { key, input } = setup();
    expect(key("v", { ctrlKey: true })).toEqual({ forward: false, prevented: false });
    expect(key("V", { ctrlKey: true, shiftKey: true }).forward).toBe(false);
    expect(key("v", { ctrlKey: true, altKey: true }).forward).toBe(true);
    expect(key("v").forward).toBe(true);
    expect(input).not.toHaveBeenCalled();
  });

  it("leaves text and mixed content to xterm and keeps the agent shortcut for images alone", () => {
    const { textarea, input } = setup();
    const delivered = vi.fn();
    textarea.addEventListener("paste", delivered);
    for (const [text, image] of [["one\ntwo", false], ["mixed", true], ["", true]] as const) {
      const clipboardData = new DataTransfer();
      if (text) clipboardData.setData("text/plain", text);
      if (image) clipboardData.items.add(new File([""], "sample.png", { type: "image/png" }));
      textarea.dispatchEvent(new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true }));
    }
    expect(delivered).toHaveBeenCalledTimes(2);
    expect(input.mock.calls).toEqual([["\x16", true]]);
  });

  it("copies a selection with Ctrl+C and otherwise keeps interrupt", () => {
    const { key, hasSelection } = setup();
    expect(key("c", { ctrlKey: true }).forward).toBe(true);
    hasSelection.mockReturnValue(true);
    expect(key("c", { ctrlKey: true })).toEqual({ forward: false, prevented: false });
  });

  it("inserts one line break per Shift+Enter and keeps ordinary Enter for submission", () => {
    const { key, input, paste, modes } = setup();
    expect(key("Enter", { shiftKey: true })).toEqual({ forward: false, prevented: true });
    key("Enter", { shiftKey: true }, "keyup");
    expect(paste.mock.calls).toEqual([["\n"]]);
    expect(input).not.toHaveBeenCalled();
    modes.bracketedPasteMode = false;
    expect(key("Enter", { shiftKey: true }).forward).toBe(false);
    expect(input.mock.calls).toEqual([["\x1b[13;2u", true]]);
    expect(key("Enter").forward).toBe(true);
    expect(key("Enter", { altKey: true }).forward).toBe(true);
    expect(key("Enter", { shiftKey: true, isComposing: true }).forward).toBe(true);
  });
});
