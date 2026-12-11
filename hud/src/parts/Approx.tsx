// The mark "~" after a figure that holds an estimated part. What it means is said on the mark itself: on hover, and
// to a screen reader. No line of the page explains it (item 263).

import type { ComponentChildren } from "preact";
import "./section.css";

/** What "~" means where the kernel gave no reason of its own. */
export const APPROX_ESTIMATE = "an estimate";

/** The words of the mark: "about: brought in, not yet confirmed", or "about: an estimate". */
export function approxWords(why?: string | null): string {
  return "about: " + (why != null && why !== "" ? why : APPROX_ESTIMATE);
}

/**
 * A space and "~" at the figure's own size. `why` is the kernel's reason where it gave one (the banner's
 * `approx_why`: the figures rest on what he has not confirmed yet).
 */
export function Approx(props: { why?: string | null }) {
  const words = approxWords(props.why);
  return (
    <>
      {" "}
      <abbr class="approx" title={words} aria-label={words}>
        ~
      </abbr>
    </>
  );
}

/**
 * A text that carries "~" (the words of `approx`, a price "about $24.00 a month ~"), drawn with each "~" as the
 * mark that says what it means. A text with none is given back as it is.
 */
export function tilded(text: string, why?: string | null): ComponentChildren {
  const parts = text.split(/[ \u00a0]~/);
  if (parts.length === 1) return text;
  return parts.map((part, i) => (
    <>
      {part}
      {i < parts.length - 1 && <Approx why={why} />}
    </>
  ));
}
