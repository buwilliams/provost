import type { ComponentChildren } from "preact";
import { useRef, useState } from "preact/hooks";
import type { Frame } from "../api";
import { AgentInView } from "../parts/OpenClaude";
import { historyHref } from "../parts/head";
import { pageUnder, productTab, withLine } from "../router";
import type { Route } from "../router";
import { timeOf } from "../format";
import { ProductNav } from "./ProductNav";
import { NavBar } from "./NavBar";
import type { NavDef } from "./page";
import type { Part } from "./crumbs";

import { Talk } from "./Talk";
import { useEdge } from "./TalkEdge";
import type { Waits } from "./TalkEdge";
import { TopBar } from "./TopBar";
import type { Below } from "./zoom";

/**
 * The breadcrumb, Product tabs, current page and resizable Provost Agent.
 * `route` is the address the frame was read for: the right rail takes the line in view and an ask's row from it.
 * `crumbs` are the breadcrumb's parts for that address; `here` gives the page's own entries of the Menu.
 * The frame owns the fold and width of "Provost Agent": the rail is drawn by them, and its one toggle is in the top bar.
 */
export function Shell(props: {
  frame: Frame | null;
  live: boolean;
  out: string | null;
  into: string | null;
  below?: Below[];
  route?: Route | null;
  crumbs?: Part[] | null;
  here?: ((close: () => void) => ComponentChildren) | null;
  /** What the navigation bar under the banner holds, from the page in view; none: no bar. */
  nav?: { def: NavDef; route: Route } | null;
  children: ComponentChildren;
}) {
  const frame = props.frame;
  const record = props.route?.thing && ["feature", "outcome", "task", "release"].includes(props.route.name) ? props.route : null;
  const product = frame?.banner?.product;
  const base = product && withLine(product.href, { v: record?.line ?? undefined });
  const nav = props.nav && <NavBar def={props.nav.def} route={props.nav.route} frame={frame} />;
  const actions = record && base && (
    <details
      class="recordActions"
      key={record.address}
      onKeyDown={(e) => {
        if (e.key === "Escape") e.currentTarget.open = false;
      }}
      onFocusOut={(e) => {
        if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget as Node)) e.currentTarget.open = false;
      }}
    >
      <summary class="btn">Record actions ▾</summary>
      <div>
        {nav}
        {!frame?.banner?.record.read_only && (
          <>
            <a href={productTab(pageUnder(base, "configure"), record.name + "s") + "&record=" + record.thing}>Change {record.thing}</a>
            <a href={productTab(pageUnder(base, "configure"), "documents")}>Documents</a>
          </>
        )}
        <a href={historyHref(frame, record.thing) ?? undefined}>Activity</a>
      </div>
    </details>
  );
  const aside = useRef<HTMLElement>(null);
  const edge = useEdge(aside);
  const [waits, setWaits] = useState<Waits>({ fresh: 0, answering: false });
  return (
    <AgentInView.Provider value={frame?.agent ?? null}>
      <TopBar into={props.into} out={props.out} frame={frame} live={props.live} crumbs={props.crumbs} route={props.route ?? null} here={props.here} rail={{ edge, waits }} />

      <div id="space">
        {frame?.banner && props.route && <ProductNav runs={props.nav?.def?.runs} frame={frame} route={props.route} />}
        {!record && props.nav && (!props.nav.def.linesOnly || (frame?.in_view && !frame.in_view.main)) && nav}
        <div id="field">
          <div class="main">
            {actions}
            {props.children}
            {props.nav?.def.linesOnly && props.route?.address.includes("tab=settings") && frame?.in_view?.main !== false && <div class="variationsPanel">{nav}</div>}
            {frame?.banner && <footer class="synced">Updated · {timeOf(frame.now_ms, "UTC")} UTC</footer>}
          </div>
        </div>
      </div>
      <Talk frame={frame} route={props.route ?? null} edge={edge} aside={aside} waits={setWaits} />
    </AgentInView.Provider>
  );
}
