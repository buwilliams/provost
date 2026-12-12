// A Section: every content section of every screen is one of these (items 262). One header line with its name and
// one short fact, and a real button that opens and closes it. With nothing remembered, only the first section of a
// screen is open on arriving. What he opens or closes is remembered in this browser, per page and section name, not
// per thing: closing "Budget" on one Product closes it on every Product. An address ending "#<id>" opens it
// whatever is remembered, and goes to it.
// A page is drawn afresh for each thing (the frame keys it by `placeKey`), so the first-open rule is applied again
// at every thing he moves to, not only on a load. A body that holds something of his not yet saved (a document he
// is editing) is kept, out of sight, while its Section is closed: closing never throws his words away.

import { createContext } from "preact";
import type { ComponentChildren } from "preact";
import { useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import "./section.css";

/** The key a section's choice is kept under in localStorage. */
export function sectionKey(page: string, name: string): string {
  return "provost.section." + page + "." + name;
}

function store(): Storage | null {
  try {
    return typeof window !== "undefined" && window.localStorage ? window.localStorage : null;
  } catch {
    return null;
  }
}

/** What he last chose for a section: true open, false closed, null when he chose nothing (or storage refuses). */
export function remembered(page: string, name: string): boolean | null {
  try {
    const kept = store()?.getItem(sectionKey(page, name)) ?? null;
    return kept === "open" ? true : kept === "closed" ? false : null;
  } catch {
    return null;
  }
}

function remember(page: string, name: string, open: boolean): void {
  try {
    store()?.setItem(sectionKey(page, name), open ? "open" : "closed");
  } catch {
    // Storage that refuses: the first-open rule is all there is.
  }
}

/**
 * Whether the page drawn is the page of the address in the bar. The frame gives false while the next page is being
 * read, so a section of the page he is leaving does not answer a "#<id>" meant for the one he is going to.
 */
export const Settled = createContext<boolean>(true);

/**
 * How many times an address has asked for the section around (its "#<id>"): 0 for none. What is inside can open
 * something of its own at each ask (a Release's "Budget and dates" opens its form) with `useAskedFor`.
 */
const Asked = createContext<number>(0);

/** Inside a Section: `asked` is called each time an address ending "#<id>" asked for that section. */
export function useAskedFor(asked: () => void): void {
  const count = useContext(Asked);
  useEffect(() => {
    if (count > 0) asked();
  }, [count]);
}

/** What a Section's body tells it: whether it holds something of his that is not saved. */
const Hold = createContext<(on: boolean) => void>(() => {});

/**
 * Inside a Section: while `on`, the Section keeps what is inside when he closes it (hidden, not thrown away), and
 * its header says "not saved". A document being edited says so with this.
 */
export function useHold(on: boolean): void {
  const hold = useContext(Hold);
  // Told before the page is painted: there is no moment in which a press on the header could lose his text.
  useLayoutEffect(() => {
    hold(on);
    return () => hold(false);
  }, [on]);
}

/** The anchor among these that the address in the bar ends with: the Section's own, or one of a thing inside it. */
function hashOf(ids: (string | undefined)[]): string | null {
  if (typeof window === "undefined" || window.location.hash.length < 2) return null;
  const hash = window.location.hash.slice(1);
  return ids.includes(hash) ? hash : null;
}

export function Section(props: {
  /** The page it is on: the route's name ("product", "feature", "cost"). Half of the remembered key. */
  page: string;
  /** Its stable name on that page, in kebab case ("budget", "vision", "other-documents"). The other half. */
  name: string;
  /** What he reads as its name. */
  title: string;
  /** One short fact, said after the name. Never a sentence. */
  fact?: ComponentChildren;
  /** The fact is trouble: drawn in the accent, open or closed. */
  loud?: boolean;
  /** It is the first section drawn on this screen: open on arriving, unless he chose otherwise. */
  first?: boolean;
  initiallyOpen?: boolean;
  /** Its body is drawn with no card of its own: for a list whose rows are cards already (the Products). */
  bare?: boolean;
  /** An anchor: an address ending "#<id>" opens it, whatever is remembered, and goes to it. */
  id?: string;
  /** Anchors of things inside it (each an element's id in its body): an address ending in one opens it and goes to that thing. */
  inside?: string[];
  /** The fact is said only while it is folded: open, its body says the same thing just below. */
  foldedFact?: boolean;
  /** Quiet acts at the header's right ("+ New Outcome", "Edit"): drawn only while it is open. */
  right?: ComponentChildren;
  /** The content. A function is called only while open, so a closed section reads nothing. */
  children: ComponentChildren | (() => ComponentChildren);
}) {
  const settled = useContext(Settled);
  const ids = [props.id, ...(props.inside ?? [])];
  const [open, setOpen] = useState<boolean>(() => (settled && hashOf(ids) !== null) || (remembered(props.page, props.name) ?? props.initiallyOpen ?? props.first === true));
  const [asked, setAsked] = useState(0);
  const [held, setHeld] = useState(false);
  // Where an address asked to go: the Section itself, or a thing inside it. Gone to once its body is drawn.
  const [goto, setGoto] = useState<string | null>(null);
  const hold = useCallback((on: boolean) => setHeld(on), []);
  const box = useRef<HTMLElement>(null);
  // An address that ends "#<id>" opens it and goes to it. The mark is then taken off the address, so the same link
  // asks again the next time. Looked at after every draw: a link followed while he is on the page asks too.
  useEffect(() => {
    const hit = settled ? hashOf(ids) : null;
    if (hit === null) return;
    setOpen(true);
    setAsked((n) => n + 1);
    setGoto(hit);
    window.history.replaceState(window.history.state, "", window.location.pathname + window.location.search);
  });
  // Gone to after the body is drawn, so what was asked for is in view and not only the heading: the Section from
  // its top, a thing inside it in the middle of the window.
  useEffect(() => {
    if (goto === null || !open) return;
    const inside = goto !== props.id ? (Array.from(box.current?.querySelectorAll("[id]") ?? []).find((found) => found.id === goto) ?? null) : null;
    if (inside !== null) inside.scrollIntoView?.({ block: "center" });
    else box.current?.scrollIntoView?.();
    setGoto(null);
  }, [goto, open]);
  const shown = open;
  const base = "sec-" + props.page + "-" + props.name;
  const words = (
    <>
      <span class="t">{props.title}</span>{" "}
      {props.fact !== undefined && props.fact !== null && props.fact !== "" && !(open && props.foldedFact === true) && (
        <span class={props.loud === true ? "f loud" : "f"}>
          <span class="dot" aria-hidden="true">
            &middot;
          </span>{" "}
          {props.fact}
        </span>
      )}
      {held && !open && (
        <span class="f loud unsaved">
          <span class="dot" aria-hidden="true">
            &middot;
          </span>{" "}
          not saved
        </span>
      )}
    </>
  );
  const children = props.children;
  return (
    <section ref={box} class={"sec" + (shown ? " open" : " closed") + (props.bare === true ? " bare" : "")} id={props.id} data-section={props.name} data-first={props.first === true ? "true" : undefined}>
      <div class="sechr">
        <h2 class="sech" id={base + "-h"}>
          <button
            type="button"
            class="secw"
            aria-expanded={open}
            aria-controls={open || held ? base + "-b" : undefined}
            onClick={() => {
              remember(props.page, props.name, !open);
              setOpen(!open);
            }}
          >
            <span class="chev" aria-hidden="true">
              {open ? "▾" : "▸"}
            </span>
            {words}
          </button>
        </h2>
        {shown && props.right !== undefined && props.right !== null && <span class="secr">{props.right}</span>}
      </div>
      {(shown || held) && (
        <div class="secb" id={base + "-b"} role="group" aria-labelledby={base + "-h"} hidden={!shown}>
          <Hold.Provider value={hold}>
            <Asked.Provider value={asked}>{typeof children === "function" ? (children as () => ComponentChildren)() : children}</Asked.Provider>
          </Hold.Provider>
        </div>
      )}
    </section>
  );
}
