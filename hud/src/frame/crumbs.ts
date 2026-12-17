// The breadcrumb, part by part: where he is, with every part before the last a link going back.
// The kernel's path gives the stops of the rail (Products, the Product, an Outcome, a Release, a Feature, a Task);
// the parts for a tab, for the Runs a run is one of, and for a page that hangs from the Product are made here,
// from the address. The kernel's path itself is left as it is: the rail, "About" and Zoom out read it.

import type { Crumb, Frame, LineRow } from "../api";
import { tabHref } from "../parts/head";
import { agentRunsHref, hangs, importReview, isRecordTab, reviewingRuns, ofAThing, pageUnder, productTab, uploadDetail, withLine, withSession } from "../router";
import type { Route, RouteName } from "../router";
import { crumbLine } from "./page";

/** One part of the breadcrumb. */
export interface Part {
  /** What it reads: the Product by its name, a thing by its number, a tab or a page by its name. */
  label: string;
  /** Where it goes: the place itself. The last part's is the address he is at. */
  href: string;
  /** Said on hover: the thing's name, or what the page is. */
  title: string;
  /** The variation in view at it, said after the label ("FEA-9 · A"); null: none. */
  line: string | null;
  /** It is a tab of the part before it, not a place of its own. */
  tab: boolean;
}

/** The tabs of each level after its first, by their `?tab=` key: the first tab is the level's own part. */
const TABS: Partial<Record<RouteName, Record<string, string>>> = {
  product: { sources: "Sources", working: "Working", committed: "Main", main: "Main", dev: "DEV", production: "Production", delivery: "Delivery", settings:"Settings", vision:"Product vision",tasks:"Tasks",outcomes: "Outcomes", releases: "Releases", features: "Features", runs: "Runs", deploy: "Deployment", velocity: "Velocity", pace: "Pace", estimate: "Estimate", needs: "Needs you" },
  outcome: { features: "Features", runs: "Runs" },
  release: { features: "Features", runs: "Runs" },
  feature: { tasks: "Tasks", runs: "Runs" },
  task: { runs: "Runs" },
  cost: { comes: "Cost and limits", budgets: "Budget balances", machines: "Machines" },
  changed: { management: "Plan" },
  run: { package: "Package", commands: "Commands" },
  configure: { budget: "Budget and dates", outcomes: "Outcomes", releases: "Releases", features: "Features", tasks: "Tasks", stands: "Standing instructions", documents: "Documents", agent: "Agent profiles" },
};

/** What a page that is not a stop of the rail is called in the breadcrumb. */
const PAGES: Partial<Record<RouteName, string>> = {
  changed: "Change details",
  history: "Activity",
  variations: "Variations",
  configure: "Settings",
  outside: "From outside",
  cost: "Record a bill",
  report: "Report",
  leaving: "Work details",
  limits: "Edit limits",
  brought: "What Provost made of it",
  agents: "Agent profiles",
  "emergency-stop": "Emergency stop",
  tokens: "Tokens",
  machines: "Machines",
  notfound: "Not found",
};

/** What such a page is, said on hover over its part: what stood after the bar in the top bar before. */
const TITLES: Partial<Record<RouteName, string>> = {
  measures: "Velocity, Pace and the estimate",
  cost: "Record a bill",
  report: "The report for those who fund the work",
  needs: "What needs you",
  need: "Needs you",
  outside: "From outside",
  changed: "Change details",
  configure: "Settings",
  history: "Activity",
  agents: "Agent profiles",
  "emergency-stop": "Emergency stop",
  tokens: "Tokens",
  run: "A run, and its technical detail",
  leaving: "Work details",
  limits: "Edit limits",
  machines: "Machines",
  variations: "Compare variations",
  brought: "What Provost made of it",
};

/** The letter an Outcome's, a Release's, a Feature's or a Task's address has for it. */
const LETTER: Record<string, string> = { OUT: "o", REL: "r", FEA: "f", TSK: "t" };

/** What a stop of the path is called in the breadcrumb: the Product by its name, what is below by its number. */
function stopName(crumb: Crumb): string {
  if (crumb.stop === "products" || crumb.stop === "product") return crumb.name;
  return crumb.id ?? crumb.name;
}

function ofStop(frame: Frame, crumb: Crumb): Part {
  return { label: stopName(crumb), href: crumb.href, title: crumb.name, line: crumbLine(frame, crumb), tab: false };
}

function made(label: string, href: string, title: string = label, tab = false): Part {
  return { label, href, title, line: null, tab };
}

