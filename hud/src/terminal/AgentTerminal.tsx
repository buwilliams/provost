import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { change } from "../api";
import { fromBase64, startKeys } from "./keys";
import type { TermScreen } from "./screen";

/** Only the visible terminal consumes an EventSource. Switching sessions releases
 * the view, never the process. A new stream always begins with a full screen. */
export function AgentTerminal({ id, focus, positions, refresh }: {
  id: string;
  focus: number;
  positions: Map<string, number>;
  refresh(): void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [problem, setProblem] = useState("");
  const [connecting, setConnecting] = useState(true);
  const [retry, setRetry] = useState(0);
  const active = useRef<TermScreen | null>(null);
  const focusFrom = useRef<Element | null>(null);
  useLayoutEffect(() => {
    if (!focus) return;
    if (active.current) active.current.focus();
    else focusFrom.current = document.activeElement;
  }, [focus]);

  useEffect(() => {
    let disposed = false;
    let stop: (() => void) | undefined;

    async function connect() {
      const { screens } = await import("./screen");
      if (!box.current || disposed) return;
      const screen = screens.make(box.current);
      active.current = screen;
      let accepting = false;
      let width = 0, height = 0;
      const events = new EventSource("/session/" + encodeURIComponent(id) + "/stream");
      const keys = startKeys(
        body => change<void>("session/type", { session: id, ...body }),
        error => failed("Input was interrupted. Check the session before continuing. " + String(error)),
      );

      function fit() {
        if (!accepting || disposed) return;
        const size = screen.fit();
        if (!size || (size.cols === width && size.rows === height)) return;
        width = size.cols;
        height = size.rows;
        keys.size(width, height);
      }
      function failed(text: string) {
        if (disposed) return;
        accepting = false;
        keys.stop();
        events.close();
        setProblem(text);
        setConnecting(false);
        refresh();
      }

      screen.onKeys(bytes => { if (accepting) keys.type(bytes); });
      const resize = new ResizeObserver(fit);
      resize.observe(box.current);
      events.addEventListener("screen", event => {
        try {
          const { cols, rows, data } = JSON.parse(event.data);
          const offset = accepting ? screen.distance() : positions.get(id);
          accepting = false;
          screen.reset();
          screen.resize(width = cols, height = rows);
          screen.write(fromBase64(data), () => {
            if (disposed || events.readyState === EventSource.CLOSED) return;
            accepting = true;
            setConnecting(false);
            fit();
            if (offset) screen.scrollTo(offset);
            // Don't dismiss a menu or interrupt typing elsewhere if focus
            // moved while the terminal was connecting.
            if (focusFrom.current && document.activeElement === focusFrom.current) screen.focus();
            focusFrom.current = null;
          });
        } catch {
          failed("Could not read the session screen.");
        }
      });
      events.addEventListener("out", event => {
        try {
          screen.write(fromBase64(JSON.parse(event.data).data));
        } catch {
          failed("Could not read the session output.");
        }
      });
      events.addEventListener("end", () => failed("Session disconnected."));
      events.onerror = () => {
        if (disposed) return;
        if (events.readyState === EventSource.CLOSED) {
          failed("Unable to attach to this session.");
        } else {
          if (accepting) positions.set(id, screen.distance());
          accepting = false;
          setConnecting(true);
        }
      };
      stop = () => {
        if (accepting) positions.set(id, screen.distance());
        active.current = null;
        events.close();
        resize.disconnect();
        screen.dispose();
      };
    }
    void connect().catch(err => { if (!disposed) { setProblem(String(err)); setConnecting(false); } });
    return () => { disposed = true; stop?.(); };
  }, [id, retry, positions, refresh]);

  return (
    <div class="sessionTerminal" onKeyDown={event => event.stopPropagation()}>
      {connecting && <p role="status">Connecting…</p>}
      {problem && <p role="alert">{problem} <button class="go" onClick={() => {
        setConnecting(true);
        setProblem("");
        setRetry(n => n + 1);
      }}>Reconnect</button></p>}
      <div ref={box} class="sessionScreen" />
    </div>
  );
}
