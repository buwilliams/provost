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
import type { Edge, Waits } from "./TalkEdge";
import { Workspace } from "./Workspace";
import { SessionDock } from "./SessionDock";
import { TopBar } from "./TopBar";
import type { Below } from "./zoom";

/**
 * The session workspace and the page-only fallback for older kernels.
 * `crumbs` are the breadcrumb's parts for that address; `here` gives the actions scoped to one record.
 */
export function Shell(props: {
  frame: Frame | null;
  portfolio?: ProductsPage;
  data?: unknown;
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
  // The kernel reads a Run on its recorded Variation. Keep the agent,
  // Requests and links out of that Run on the same line even with a stale ?v.
  const route = props.route?.name === "run" && frame?.banner
    ? { ...props.route, line: frame.in_view?.main && props.route.line === null ? null : frame.line }
    : props.route;
  const profiles = route?.name === "agents" || route?.name === "profile-runs";
  const history = useHomeRuns(frame?.home_runs && !frame.banner ? (profiles ? "profiles" : "products") : null);
  const record = route?.thing && ["feature", "outcome", "task", "release"].includes(route.name) ? route : null;
  const product = frame?.banner?.product;
  const base = product && withLine(product.href, { v: record?.line ?? undefined });
  const nav = props.nav && <NavBar def={props.nav.def} route={props.nav.route} />;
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
        {!frame?.sessions && nav}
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
    const pane = main.current;
    if (pane && agentActivity(route?.name)) pane.scrollTop = 0;
  }, [route?.address]);
  const edge = useEdge(aside);
  const [waits, setWaits] = useState<Waits>({ fresh: 0, answering: false });
  const legacy = (edge: Edge) => <>
        <TopBar into={props.into} out={props.out} frame={frame} live={props.live} crumbs={props.crumbs} lines={props.nav?.def.lines} route={route ?? null} rail={{ edge, waits }} />

        <div id="space">
          {frame?.banner && route && <ProductNav runs={props.nav?.def?.runs} frame={frame} route={route} />}
          <div id="field">
            <div class="main" ref={main}>
              {!record && props.nav && props.nav.def.tabs.length > 1 && (
                <div class="localViews">{nav}</div>
              )}
              <RecordActions.Provider value={actions}>{props.children}</RecordActions.Provider>
            </div>
          </div>
        </div>
  </>;
  const talk = (edge: Edge, requestsOnly = false) => <Talk frame={frame} requestsOnly={requestsOnly} embedded={frame?.sessions} portfolio={props.portfolio} again={props.again}
    route={route ?? null} edge={edge} aside={aside} waits={setWaits} />;
  return (
    <HomeRuns.Provider value={history}>
      <Drafts address={route?.address}>
        {frame?.sessions && route
          ? <SessionDock frame={frame} route={route}>{dock =>
              <Workspace {...props} frame={frame} route={route} edge={edge} requests={talk} fresh={waits.fresh} dock={dock}>
                <RecordActions.Provider value={actions}>{props.children}</RecordActions.Provider>
              </Workspace>}
            </SessionDock>
          : <>{legacy(edge)}{talk(edge)}</>}
      </Drafts>
    </HomeRuns.Provider>
  );
}
