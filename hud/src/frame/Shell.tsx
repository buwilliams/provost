import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import type { Frame, ProductsPage } from "../api";
import { RecordActions } from "../parts/head";
import { agentActivity, deletionReview, pageUnder, productTab, withLine } from "../router";
import type { Route } from "../router";
import { ProductNav } from "./ProductNav";
import { NavBar } from "./NavBar";
import type { NavDef } from "./page";
import type { Part } from "./crumbs";

import { Drafts } from "./Drafts";
import { HomeRuns, useHomeRuns } from "./HomeRuns";
import { Talk } from "./Talk";
import { useEdge } from "./TalkEdge";
import type { Waits } from "./TalkEdge";
import { TopBar } from "./TopBar";
import type { Below } from "./zoom";

/**
 * The breadcrumb, Product tabs, current page and resizable Provost Agent.
 * `route` is the address the frame was read for: the right rail takes the line in view and an ask's row from it.
 * `crumbs` are the breadcrumb's parts for that address; `here` gives the actions scoped to one record.
 * The frame owns the fold and width of "Provost Agent": the rail is drawn by them, and its one toggle is in the top bar.
 */
export function Shell(props: {
  frame: Frame | null;
  portfolio?: ProductsPage;
  again?: () => void;
  live: boolean;
  out: string | null;
  into: string | null;
  below?: Below[];
  route?: Route | null;
  crumbs?: Part[] | null;
  here?: ((close: () => void) => ComponentChildren) | null;
  /** Local views or variations for the current page. */
  nav?: { def: NavDef; route: Route } | null;
  children: ComponentChildren;
}) {
  const frame = props.frame;
  const profiles = props.route?.name === "agents" || props.route?.name === "profile-runs";
  const history = useHomeRuns(frame?.home_runs && !frame.banner ? (profiles ? "profiles" : "products") : null);
  const record = props.route?.thing && ["feature", "outcome", "task", "release"].includes(props.route.name) ? props.route : null;
  const product = frame?.banner?.product;
  const base = product && withLine(product.href, { v: record?.line ?? undefined });
  const nav = props.nav && <NavBar def={props.nav.def} route={props.nav.route} frame={frame} />;
  const review = record?.thing && product && !frame?.banner?.record.read_only && deletionReview(product.id, record.thing, record.line);
  const dropdown = useRef<HTMLDetailsElement>(null);
  const closeActions = () => { if (dropdown.current) dropdown.current.open = false; };
  useEffect(() => {
    if (!record) return;
    const outside = (event: Event) => {
      if (dropdown.current?.open && !dropdown.current.contains(event.target as Node)) closeActions();
    };
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, [record?.address]);
  const actions = record && base && (
    <details
      class="recordActions" ref={dropdown}
      key={record.address}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.currentTarget.open = false;
          e.currentTarget.querySelector("summary")?.focus();
        }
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
        {props.here?.(closeActions)}
        {review && <a class="delete" href={review}>Delete {record.thing}…</a>}
      </div>
    </details>
  );
  const aside = useRef<HTMLElement>(null);
  const main = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    // Leave the sidebar in place, but open a new Run or upload at its heading.
    if (main.current && agentActivity(props.route?.name)) main.current.scrollTop = 0;
  }, [props.route?.address]);
  const edge = useEdge(aside);
  const [waits, setWaits] = useState<Waits>({ fresh: 0, answering: false });
  return (
    <HomeRuns.Provider value={history}>
      <Drafts address={props.route?.address}>
        <TopBar into={props.into} out={props.out} frame={frame} live={props.live} crumbs={props.crumbs} route={props.route ?? null} rail={{ edge, waits }} />

        <div id="space">
          {frame?.banner && props.route && <ProductNav runs={props.nav?.def?.runs} frame={frame} route={props.route} />}
          <div id="field">
            <div class="main" ref={main}>
              {!record && props.nav && !props.nav.def.linesOnly && props.nav.def.tabs.length > 1 && (
                <div class="localViews">{nav}</div>
              )}
              {!record && props.nav?.def.linesOnly && frame?.in_view && !frame.in_view.main && (
                <div class="variationsPanel">{nav}</div>
              )}
              <RecordActions.Provider value={actions}>{props.children}</RecordActions.Provider>
              {props.nav?.def.linesOnly && new URLSearchParams(props.route?.address.split("?")[1]).get("tab") === "settings" && frame?.in_view?.main !== false && (
                <div class="variationsPanel">{nav}</div>
              )}
            </div>
          </div>
        </div>
        <Talk frame={frame} portfolio={props.portfolio} again={props.again} route={props.route ?? null} edge={edge} aside={aside} waits={setWaits} />
      </Drafts>
    </HomeRuns.Provider>
  );
}
