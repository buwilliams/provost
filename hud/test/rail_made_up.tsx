// "You and Provost" as the frame holds it, with nothing else of the frame: the rail, its edge, and the one toggle
// that stands in the top bar. The tests of the box and of the fold draw this.

import { useRef, useState } from "preact/hooks";
import type { Frame } from "../src/api";
import { Talk } from "../src/frame/Talk";
import { Fold, useEdge } from "../src/frame/TalkEdge";
import type { Waits } from "../src/frame/TalkEdge";
import type { Route } from "../src/router";

export function Held(props: { frame: Frame | null; route?: Route | null }) {
  const aside = useRef<HTMLElement>(null);
  const edge = useEdge(aside);
  const [waits, setWaits] = useState<Waits>({ fresh: 0, answering: false });
  return (
    <>
      <header id="where">
        <Fold edge={edge} waits={waits} />
      </header>
      <Talk frame={props.frame} route={props.route ?? null} edge={edge} aside={aside} waits={setWaits} />
    </>
  );
}

/** He has opened the rail in this browser: what a test of the open rail starts from. */
export function opened(): void {
  window.localStorage.setItem("provost.talk.folded", "0");
}
