import { useEffect, useRef, useState } from "preact/hooks";
import { browserKept } from "./railsize";

const HEIGHT = "provost.sessions.height";
const least = 180;
function readHeight() {
  try { return Number(browserKept()?.getItem(HEIGHT)) || null; }
  catch { return null; }
}

/** Height belongs to the viewer. A short window only constrains the current draw. */
export function useSplit() {
  const [size, setSize] = useState(readHeight);
  const drag = useRef<{ y: number; from: number; pointer: number } | null>(null);
  const [win, resize] = useState(window.innerHeight);
  useEffect(() => {
    const changed = () => resize(window.innerHeight);
    window.addEventListener("resize", changed);
    return () => window.removeEventListener("resize", changed);
  }, []);
  const most = Math.max(least, win - 265);
  const fit = (height: number) => Math.max(least, Math.min(Math.round(height), most));
  const height = fit(size ?? win * .4);
  function set(n: number | null, keep: boolean) {
    const next = n === null ? null : fit(n);
    setSize(next);
    if (keep) {
      try {
        if (next === null) browserKept()?.removeItem(HEIGHT);
        else browserKept()?.setItem(HEIGHT, String(next));
      } catch { /* The setting lasts for this page. */ }
    }
  }

  const grip = (
    <div class="sessionGrip" role="separator" tabIndex={0} aria-label="Height of agent sessions"
      aria-orientation="horizontal" aria-valuenow={height} aria-valuemin={least} aria-valuemax={most}
      title="Drag or use the arrow keys to resize. Double-click to reset."
      onPointerDown={e => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        drag.current = { y: e.clientY, from: height, pointer: e.pointerId };
      }}
      onPointerMove={e => {
        const d = drag.current;
        if (d && d.pointer === e.pointerId) set(d.from + d.y - e.clientY, false);
      }}
      onPointerUp={e => {
        const d = drag.current;
        if (d && d.pointer === e.pointerId) set(d.from + d.y - e.clientY, true);
        drag.current = null;
      }}
      onLostPointerCapture={() => { drag.current = null; }}
      onDblClick={() => set(null, true)}
      onKeyDown={e => {
        const step = e.shiftKey ? 64 : 16;
        switch (e.key) {
          case "ArrowUp": set(height + step, true); break;
          case "ArrowDown": set(height - step, true); break;
          case "Home": set(least, true); break;
          case "End": set(most, true); break;
          case "Enter": set(null, true); break;
          default: return;
        }
        e.preventDefault();
      }}
    />
  );
  return { grip, height };
}
