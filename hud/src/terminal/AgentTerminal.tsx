import { useLayoutEffect, useRef, useState } from "preact/hooks";
import { change } from "../api";
import { fromBase64, startKeys, type Keys } from "./keys";
import type { TermScreen } from "./screen";

// The runner replays at most 256 KiB per attachment. Keep only the three
// most recently used screens in this mounted panel, with one stream total.
const SCREEN_BYTES = 256 * 1024;
const MAX_SCREENS = 3;
type Screens = typeof import("./screen").screens;
type Snapshot = { cols: number; rows: number; bytes: Uint8Array };

function decode(data: string) {
  if (typeof data !== "string") throw new Error("Missing terminal data");
  // Avoid allocating an intermediate string and iterating its characters on large replays.
  const native = Uint8Array as typeof Uint8Array & { fromBase64?(s: string): Uint8Array };
  return native.fromBase64?.(data) ?? fromBase64(data);
}

/** A terminal always belongs to a single session. xterm.reset() cannot cancel
 * queued writes or undo a partial UTF-8 character or escape sequence. Keep the
 * parser only when the kernel's snapshot continues exactly where it left off. */
class View {
  readonly host = document.createElement("div");
  readonly screen: TermScreen;
  readonly history = new Uint8Array(SCREEN_BYTES);
  length = 0;
  writing = 0;
  cols: number;
  rows: number;

  constructor(box: HTMLElement, screens: Screens, { cols, rows }: Snapshot) {
    this.cols = cols;
    this.rows = rows;
    this.host.style.height = "100%";
    box.append(this.host);
    try {
      this.screen = screens.make(this.host, cols, rows);
    } catch (error) {
      this.host.remove();
      throw error;
    }
  }

  continues({ cols, rows, bytes }: Snapshot): boolean {
    if (cols !== this.cols || rows !== this.rows || this.length > bytes.length) return false;
    for (let i = 0; i < this.length; i++) if (bytes[i] !== this.history[i]) return false;
    return true;
  }

  write(bytes: Uint8Array, then?: () => void) {
    if (!bytes.length) return then?.();
    if (this.length + bytes.length <= this.history.length) this.history.set(bytes, this.length);
    this.length += bytes.length;
    this.writing++;
    this.screen.write(bytes, () => {
      this.writing--;
      then?.();
    });
  }
}

/** Switching sessions releases the stream, never the process. Start the
 * connection immediately, in parallel with the first load of xterm. */
