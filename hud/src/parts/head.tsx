// The head of a page down the rail: its title block, the addresses of its tabs, and what the one Menu says about
// the place (HereLinks). The tabs themselves are drawn by the frame's navigation bar (frame/NavBar.tsx), from the
// page's `nav`.
// The line of its variations is its own part (lines.tsx). Drawn from what the kernel gave; nothing is worked out.

import type { ComponentChildren } from "preact";
import type { Frame } from "../api";
import { variationInView } from "../frame/page";
import type { Tab } from "../frame/page";
import { withLine } from "../router";
import "./parts.css";

/**
 * The title block: the kind of thing in small capitals, its number and name, and one line about it; `right` is a
 * quiet button beside it; `tag` stands after the name (the variation in view).
 */
export function Head(props: { kind: ComponentChildren; id?: string; name: string; tag?: ComponentChildren; one?: ComponentChildren; right?: ComponentChildren }) {
  return (
    <div class="hd">
      <div>
        <div class="kind">{props.kind}</div>
        <h1>
          {props.id !== undefined && <b>{props.id}</b>}
          {props.name}
          {props.tag}
        </h1>
        {props.one !== undefined && props.one !== null && <p class="one">{props.one}</p>}
      </div>
      {props.right !== undefined && <div class="hd-r">{props.right}</div>}
    </div>
  );
}

/** The address of the Product's history, or of one thing's, under the Product in view, on the line in view. */
export function historyHref(frame: Frame, thing: string | null): string | null {
  const product = frame.banner?.product ?? null;
  if (product === null) return null;
  const href = product.href.split("?")[0] + "/history" + (thing !== null ? "?thing=" + encodeURIComponent(thing) : "");
  return withLine(href, { v: variationInView(frame)?.n ?? null });
}

/**
 * The Menu's entries about the place he is at, first under "Here": "Needs you here" when something does, "Changed
 * here" when something changed at this place or below it, and the history of the thing. Each is one line and a link;
 * following one closes the Menu. A page's `menu` returns this, then its own acts.
 * `thing` is the Outcome, Release, Feature or Task in view; null at the Product, whose history is the whole record's.
 */
export function HereLinks(props: { frame: Frame; needs: number; thing: string | null; close: () => void }) {
  const needsHref = props.frame.banner?.needs.href ?? null;
  const history = historyHref(props.frame, props.thing);
  const changed = props.frame.changed;
  const of = props.thing ?? props.frame.banner?.product.name ?? null;
  return (
    <>
      {props.needs > 0 && needsHref !== null && (
        <a role="menuitem" class="needs-here" href={needsHref} title="The open questions at this place, those that pause work first" onClick={props.close}>
          <b>Needs you here &middot; {props.needs}</b>
        </a>
      )}
      {changed !== null && changed.total > 0 && (
        <a role="menuitem" class="changed-here" href={changed.href} title="What changed here, for you to confirm" onClick={props.close}>
          <b>
            Changed here &middot; {changed.total}
            {changed.not_seen > 0 ? ", " + changed.not_seen + " not seen" : ""}
          </b>
        </a>
      )}
      {history !== null && (
        <a role="menuitem" class="history" href={history} title="Every change to its record, newest first" onClick={props.close}>
          <b>History{of !== null ? " of " + of : ""}</b>
        </a>
      )}
    </>
  );
}

export type { Tab };

/**
 * The tab an address asks for, of a level's own (`?tab=`). The first of `keys` is the level's first tab: it is the
 * one with no `?tab=`, and the one an unknown `?tab=` opens.
 */
export function tabOf<K extends string>(address: string, keys: readonly [K, ...K[]]): K {
  const queryAt = address.indexOf("?");
  const hashAt = address.indexOf("#");
  const query = queryAt >= 0 ? address.slice(queryAt + 1, hashAt > queryAt ? hashAt : undefined) : "";
  const asked = new URLSearchParams(query).get("tab");
  return keys.find((key) => key === asked) ?? keys[0];
}

/**
 * The address of one tab of the page at `address`: `?tab=` set, or dropped for the first tab (`first`). The line in
 * view (`?v=`) and the Feature he came by (`?f=`) are kept beside it; an open confirm (`?put=`) and "#…" are not.
 */
export function tabHref(address: string, key: string, first: string): string {
  const hashAt = address.indexOf("#");
  const whole = hashAt >= 0 ? address.slice(0, hashAt) : address;
  const queryAt = whole.indexOf("?");
  const path = queryAt >= 0 ? whole.slice(0, queryAt) : whole;
  const query = new URLSearchParams(queryAt >= 0 ? whole.slice(queryAt + 1) : "");
  query.delete("tab");
  query.delete("put");
  if (key !== first) query.set("tab", key);
  const text = query.toString();
  return path + (text !== "" ? "?" + text : "");
}
