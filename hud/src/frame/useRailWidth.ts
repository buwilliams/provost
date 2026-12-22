import { useRef, useState } from "preact/hooks";

const key = "provost.workspace.rail-width";
const min = 240;
function saved() {
  try {
    return Number(localStorage.getItem(key)) || null;
  } catch {
    return null;
  }
}
export function useRailWidth(windowWidth: number) {
  const max = Math.max(min, Math.min(680, windowWidth - 380));
  const initial = Math.min(355, Math.max(287, Math.round(windowWidth / 4)));
  const [preferred, set] = useState(saved);
  const offset = useRef(0);
  const clamp = (next: number) => Math.min(max, Math.max(min, Math.round(next)));
  const width = clamp(preferred ?? initial);
  function save(value: number | null) {
    set(value);
    try {
      if (value === null) localStorage.removeItem(key);
      else localStorage.setItem(key, String(value));
    } catch {
      /* The current window still uses the chosen width. */
    }
  }
  const reset = () => save(null);
  return {
    width,
    reset,
    separator: {
      "aria-valuemin": min,
      "aria-valuemax": max,
      "aria-valuenow": width,
      "aria-valuetext": width + " pixels",
      onDblClick: reset,
      onKeyDown(e: KeyboardEvent) {
        const step = e.shiftKey ? 40 : 10;
        const sizes: Record<string, number> = { ArrowLeft: width - step, ArrowRight: width + step, Home: min, End: max };
        if (e.key === "Enter") {
          e.preventDefault();
          reset();
        } else if (Object.hasOwn(sizes, e.key)) {
          e.preventDefault();
          save(clamp(sizes[e.key]!));
        }
      },
      onPointerDown(e: PointerEvent) {
        if (e.button || !e.isPrimary) return;
        offset.current = e.clientX - width;
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      },
      onPointerMove(e: PointerEvent) {
        if ((e.currentTarget as HTMLElement).hasPointerCapture(e.pointerId)) set(clamp(e.clientX - offset.current));
      },
      onPointerUp(e: PointerEvent) {
        if ((e.currentTarget as HTMLElement).hasPointerCapture(e.pointerId)) save(clamp(e.clientX - offset.current));
      },
    },
  };
}