export function AgentTerminal({ id: session, focus, positions, refresh }: {
  id?: string;
  focus: number;
  positions: Map<string, number>;
  refresh(): void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [problem, setProblem] = useState("");
  const [connecting, setConnecting] = useState(true);
  const [retry, setRetry] = useState(0);
  const parked = useRef(new Map<string, View>()).current;
  const loaded = useRef<Screens | null>(null);
  const requestFocus = useRef<((requested: boolean) => void) | undefined>(undefined);
  const update = useRef(refresh);
  update.current = refresh;

  useLayoutEffect(() => {
    // A page with no live session does not need a connection. Keep the
    // bounded screen cache until the user actually closes the pane.
    if (!session) return;
    const id = session;
    const pane = box.current!;
    let closed = false;
    let view: View | undefined;
    let keys: Keys | undefined;
    let accepting = false;
    let focusFrom: Element | null = null;
    let pending: Snapshot | undefined;
    let queued: Uint8Array[] = [];
    let queuedBytes = 0;
    setProblem("");
    setConnecting(true);

    let events: EventSource;
    let resize: ResizeObserver;
    try {
      events = new EventSource("/session/" + encodeURIComponent(id) + "/stream");
      resize = new ResizeObserver(fit);
      resize.observe(pane);
    } catch {
      failed("Unable to attach to this session.");
      return;
    }
    requestFocus.current = requested => {
      if (!requested) focusFrom = null;
      else if (accepting) view?.screen.focus();
      else focusFrom = document.activeElement;
    };

    function fit() {
      if (!accepting || !view) return;
      const size = view.screen.fit();
      if (!size || (size.cols === view.cols && size.rows === view.rows)) return;
      view.cols = size.cols;
      view.rows = size.rows;
      keys?.size(size.cols, size.rows);
    }

    function detach() {
      keys?.stop();
      queued = [];
      queuedBytes = 0;
      pending = undefined;
      const previous = view;
      view = undefined;
      if (!previous) return;
      if (accepting) {
        const distance = previous.screen.distance();
        positions.delete(id);
        if (distance) positions.set(id, distance);
        if (positions.size > 128) positions.delete(positions.keys().next().value!);
      }
      previous.screen.onKeys(() => {});
      if (previous.host.contains(document.activeElement)) (document.activeElement as HTMLElement).blur();
      previous.host.remove();
      if (accepting && !previous.writing && previous.length <= SCREEN_BYTES) parked.set(id, previous);
      else previous.screen.dispose();
      accepting = false;
    }

    function close() {
      if (closed) return;
      closed = true;
      events?.close();
      resize?.disconnect();
      detach();
      requestFocus.current = undefined;
    }

    function failed(text: string) {
      if (closed) return;
      close();
      setProblem(text);
      setConnecting(false);
      update.current();
    }

    function attach(snapshot: Snapshot, screens: Screens) {
      const old = parked.get(id);
      parked.delete(id);
      if (old?.continues(snapshot)) {
        pane.append(old.host);
        view = old;
      } else {
        old?.screen.dispose();
        if (parked.size >= MAX_SCREENS) {
          const [first, oldest] = parked.entries().next().value!;
          parked.delete(first);
          oldest.screen.dispose();
        }
        view = new View(pane, screens, snapshot);
      }

      const current = view;
      const input = startKeys(
        body => change<void>("session/type", { session: id, ...body }),
        error => failed("Input was interrupted. Check the session before continuing. " + String(error)),
      );
      keys = input;
      current.screen.onKeys(bytes => { if (accepting) input.type(bytes); });
      current.write(snapshot.bytes.subarray(current.length), () => {
        if (closed || current !== view) return;
        accepting = true;
        setConnecting(false);
        fit();
        const offset = positions.get(id);
        if (offset) current.screen.scrollTo(offset);
        if (focusFrom && document.activeElement === focusFrom) current.screen.focus();
        focusFrom = null;
      });
    }

    events.addEventListener("screen", event => {
      if (closed) return;
      try {
        detach();
        const { cols, rows, data } = JSON.parse(event.data);
        if (!Number.isInteger(cols) || cols <= 0 || cols > 500 ||
            !Number.isInteger(rows) || rows <= 0 || rows > 200) throw new Error("Invalid terminal size");
        const snapshot = { cols, rows, bytes: decode(data) };
        if (loaded.current) attach(snapshot, loaded.current);
        else pending = snapshot;
      } catch {
        failed("Could not read the session screen.");
      }
    });
    events.addEventListener("out", event => {
      if (closed || (!view && !pending)) return;
      try {
        const bytes = decode(JSON.parse(event.data).data);
        if (view) view.write(bytes);
        else if ((queuedBytes += bytes.length) <= SCREEN_BYTES && queued.length < 256) queued.push(bytes);
        else failed("Output arrived before the terminal was ready. Reconnect for the latest screen.");
      } catch {
        failed("Could not read the session output.");
      }
    });
    events.addEventListener("end", () => failed("Session disconnected."));
    events.onerror = () => {
      if (closed) return;
      if (events.readyState === EventSource.CLOSED) failed("Unable to attach to this session.");
      else {
        detach();
        setConnecting(true);
      }
    };
    if (!loaded.current) void import("./screen").then(({ screens }) => {
      if (closed) return;
      loaded.current = screens;
      if (pending) {
        attach(pending, screens);
        pending = undefined;
        for (const bytes of queued) view!.write(bytes);
        queued = [];
      }
    }).catch(error => failed(String(error)));
    return close;
  }, [session, retry, positions, parked]);

  useLayoutEffect(() => { requestFocus.current?.(!!focus); }, [session, focus, retry]);
  useLayoutEffect(() => () => {
    for (const view of parked.values()) view.screen.dispose();
    parked.clear();
  }, [parked]);

  if (!session) return null;
  return (
    <div class="sessionTerminal" onKeyDown={event => event.stopPropagation()}>
      {connecting && <p role="status" style={{ position: "absolute" }}>Connecting…</p>}
      {problem && <p role="alert">{problem} <button class="go" onClick={() => setRetry(n => n + 1)}>Reconnect</button></p>}
      <div ref={box} class="sessionScreen" />
    </div>
  );
}
