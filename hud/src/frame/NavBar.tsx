// The navigation bar: one bar that belongs to the frame, directly under the banner, the full width of the page,
// holding still as the content scrolls (item 262: the tabs and the variations are navigation, not content).
// At its left the tabs of the page in view; at its right, where the thing in view has variations of its own (a
// Product, an Outcome, a Feature), the variation in view as the switch, Compare, and "+ New variation". Nothing else.
// A page says what its bar holds by `nav` (frame/page.ts); the frame draws it. Addresses are as they were: a tab is
// `?tab=`, a line is `?v=`, so reload, Back and a pasted link open the same place.

import { useEffect, useRef, useState } from "preact/hooks";
import type { Frame, LineRow } from "../api";
import { devUp } from "../parts/changes";
import { tabHref, tabOf } from "../parts/head";
import { NewVariation, segmentName } from "../parts/lines";
import type { Route } from "../router";
import { lineName, triesWords, variationInView } from "./page";
import type { NavDef } from "./page";
import "./navbar.css";

/** More lines than this in the switch and it is drawn as one button that opens a list, at any width. */
const SWITCH_MOST = 3;

/** What a line is called in full on the switch's button and its list: "Main line", "Variation A", "Earlier main line". */
function fullName(row: LineRow): string {
  return (row.main ? "Main line" : row.letter !== null ? "Variation " + row.letter : "Earlier main line") + stateOf(row);
}

/** What became of a variation that is no longer live, after its name: ", set aside", ", landed". */
function stateOf(row: LineRow): string {
  return row.main || row.state === "live" ? "" : row.state === "set_aside" ? ", set aside" : ", landed";
}

/**
 * A line's address with the tab on view kept: choosing a variation in the switch changes the line, not the tab he
 * is reading (the Deploy tab's bars are those of the line in view). Only where the address is this same page.
 */
export function keepTab(href: string): string {
  if (typeof window === "undefined") return href;
  const tab = new URLSearchParams(window.location.search).get("tab");
  const [path, query] = href.split("?") as [string, string | undefined];
  if (tab === null || path !== window.location.pathname) return href;
  const asked = new URLSearchParams(query ?? "");
  if (asked.has("tab")) return href;
  asked.set("tab", tab);
  return path + "?" + asked.toString();
}

