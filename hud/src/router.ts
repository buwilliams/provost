// The HUD's addresses, by the history API. Links are real <a href>, so a reload and Back work.

export type RouteName =
  | "products"
  | "product"
  | "outcome"
  | "release"
  | "feature"
  | "task"
  | "needs"
  | "need"
  | "changed"
  | "configure"
  | "outside"
  | "measures"
  | "cost"
  | "report"
  | "history"
  | "tokens"
  | "run"
  | "leaving"
  | "limits"
  | "agents"
  | "agent-runs"
  | "profile-runs"
  | "uploads"
  | "emergency-stop"
  | "machines"
  | "variations"
  | "brought"
  | "notfound";

export interface Route {
  name: RouteName;
  product: string | null;
  /**
   * The Outcome, Release, Feature or Task in view; on the history page and on what changed, the thing asked for;
   * on a run's page, the run; on the detail of one thing that needs him, the ask;
   * on the side-by-side view, the Outcome or Feature whose variations are compared (`?of=`; null: the Product's).
   */
  thing: string | null;
  /** At a Task: the Feature he came by. */
  f: string | null;
  /** `?v=`: the line in view; null is the main line. */
  line: number | null;
  /** `?put=`: the line whose confirm, to put it on DEV, is open; null: none is. Back closes it. */
  put: number | null;
  /** The address as it was asked for: path and query. */
  address: string;
}

const HANGING: RouteName[] = ["needs", "measures", "cost", "report", "history", "leaving", "limits", "changed", "configure", "outside", "variations", "brought"];
/** The hanging pages whose address may name one thing in `?thing=`. */
const OF_A_THING: RouteName[] = ["history", "changed"];
/** What the side-by-side view may be of, below the Product: an Outcome or a Feature. */
const COMPARED = /^(OUT|FEA)-\d+$/;
/** The pages that belong to no one Product. */
const APART: RouteName[] = ["tokens", "agents", "uploads", "emergency-stop", "machines"];
const CHAT_RUN = /^RUN-[1-9]\d*$/;

export function agentRunsHref(scope: "products" | "profiles", run?: string): string {
  return (scope === "profiles" ? "/agents/runs" : "/agent-runs") + (run ? "/" + run : "");
}

/** A detail keeps its originating Runs filter for the breadcrumb back. */
export function withSession(href: string, session?: string) {
  if (!session) return href;
  const [path, search] = href.split("?");
  const query = new URLSearchParams(search);
  query.set("session", session);
  return path + "?" + query;
}

/** Session history belongs to a Runs list, never to an individual Run. */
export function runsSession(route: Route): string | undefined {
  const query = new URLSearchParams(route.address.split("?")[1]);
  if ((route.name === "product" && query.get("tab") === "runs") ||
      (route.name === "agent-runs" && !route.thing && !importReview(route))) {
    return query.get("session") || undefined;
  }
}

/** A legacy chat has no Run. Its opaque key works only in the originating tab. */
export function importReviewHref(id: string): string {
  return CHAT_RUN.test(id) ? agentRunsHref("products", id) + "?review=import"
    : "/agent-runs?review=import&local=" + encodeURIComponent(id);
}

export function importReview(route: Route): string | null {
  if (route.name !== "agent-runs") return null;
  const query = new URLSearchParams(route.address.split("?")[1]);
  if (query.get("review") !== "import") return null;
  return route.thing ?? query.get("local");
}

export function agentActivity(name?: RouteName): boolean {
  return name === "agent-runs" || name === "profile-runs" || name === "uploads";
}

/** Uploads can open one original or proposal before there is a Product to host it. */
export function uploadDetail(route: Route): string | null {
  if (route.name !== "uploads") return null;
  const key = new URLSearchParams(route.address.split("?")[1]).get("sources");
  if (key?.startsWith("PLN-")) return "Review proposal";
  if (key?.startsWith("SRC-")) return "Source";
  return key === "add" ? "Add Sources" : null;
}

const LOWER: Record<string, { name: RouteName; id: RegExp }> = {
  o: { name: "outcome", id: /^OUT-\d+$/ },
  r: { name: "release", id: /^REL-\d+$/ },
  f: { name: "feature", id: /^FEA-\d+$/ },
  t: { name: "task", id: /^TSK-\d+$/ },
  run: { name: "run", id: /^RUN-\d+$/ },
  needs: { name: "need", id: /^ASK-\d+$/ },
};

