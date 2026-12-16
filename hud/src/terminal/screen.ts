// The one place xterm.js is made. The session's bytes are given to xterm's write and to nothing else:
// they are never text of the page and never HTML. Tests put their own screen in at `screens.make`.

import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { bytesOfBinary, bytesOfText } from "./keys";

export interface TermScreen {
  /** Bytes of the session, as they came; `then` is called once xterm has drawn them. */
  write(bytes: Uint8Array, then?: () => void): void;
  /** Clear everything: the kernel's screen is about to be written. */
  reset(): void;
  resize(cols: number, rows: number): void;
  /** Make the terminal fill its box; answers its size, or null while the box has no size. */
  fit(): { cols: number; rows: number } | null;
  /** What he types or pastes, as bytes. */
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

function make(box: HTMLElement): TermScreen {
  const terminal = new Terminal({
    cursorBlink: true,
    fontFamily: 'ui-monospace, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace',
    fontSize: 13,
    scrollback: 5000,
    theme: theme(),
  });
  const fitting = new FitAddon();
  terminal.loadAddon(fitting);
  terminal.open(box);
  return {
    write: (bytes, then) => terminal.write(bytes, then),
    reset: () => terminal.reset(),
    resize: (cols, rows) => {
      if (cols > 0 && rows > 0) terminal.resize(cols, rows);
    },
    fit: () => {
      if (!box.clientWidth || !box.clientHeight) return null;
      const size = fitting.proposeDimensions();
      if (!size) return null;
      terminal.resize(Math.max(20, Math.min(500, size.cols)), Math.max(8, Math.min(200, size.rows)));
      return { cols: terminal.cols, rows: terminal.rows };
    },
    onKeys: (listener) => {
      terminal.onData((text) => listener(bytesOfText(text)));
      terminal.onBinary((text) => listener(bytesOfBinary(text)));
    },
    distance: () => terminal.buffer.active.baseY - terminal.buffer.active.viewportY,
    scrollTo: distance => terminal.scrollToLine(Math.max(0, terminal.buffer.active.baseY - distance)),
    focus: () => terminal.focus(),
    dispose: () => terminal.dispose(),
  };
}

export const screens = { make };