/** The `?tab=` of an address, or null. */
function tabAsked(address: string): string | null {
  const queryAt = address.indexOf("?");
  return queryAt < 0 ? null : new URLSearchParams(address.slice(queryAt + 1).split("#")[0]).get("tab");
}

/** The address of a page's first tab from the address of another of its tabs: `?tab=` and the change open there (`?change=`) dropped, the rest kept. */
function firstTab(address: string): string {
  const [path, rest = ""] = tabHref(address, "", "").split("?");
  const query = new URLSearchParams(rest);
  query.delete("change");
  const text = query.toString();
  return path + (text !== "" ? "?" + text : "");
}

/** True on a tab of a level that is not its first: an unknown `?tab=` opens the first tab, and is the first tab in every way. */
export function onATab(route: Route): boolean {
  const tab = tabAsked(route.address);
  return tab !== null && route.name !== "configure" && (TABS[route.name] ?? {})[tab] !== undefined;
}

/** The page of a thing under the Product's address, on the line the Product's address is on; null for a number that is no thing's. */
export function thingHref(productHref: string, thing: string): string | null {
  const letter = LETTER[thing.split("-")[0] ?? ""];
  if (letter === undefined || !/^[A-Z]+-\d+$/.test(thing)) return null;
  return pageUnder(productHref, letter + "/" + thing);
}

/** Product and record variations have separate names, even when they share a letter. */
export function variationName(line: LineRow, of: string | null): string {
  if (line.main) return "Main line";
  if (line.letter === null) return "Earlier main line";
  return (of && line.of?.kind === "product" ? "Product variation " : "Variation ") + line.letter;
}

/** Switching lines preserves the tab only for the same record. */
export function keepTab(href: string, address?: string): string {
  if (!address && typeof window === "undefined") return href;
  const [here, search] = (address ?? window.location.pathname + window.location.search).split("#")[0]!.split("?");
  const tab = new URLSearchParams(search).get("tab");
  const [path, query] = href.split("?") as [string, string | undefined];
  if (tab === null || path !== here) return href;
  const asked = new URLSearchParams(query ?? "");
  if (asked.has("tab")) return href;
  asked.set("tab", tab);
  return path + "?" + asked.toString();
}

/** A Product variation can be the base of a Feature or Outcome. Its own link leads
 * to the Product, so keep the record in view when switching back to that base. */
export function lineHref(row: LineRow, of: string | null): string {
  if (of && /^\/p\/[^/?]+(?:\?|$)/.test(row.href)) return thingHref(row.href, of) ?? row.href;
  return row.href;
}

/**
 * The breadcrumb of the page at `route`, drawn in `frame`. `title` is what the page says of itself (the question
 * of one thing that needs him): the last part's hover. With no route the parts are the kernel's path alone.
 */