export function parse(pathname: string, search: string): Route {
  const query = new URLSearchParams(search);
  const v = query.get("v");
  const line = v !== null && /^\d+$/.test(v) ? Number(v) : null;
  const p = query.get("put");
  const put = p !== null && /^\d+$/.test(p) ? Number(p) : null;
  const route = (name: RouteName, product: string | null = null, thing: string | null = null, f: string | null = null): Route => ({
    name,
    product,
    thing,
    f,
    line,
    put,
    address: pathname + search,
  });
  let segments: string[];
  try {
    segments = pathname.split("/").filter((s) => s !== "").map(decodeURIComponent);
  } catch {
    return route("notfound");
  }
  if (segments.length === 0) return route("products");
  if (segments.length === 1 && APART.includes(segments[0] as RouteName)) return route(segments[0] as RouteName);
  const profiles = segments[0] === "agents" && segments[1] === "runs";
  if (profiles || segments[0] === "agent-runs") {
    const base = profiles ? 2 : 1;
    const id = segments[base];
    if (segments.length > base + 1 || (id && !CHAT_RUN.test(id))) return route("notfound");
    return route(profiles ? "profile-runs" : "agent-runs", null, id);
  }
  if (segments[0] !== "p" || segments.length < 2) return route("notfound");
  const product = segments[1]!;
  // DEV offers use the line's own Overview address. Its confirmation lives on Variations.
  // An explicit tab such as Deploy keeps its own confirmation in place.
  const overview = (name: "product" | "outcome" | "feature", thing: string | null = null) => {
    const tab = query.get("tab");
    return route(put !== null && (!tab || tab === name || tab === "overview") ? "variations" : name, product, thing);
  };
  if (segments.length === 2) return overview("product");
  if (segments.length === 3) {
    const page = segments[2] as RouteName;
    if (!HANGING.includes(page)) return route("notfound", product);
    if (page === "variations") {
      const of = query.get("of");
      if (of !== null && !COMPARED.test(of)) return route("notfound", product);
      return route(page, product, of);
    }
    return route(page, product, OF_A_THING.includes(page) ? query.get("thing") : null);
  }
  if (segments.length === 4) {
    const lower = LOWER[segments[2]!];
    const id = segments[3]!;
    if (!lower || !lower.id.test(id)) return route("notfound", product);
    if (lower.name === "feature" || lower.name === "outcome") return overview(lower.name, id);
    return route(lower.name, product, id, lower.name === "task" ? query.get("f") : null);
  }
  return route("notfound", product);
}

/**
 * A tab of the Product by its key ("velocity", "pace", "estimate", "needs"), from the Product's address: `?tab=`
 * set beside the line in view, which the Product's address carries.
 */
export function productTab(productHref: string, key: string): string {
  const hashAt = productHref.indexOf("#");
  const whole = hashAt >= 0 ? productHref.slice(0, hashAt) : productHref;
  const queryAt = whole.indexOf("?");
  const query = new URLSearchParams(queryAt >= 0 ? whole.slice(queryAt + 1) : "");
  query.delete("put");
  query.delete("review");
  query.set("tab", key);
  return (queryAt >= 0 ? whole.slice(0, queryAt) : whole) + "?" + query.toString();
}

/** A detailed review belongs to Needs you on the same Product and line. */
export function reviewingRuns(route?: Route | null): boolean {
  if (route?.name !== "product") return false;
  const q = new URLSearchParams(route.address.split("?")[1]?.split("#")[0]);
  return q.get("tab") === "needs" && q.get("review") === "runs";
}

/** Older links to confirmations now filter the Needs you table. */
export const TO_CONFIRM = "yours-to-confirm";

export function deletionReview(product: string, thing: string, line?: number | null): string | null {
  const match = /^(OUT|REL|FEA|TSK)-[1-9]\d*$/.exec(thing);
  if (!match) return null;
  const tabs: Record<string, string> = { OUT: "outcomes", REL: "releases", FEA: "features", TSK: "tasks" };
  const base = withLine("/p/" + encodeURIComponent(product) + "/configure", { v: line });
  return productTab(base, tabs[match[1]!]!) + "&record=" + thing + "&review=delete";
}

export function isRecordTab(tab: string | null): tab is "outcomes" | "releases" | "features" | "tasks" {
  return tab === "outcomes" || tab === "releases" || tab === "features" || tab === "tasks";
}

/** Keep bookmarks to earlier chat Runs and Product tabs working. */
export function moved(route: Route, anchor = ""): string | null {
  const query = new URLSearchParams(route.address.split("?")[1]?.split("#")[0]);
  if (route.product === null) {
    const run = query.get("agent_run");
    if (!run || (run !== "history" && !CHAT_RUN.test(run))) return null;
    const profiles = route.name === "agents" || route.name === "profile-runs";
    return agentRunsHref(profiles ? "profiles" : "products", run === "history" ? undefined : run);
  }
  // Replace the Overview address before drawing so closing the confirm stays on the same Variations tab.
  if (route.name === "variations" && route.put !== null && route.address.split("?")[0] !== compareHref(route.product, null, null)) {
    return withLine(compareHref(route.product, route.thing, route.line), { put: route.put }) + anchor;
  }
  if (!["needs", "measures", "configure", "product"].includes(route.name)) return null;
  const asked = query.get("tab");
  const product = "/p/" + encodeURIComponent(route.product);
  const at = route.line !== null ? withLine(product, { v: route.line }) : product;
  if (route.name === "product" || (route.name === "configure" && !asked)) {
    if (anchor === "#budget") return productTab(pageUnder(at, "configure"), "budget") + anchor;
    if (anchor === "#remote" && asked !== "settings") return productTab(at, "settings") + anchor;
    if (route.name === "product" && query.has("sources") && !asked) return productTab(route.address, "sources");
    if (route.name === "product") return null;
  }
  // The old Configure index and its collection tabs now have a single home on the Product.
  // A record editor or an individual settings screen keeps its own address.
  if (route.name === "configure") {
    if (isRecordTab(asked)) {
      return query.get("record") ? null : productTab(at, asked);
    }
    return asked && ["budget", "stands", "documents", "agent"].includes(asked) ? null : productTab(at, "settings");
  }
  if (route.name === "measures") return productTab(at, asked === "pace" || asked === "estimate" ? asked : "velocity");
  return productTab(at, "needs") + (asked === "vet" ? "#" + TO_CONFIRM : "");
}

