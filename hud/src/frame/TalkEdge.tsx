import type { RefObject } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import "./rail.css";
import { browserKept, clamp, keyWidth, LEAST, most, pageTight, readFolded, readWidth, usual, writeFolded, writeWidth } from "./railsize";
import type { Kept } from "./railsize";

/** The event the words "to the Provost Agent" on a page send to the frame: open the rail, and put the cursor in its box. */
export const TELL = "provost:tell";

/** The width and the fold of "Provost Agent", as they are now, and what changes them. */
export interface Edge {
  folded: boolean;
  /** The width it is drawn at, in pixels. */
  width: number;
  least: number;
  greatest: number;
  /** He has set a width of his own. */
  set: boolean;
  fold(to: boolean): void;
  /** Set the width, and keep it in this browser where `keep`; null puts it back to the usual width. */
  setWidth(to: number | null, keep: boolean): void;
  /** The width as it is this instant: after a key, before the next draw. */
  now(): number;
  window: number;
}

function windowWidth(): number {
  return typeof window !== "undefined" ? window.innerWidth : 1440;
}

/**
 * The rail's width and fold, read from this browser at first draw and written only when he changes one.
 * They are applied to the frame the rail stands in (the aside's parent): open with no width set, the frame is the stylesheet's own.
 * The frame (`Shell`) owns it, and hands it to the rail and to the toggle in the top bar.
 */
export function useEdge(aside: RefObject<HTMLElement | null>, kept: Kept | null = browserKept()): Edge {
  const [own, setOwn] = useState<number | null>(() => readWidth(kept));
  const [folded, setFolded] = useState<boolean>(() => readFolded(kept));
  const [win, setWin] = useState<number>(windowWidth);
  useEffect(() => {
    const resized = () => setWin(windowWidth());
    window.addEventListener("resize", resized);
    return () => window.removeEventListener("resize", resized);
  }, []);
  // Words on a page that say "to the Provost Agent" open it and put the cursor in its box (parts/tell.tsx).
  const [told, setTold] = useState(0);
  useEffect(() => {
    const tell = () => {
      setFolded(false);
      writeFolded(kept, false);
      setTold((n) => n + 1);
    };
    window.addEventListener(TELL, tell);
    return () => window.removeEventListener(TELL, tell);
  }, [kept]);
  useEffect(() => {
    if (told > 0) aside.current?.querySelector<HTMLTextAreaElement>("textarea")?.focus();
  }, [aside, told]);
  // What he set is kept as he set it; a narrower window only holds what is drawn inside its bounds.
  const width = own === null ? usual(win) : clamp(own, win);
  const now = useRef(width);
  now.current = width;

  useLayoutEffect(() => {
    const frame = aside.current?.parentElement ?? null;
    if (frame === null) return;
    if (folded) frame.setAttribute("data-talk", "folded");
    else if (own !== null) frame.setAttribute("data-talk", "set");
    else frame.removeAttribute("data-talk");
    if (own !== null) frame.style.setProperty("--talk-w", width + "px");
    else frame.style.removeProperty("--talk-w");
    // A rail he widened may leave the page as narrow as a narrower window does: the page is then drawn as it is there.
    if (!folded && own !== null && pageTight(width, win)) frame.setAttribute("data-page", "tight");
    else frame.removeAttribute("data-page");
  }, [aside, folded, own, width, win]);
  useLayoutEffect(() => {
    const frame = aside.current?.parentElement ?? null;
    return () => {
      frame?.removeAttribute("data-talk");
      frame?.removeAttribute("data-page");
      frame?.style.removeProperty("--talk-w");
    };
  }, [aside]);

  return {
    folded,
    width,
    least: LEAST,
    greatest: most(win),
    set: own !== null,
    window: win,
    now: () => now.current,
    fold(to) {
      setFolded(to);
      writeFolded(kept, to);
    },
    setWidth(to, keep) {
      const next = to === null ? null : clamp(to, win);
      now.current = next ?? usual(win);
      setOwn(next);
      if (keep) writeWidth(kept, next);
    },
  };
}

/**
 * The handle on the rail's left edge. Dragged, it makes the rail wider or narrower; with focus, Left and Right do
 * (Shift for a larger step), Home and End go to the widest and the narrowest, and Enter or a double click puts it back.
 */
