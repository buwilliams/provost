// The one place xterm.js is made. The session's bytes are given to xterm's write and to nothing else:
// they are never text of the page and never HTML. Tests put their own screen in at `screens.make`.

import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { bindScrollback, bindShortcuts } from "./shortcuts";
import { bytesOfBinary, bytesOfText } from "./keys";

export interface TermScreen {
  /** Bytes of the session, as they came; `then` is called once xterm has drawn them. */
  write(bytes: Uint8Array, then?: () => void): void;
  /** Make the terminal fill its box; answers its size, or null while the box has no size. */
  fit(): { cols: number; rows: number } | null;
  /** Replace the input destination on each attachment. */
  onKeys(listener: (bytes: Uint8Array) => void): void;
  distance(): number;
  scrollTo(distance: number): void;
  focus(): void;
  dispose(): void;
}

/** The terminal's colours, read from the palette (style.css): xterm draws them itself and cannot follow a custom property. */
function theme(): { background?: string; foreground?: string; cursor?: string; cursorAccent?: string; selectionBackground?: string } {
  const sheet = getComputedStyle(document.documentElement);
  const role = (name: string): string | undefined => sheet.getPropertyValue(name).trim() || undefined;
  return { background: role("--term"), foreground: role("--term-ink"), cursor: role("--term-cursor"), cursorAccent: role("--term"), selectionBackground: role("--term-select") };
}

function make(box: HTMLElement, cols: number, rows: number): TermScreen {
  const terminal = new Terminal({
    cols, rows,
    cursorBlink: true,
    fontFamily: 'ui-monospace, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace',
    fontSize: 14,
    lineHeight: 1.15,
    minimumContrastRatio: 4.5,
    scrollback: 5000,
    theme: theme(),
  });
  const fitting = new FitAddon();
  try {
    terminal.loadAddon(fitting);
    terminal.open(box);
    bindShortcuts(terminal);
  } catch (error) {
    terminal.dispose();
    throw error;
  }
  // Update the native screen in place, including parked sessions with scrollback.
  const colors = new MutationObserver(() => { terminal.options.theme = theme(); });
  const unbindScrollback = bindScrollback(terminal);
  colors.observe(document.documentElement, { attributes: true, attributeFilter: ["data-workspace-theme"] });
  let send: (bytes: Uint8Array) => void = () => {};
  terminal.onData(text => send(bytesOfText(text)));
  terminal.onBinary(text => send(bytesOfBinary(text)));
  return {
    write: (bytes, then) => terminal.write(bytes, then),
    fit: () => {
      if (!box.clientWidth || !box.clientHeight) return null;
      const size = fitting.proposeDimensions();
      if (!size) return null;
      const cols = Math.max(20, Math.min(500, size.cols));
      const rows = Math.max(8, Math.min(200, size.rows));
      if (cols !== terminal.cols || rows !== terminal.rows) terminal.resize(cols, rows);
      return { cols: terminal.cols, rows: terminal.rows };
    },
    onKeys: listener => { send = listener; },
    distance: () => terminal.buffer.active.baseY - terminal.buffer.active.viewportY,
    scrollTo: distance => terminal.scrollToLine(Math.max(0, terminal.buffer.active.baseY - distance)),
    focus: () => terminal.focus(),
    dispose: () => { unbindScrollback(); colors.disconnect(); terminal.dispose(); },
  };
}

export const screens = { make };
