import type { Terminal } from "@xterm/xterm";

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