export function crumbsOf(frame: Frame, route: Route | null, title: string | null = null): Part[] {
  const path = frame.path;
  const stops = path.map((crumb) => ofStop(frame, crumb));
  if (route === null) return stops;
  const name = route.name;
  const tab = tabAsked(route.address);
  const tabs = TABS[name] ?? {};
  const tabLabel = tab !== null ? (tabs[tab] ?? null) : null;
  let parts: Part[];

  if (name === "products" || name === "product" || name === "outcome" || name === "release" || name === "feature" || name === "task") {
    // A stop of the rail: the kernel's path, and the tab on view after it when it is not the first.
    parts = stops;
    if (name === "product" && tab === "delivery") parts = [...parts, made("Settings", productTab(route.address, "settings"))];
    if (reviewingRuns(route)) {
      parts = [...parts, made("Needs you", productTab(route.address, "needs")), made("Repeated work", route.address)];
    } else if (tabLabel !== null && parts.length > 0) parts = [...parts, made(tabLabel, route.address, tabLabel + " of " + parts[parts.length - 1]!.label, true)];
  } else {
    // Everything else stands under the Product, or under nothing but Products.
    const at = path.findIndex((crumb) => crumb.stop === "product");
    const banner = frame.banner?.product ?? null;
    let product: Part | null = at >= 0 ? stops[at]! : null;
    // A frame whose path does not reach the Product it is of still names it.
    if (product === null && banner !== null && route.product !== null) product = made(banner.name, banner.href);
    const top = at >= 0 ? stops.slice(0, at) : stops.filter((_, i) => path[i]!.stop === "products");
    parts = product !== null ? [...top, product] : top;
    const fromSession = new URLSearchParams(route.address.split("?")[1]).get("session") || undefined;
    const own = (TITLES[name] ?? PAGES[name] ?? "");

    if (name === "uploads") {
      parts.push(made("Uploads", "/uploads"));
      const detail = uploadDetail(route);
      if (detail) parts.push(made(detail, route.address));
    } else if (name === "profile-runs" || name === "agent-runs") {
      const profiles = name === "profile-runs";
      const review = importReview(route);
      if (profiles) parts.push(made("Agent profiles", "/agents"));
      if (!review || route.thing) parts.push(made("Agent Runs", withSession(agentRunsHref(profiles ? "profiles" : "products"), profiles ? undefined : fromSession)));
      if (route.thing) parts.push(made(route.thing, review ? agentRunsHref("products", route.thing) : route.address));
      if (review) parts.push(made("Review import", route.address));
    } else if (name === "run") {
      // A Run belongs under its Product.
      if (product !== null) parts.push(made("Runs", withSession(tabHref(product.href, "runs", "product"), fromSession), "The runs of " + product.label));
      const run = route.thing ?? "A run";
      if (tabLabel !== null) {
        // A tab of the run after its first: the run goes back to its first tab.
        parts.push(made(run, firstTab(route.address), own));
        parts.push(made(tabLabel, route.address, tabLabel + " of " + run, true));
      } else parts.push(made(run, route.address, own));
    } else if (name === "configure" && product !== null) {
      const record = new URLSearchParams(route.address.split("?")[1]).get("record");
      if (isRecordTab(tab) && tabLabel) {
        parts.push(made(tabLabel, productTab(product.href, tab)));
        const href = record && thingHref(product.href, record);
        if (record && href) {
          parts.push(made(record, href));
          parts.push(made("Change", route.address));
        }
      } else {
        parts.push(made("Settings", productTab(product.href, "settings")));
        if (tabLabel) parts.push(made(tabLabel, route.address));
      }
    } else if (product && (name === "cost" || name === "limits" || name === "leaving")) {
      if (name === "leaving") {
        parts.push(made("Runs", productTab(product.href, "runs")));
        parts.push(made("Work details", route.address));
      } else {
        parts.push(made("Settings", productTab(product.href, "settings")));
        parts.push(made("Cost and limits", productTab(pageUnder(product.href, "cost"), "comes")));
        if (name === "limits") parts.push(made("Edit limits", route.address));
        else if (tab !== "comes") parts.push(made(tabLabel ?? "Record a bill", route.address));
      }
    } else if (product && (name === "outside" || name === "report")) {
      parts.push(made("Activity", pageUnder(product.href, "history")));
      parts.push(made(PAGES[name]!, route.address, own));
    } else if (name === "need") {
      if (product !== null) parts.push(made("Needs you", productTab(product.href, "needs"), "What needs you"));
      parts.push(made(route.thing ?? "Needs you", route.address, own));
    } else {
      if (product !== null && ofAThing(name) && route.thing !== null) {
        // A page about one thing hangs under that thing: by his path where he came by it, else by its own address.
        const came = path.findIndex((crumb, i) => i > at && crumb.id === route.thing);
        if (came >= 0) parts.push(...stops.slice(at + 1, came + 1));
        else {
          const href = thingHref(product.href, route.thing);
          if (href !== null) parts.push(made(route.thing, href));
        }
      }
      const label = PAGES[name] ?? name;
      if (tabLabel !== null && product !== null && hangs(name)) {
        // The page's own part goes back to its first tab, still about the thing it is of; a change open on a tab is left behind.
        parts.push(made(label, firstTab(route.address), own));
        parts.push(made(tabLabel, route.address, tabLabel, true));
      } else parts.push(made(label, route.address, own));
    }
  }
  // The line in view is kept on every part under the Product, where the path that was given does not carry it.
  if (route.line !== null) parts = parts.map((part) => (part.href.startsWith("/p/") && !/[?&]v=/.test(part.href) ? { ...part, href: withLine(part.href, { v: route.line }) } : part));
  const last = parts[parts.length - 1];
  if (last !== undefined && title !== null) parts[parts.length - 1] = { ...last, title };
  return parts;
}

/**
 * The last breadcrumb that names a place, skipping its tabs, with the
 * variation in view at it as the breadcrumb says it ("FEA-9 · B"): what he does there is done on that variation.
 */
export function placeOf(parts: Part[]): string | null {
  for (let i = parts.length - 1; i >= 0; i--) {
    const part = parts[i]!;
    if (!part.tab) return part.label + (part.line !== null ? " · " + part.line : "");
  }
  return null;
}