export function Grip(props: { edge: Edge }) {
  const edge = props.edge;
  const drag = useRef<{ x: number; from: number; pointer: number; wasSet: boolean } | null>(null);
  const [dragging, setDragging] = useState(false);
  if (edge.folded) return null;
  const end = (event: PointerEvent, keep: boolean) => {
    const held = drag.current;
    if (held === null || event.pointerId !== held.pointer) return;
    drag.current = null;
    setDragging(false);
    try {
      (event.currentTarget as HTMLElement).releasePointerCapture?.(held.pointer);
    } catch {
      // It was not held.
    }
    // A press and release with no move between is not a drag: nothing is set and nothing is kept.
    if (keep && event.clientX !== held.x) edge.setWidth(held.from + (held.x - event.clientX), true);
    else if (!keep) edge.setWidth(held.wasSet ? held.from : null, false);
  };
  return (
    <div
      class={dragging ? "t-grip on" : "t-grip"}
      role="separator"
      aria-orientation="vertical"
      aria-label="Width of the Provost Agent"
      aria-valuemin={edge.least}
      aria-valuemax={edge.greatest}
      aria-valuenow={edge.width}
      aria-valuetext={edge.width + " pixels wide"}
      tabIndex={0}
      title="Drag to make the Provost Agent wider or narrower. With the keyboard: Left and Right; Enter puts it back."
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        drag.current = { x: event.clientX, from: edge.width, pointer: event.pointerId, wasSet: edge.set };
        setDragging(true);
        try {
          event.currentTarget.setPointerCapture?.(event.pointerId);
        } catch {
          // The moves still reach the handle while the pointer is over it.
        }
      }}
      onPointerMove={(event) => {
        const held = drag.current;
        if (held === null || event.pointerId !== held.pointer || event.clientX === held.x) return;
        edge.setWidth(held.from + (held.x - event.clientX), false);
      }}
      onPointerUp={(event) => end(event, true)}
      onPointerCancel={(event) => end(event, false)}
      onDblClick={() => edge.setWidth(null, true)}
      onKeyDown={(event) => {
        if (event.ctrlKey || event.metaKey || event.altKey) return;
        const to = keyWidth(event.key, event.shiftKey, edge.now(), edge.window);
        if (to === null) return;
        event.preventDefault();
        edge.setWidth(to === "usual" ? null : to, true);
      }}
    >
      <i />
    </div>
  );
}

/** What waits in the rail while it is folded, in words; null when nothing does. */
export function waitingWords(fresh: number, answering: boolean): string | null {
  if (fresh > 0) return fresh === 1 ? "1 new reply" : fresh + " new replies";
  return answering ? "Provost is answering" : null;
}

/** What waits in the rail, as `Talk` reports it up to the frame: the replies not seen yet, and a turn at work. */
export interface Waits {
  fresh: number;
  answering: boolean;
}

function sessionIcon(edge: Edge): string {
  // The narrow layout puts the session below the page. Point in the direction the pane will move.
  if (edge.window <= 1159) return edge.folded ? "M1 12h18M7 8l3-3 3 3" : "M1 12h18M7 5l3 3 3-3";
  return edge.folded ? "M13 1v16M9 6l-3 3 3 3" : "M13 1v16M6 6l3 3-3 3";
}

/**
 * The one toggle of "Provost Agent", in the top bar. Folded, the rail
 * takes no room at all; this brings it back, and says what has arrived in the meantime. A reply does not open it.
 */
export function Fold(props: { sessions?: boolean; edge: Edge; waits: Waits }) {
  const edge = props.edge;
  const waits = edge.folded ? waitingWords(props.waits.fresh, props.waits.answering) : null;
  const fresh = waits !== null && props.waits.fresh > 0;
  const status = props.sessions && waits ? waits + " in Requests" : waits;
  const label = edge.folded ? "Show the Provost Agent" + (status ? ", " + status : "") : "Hide the Provost Agent";
  return (
    <>
      <button
        class={"t-fold" + (edge.folded ? "" : " on") + (fresh ? " new" : "")}
        type="button"
        aria-expanded={!edge.folded}
        aria-controls={props.sessions ? "sessionDock" : "talk"}
        aria-label={label}
        title={props.sessions ? label : edge.folded ? "Open the Provost Agent. Your words and the conversation are as you left them." : "Fold the Provost Agent away; the page takes the room. One press brings it back."}
        onClick={() => edge.fold(!edge.folded)}
      >
        <b class="sr">Provost Agent</b>
        <svg viewBox="0 0 20 18" width="18" height="16" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5">
          <rect x="1" y="1" width="18" height="16" rx="3"/>
          <path d={props.sessions ? sessionIcon(edge) : "M12 1v16M5 6l3 3-3 3"}/>
        </svg>
        {props.sessions
          ? fresh && <span class="t-badge" aria-hidden="true">{props.waits.fresh > 99 ? "99+" : props.waits.fresh}</span>
          : waits !== null && <span class="t-waits">{waits}</span>}
        <i aria-hidden="true" />
      </button>
      <span class="t-live" role="status" aria-live="polite">
        {fresh ? status : ""}
      </span>
    </>
  );
}

/** The first read establishes the starting point for each conversation.
 * Reading Requests clears that conversation alone. Browsing or watching
 * the terminal leaves its unread replies for when the user returns. */
export function useFresh(folded: boolean, key: string, replies: string[] | null): number {
  const read = useRef(new Map<string, Set<string>>());
  const seen = read.current.get(key);
  const mark = replies?.join(" ");
  useLayoutEffect(() => {
    if (replies && (!seen || !folded)) read.current.set(key, new Set(replies));
  }, [folded, key, mark]);
  if (!folded || !replies || !seen) return 0;
  return replies.reduce((count, id) => seen.has(id) ? count : count + 1, 0);
}