/** The right side at a thing with variations of its own: the switch (or "no variations"), Compare, "+ New variation". */
function Lines(props: { lines: NonNullable<NavDef["lines"]>; frame: Frame | null }) {
  const { lines, of, locked } = props.lines;
  const [making, setMaking] = useState(false);
  const [picking, setPicking] = useState(false);
  const pick = useRef<HTMLSpanElement>(null);
  const product = props.frame?.banner?.product ?? null;
  const base = lines[0] ?? null;
  const beside = lines.slice(1);
  // A line stands in the switch while it is live, which a chosen one still is until it has landed. The line in
  // view stands in it whatever became of it (set aside, landed): the bar never says "no variations" over one.
  const shown = base !== null ? [base, ...beside.filter((row) => row.state === "live" || row.in_view)] : [];
  const compare = base !== null && beside.length > 0 ? base.compare_href : null;
  const called = of ?? product?.name ?? "this Product";
  const inView = shown.find((row) => row.in_view) ?? base;

  // Esc closes what is open in the bar; a press outside the list closes the list.
  useEffect(() => {
    if (!making && !picking) return;
    const key = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      setMaking(false);
      setPicking(false);
    };
    const press = (event: MouseEvent) => {
      if (picking && event.target instanceof Node && pick.current !== null && !pick.current.contains(event.target)) setPicking(false);
    };
    document.addEventListener("keydown", key);
    document.addEventListener("mousedown", press);
    return () => {
      document.removeEventListener("keydown", key);
      document.removeEventListener("mousedown", press);
    };
  }, [making, picking]);

  return (
    <>
      <div class={"lines" + (shown.length > SWITCH_MOST ? " many" : "")}>
        {shown.length > 1 ? (
          <>
            <span class="switch" role="group" aria-label={"The lines of " + called}>
              {shown.map((row) => (
                <a key={row.n} href={keepTab(row.href)} class={row.in_view ? "on" : undefined} aria-current={row.in_view ? "true" : undefined} title={fullName(row) + (row.words !== null ? ": " + triesWords(row.words) : "") + (row.in_view ? " (in view)" : "")}>
                  {segmentName(row)}
                  {stateOf(row)}
                </a>
              ))}
            </span>
            <span class="pick" ref={pick}>
              <button type="button" class="picked" aria-haspopup="true" aria-expanded={picking} onClick={() => setPicking(!picking)}>
                {inView !== null ? fullName(inView) : "Main line"} <span aria-hidden="true">{"▾"}</span>
              </button>
              {picking && (
                <span class="list" role="group" aria-label={"The lines of " + called}>
                  {shown.map((row) => (
                    <a key={row.n} href={keepTab(row.href)} class={row.in_view ? "on" : undefined} aria-current={row.in_view ? "true" : undefined} onClick={() => setPicking(false)}>
                      <b>{fullName(row)}</b>
                      {row.words !== null && <span>{triesWords(row.words)}</span>}
                      {!row.main && row.dev.his && devUp(row) && <em>on DEV</em>}
                    </a>
                  ))}
                  {compare !== null && (
                    <a class="cmp" href={compare} onClick={() => setPicking(false)}>
                      <b>Compare side by side</b>
                    </a>
                  )}
                </span>
              )}
            </span>
          </>
        ) : (
          <span class="none">no variations</span>
        )}
        {compare !== null && (
          <a class="compare" href={compare} title="The lines side by side: the ones in the switch, and any set aside or landed, which are kept">
            Compare
          </a>
        )}
        {product !== null && !locked && (
          <button class="newvar" type="button" aria-expanded={making} aria-label="New variation" onClick={() => setMaking(!making)}>
            + New<span class="full"> variation</span>
          </button>
        )}
      </div>
      {making && product !== null && (
        <div class="sheet">
          <NewVariation product={product.id} productName={product.name} of={of} called={called} base={base} banner={props.frame?.banner} close={() => setMaking(false)} />
        </div>
      )}
    </>
  );
}

/** The right side of a page with no variations of its own, while a variation is in view: which, as the way to it. */
function InView(props: { frame: Frame | null }) {
  const line = variationInView(props.frame);
  if (line === null) return null;
  const of = line.of !== null ? " of " + (line.of.kind === "product" ? line.of.name : line.of.id) : "";
  return (
    <div class="lines">
      <a class="inview" href={line.href} title={line.words !== null ? triesWords(line.words) : undefined}>
        {lineName(line)}
        {of} &rsaquo;
      </a>
    </div>
  );
}

/**
 * The bar. `def` is what the page in view gave (`PageDef.nav`); `route` is the address it was drawn for.
 */
export function NavBar(props: { def: NavDef; route: Route; frame: Frame | null }) {
  const { def } = props;
  const address = (def.address ?? props.route.address).replace(/&record=[A-Z]+-\d+/,"");
  const first = def.tabs[0].key;
  const on = tabOf(address, [first, ...def.tabs.slice(1).map((tab) => tab.key)]);
  return (
    <nav id="navbar" aria-label="This place">
      {!props.def.linesOnly && <div class="tabs" role="tablist">
        {def.tabs.map((tab) => (
          <a key={tab.key} role="tab" aria-selected={tab.key === on} class={tab.key === on ? "on" : undefined} href={tabHref(address, tab.key, def.named === true ? "" : first)}>
            {tab.label}
            {tab.count != null && tab.count > 0 && <span class="n">{tab.count}</span>}
            {tab.loud === true && (
              <span class="dot" title="Something here needs a look">
                <span class="sr">, something here needs a look</span>
              </span>
            )}
          </a>
        ))}
      </div>}
      {def.lines != null ? <Lines lines={def.lines} frame={props.frame} /> : <InView frame={props.frame} />}
    </nav>
  );
}
