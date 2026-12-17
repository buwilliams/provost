import { describe, expect, it, vi } from "vitest";
import { bindShortcuts } from "../src/terminal/shortcuts";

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
