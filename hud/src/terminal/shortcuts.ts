import type { Terminal } from "@xterm/xterm";

type ScrollTerminal = Pick<Terminal, "element" | "scrollLines" | "rows">
  & { modes: Pick<Terminal["modes"], "mouseTrackingMode">;
      buffer: { active: Pick<Terminal["buffer"]["active"], "type" | "baseY"> } };

/** xterm forwards the wheel to a mouse-tracking program before it checks
 * the custom wheel handler. Prefer actual session history when available.
 * Full-screen applications own their alternate buffer and its scrolling. */
export function bindScrollback(terminal: ScrollTerminal) {
  const element = terminal.element!;
  let remainder = 0;
  function wheel(event: WheelEvent) {
    const buffer = terminal.buffer.active;
    if (!event.deltaY || event.ctrlKey || event.metaKey || terminal.modes.mouseTrackingMode === "none" ||
        buffer.type !== "normal" || !buffer.baseY) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const unit = event.deltaMode === WheelEvent.DOM_DELTA_PAGE ? terminal.rows
      : event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 1
      : terminal.rows / Math.max(element.clientHeight, terminal.rows);
    // A trackpad may deliver a fraction of a row per event.
    if (Math.sign(remainder) !== Math.sign(event.deltaY)) remainder = 0;
    remainder += event.deltaY * unit;
    const lines = Math.trunc(remainder);
    remainder -= lines;
    if (lines) terminal.scrollLines(lines);
  }
  element.addEventListener("wheel", wheel, { capture: true, passive: false });
  return () => element.removeEventListener("wheel", wheel, true);
}

type SessionTerminal = Pick<Terminal, "attachCustomKeyEventHandler" | "hasSelection" | "element" | "input" | "paste">
  & { modes: Pick<Terminal["modes"], "bracketedPasteMode"> };

export function bindShortcuts(terminal: SessionTerminal) {
  terminal.attachCustomKeyEventHandler(event => {
    if (event.isComposing || event.altKey || event.metaKey) return true;
    if (!event.ctrlKey && event.shiftKey && event.key === "Enter") {
      // xterm normally sends Enter for both. Paste a literal line break when
      // supported, otherwise encode the modified key with CSI u.
      if (event.type === "keydown") {
        event.preventDefault();
        if (terminal.modes.bracketedPasteMode) terminal.paste("\n");
        else terminal.input("\x1b[13;2u", true);
      }
      return false;
    }
    // Let the browser deliver clipboard text to xterm's paste handler.
    if (!event.ctrlKey) return true;
    const key = event.key.toLowerCase();
    if (key === "v") return false;
    return key !== "c" || !terminal.hasSelection();
  });

  // Some coding agents use ^V to read an image from their local clipboard.
  // Keep that shortcut only for images. Rich copies often include both formats.
  terminal.element!.addEventListener("paste", event => {
    const data = event.clipboardData;
    if (!data || !Array.from(data.items).some(item => item.type.startsWith("image/"))) return;
    if (data.getData("text/plain")) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    terminal.input("\x16", true);
  }, true);
}
