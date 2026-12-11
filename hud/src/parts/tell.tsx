// The words "Provost Agent" on a page, as a button: pressed, the rail opens (it is folded away by default)
// and the cursor is in its box. The frame listens (frame/TalkEdge.tsx, useEdge); nothing is typed for him.

import type { ComponentChildren } from "preact";
import { TELL } from "../frame/TalkEdge";
import "./tell.css";

/** Open "Provost Agent" and put the cursor in its box. */
export function openTalk(): void {
  if (typeof window !== "undefined") window.dispatchEvent(new Event(TELL));
}

/** A button that opens "Provost Agent"; with no children it reads "Provost Agent", drawn as a link in a sentence. `class` draws it as a button instead ("btn tell"). */
export function Tell(props: { children?: ComponentChildren; class?: string }) {
  return (
    <button class={props.class ?? "tell-link"} type="button" title="Open the Provost Agent, with the cursor in its box" onClick={openTalk}>
      {props.children ?? "Provost Agent"}
    </button>
  );
}