/** True for the pages that hang from the Product and are not stops of the rail. */
export function hangs(name: RouteName): boolean {
  return HANGING.includes(name) || name === "need";
}

/** True for the hanging pages that list one thing, named in the address (`?thing=`, `?of=`), or the whole Product when none is. */
export function ofAThing(name: RouteName): boolean {
  return OF_A_THING.includes(name) || name === "variations";
}

/** The file under src/pages that draws a route: "feature" is drawn by Feature.tsx. */
export function pageFile(name: RouteName): string {
  if (name === "agent-runs" || name === "profile-runs") return "AgentRuns";
  if (name === "emergency-stop") return "EmergencyStop";
  if (name === "notfound") return "NotFound";
  return name.charAt(0).toUpperCase() + name.slice(1);
}

/**
 * An address with the line in view and the open confirm set, kept or dropped: `v` and `put` each as a number sets it,
 * as null drops it, and left out keeps what the address has. The rest of the query and the part after "#" are kept.
 * Every link the HUD writes itself to a page of a Product goes through here, so the line in view holds.
 */
export function withLine(href: string, set: { v?: number | null; put?: number | null }): string {
  const hashAt = href.indexOf("#");
  const hash = hashAt >= 0 ? href.slice(hashAt) : "";
  const whole = hashAt >= 0 ? href.slice(0, hashAt) : href;
  const queryAt = whole.indexOf("?");
  const path = queryAt >= 0 ? whole.slice(0, queryAt) : whole;
  const query = new URLSearchParams(queryAt >= 0 ? whole.slice(queryAt + 1) : "");
  for (const key of ["v", "put"] as const) {
    const value = set[key];
    if (value === undefined) continue;
    if (value === null) query.delete(key);
    else query.set(key, String(value));
  }
  const text = query.toString();
  return path + (text !== "" ? "?" + text : "") + hash;
}

/** The side-by-side view of a thing's lines: the Product's, or (`of`) an Outcome's or a Feature's, with the line in view kept. */
export function compareHref(product: string, of: string | null, line: number | null): string {
  const href = "/p/" + encodeURIComponent(product) + "/variations" + (of !== null ? "?of=" + encodeURIComponent(of) : "");
  return line !== null ? withLine(href, { v: line }) : href;
}

export function current(): Route {
  return parse(window.location.pathname, window.location.search);
}

type Listener = (route: Route) => void;
const listeners = new Set<Listener>();

function tell(): void {
  const route = current();
  for (const listener of listeners) listener(route);
}

/** Go to one of the HUD's addresses without loading the page again. */
export function go(href: string): void {
  window.history.pushState(null, "", href);
  tell();
}

/** Go to another address in place of this one: an address that has moved leaves no step for Back to stop on. */
export function replace(href: string): void {
  window.history.replaceState(null, "", href);
  tell();
}

/** Hear every move: a link followed, Back, Forward. Returns the way to stop hearing. */
export function listen(listener: Listener): () => void {
  listeners.add(listener);
  window.addEventListener("popstate", tell);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) window.removeEventListener("popstate", tell);
  };
}

/**
 * A plain click on a link to one of the HUD's own addresses moves in place.
 * Anything else (another site, a new tab, a download, an address the HUD does not know) is left to the browser.
 */
export function follow(event: MouseEvent): void {
  if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  const target = event.target;
  if (!(target instanceof Element)) return;
  const link = target.closest("a[href]");
  if (!(link instanceof HTMLAnchorElement) || link.target !== "" || link.hasAttribute("download")) return;
  const to = new URL(link.href, window.location.href);
  if (to.origin !== window.location.origin) return;
  if (parse(to.pathname, to.search).name === "notfound") return;
  event.preventDefault();
  // The part after "#" is kept: a run's page opens at the part of the technical detail that was asked for.
  const here = window.location.pathname + window.location.search + window.location.hash;
  if (to.pathname + to.search + to.hash !== here) go(to.pathname + to.search + to.hash);
}

/**
 * A page under a Product's address ("/p/lantern?v=4" and "history" give "/p/lantern/history?v=4"):
 * the kernel's address of the Product carries the line in view in its query, and the page goes into the path before it.
 */
export function pageUnder(productHref: string, page: string): string {
  const queryAt = productHref.indexOf("?");
  if (queryAt < 0) return productHref + "/" + page;
  const v = new URLSearchParams(productHref.slice(queryAt + 1)).get("v");
  const under = productHref.slice(0, queryAt) + "/" + page;
  return v !== null && /^[0-9]+$/.test(v) ? withLine(under, { v: Number(v) }) : under;
}
