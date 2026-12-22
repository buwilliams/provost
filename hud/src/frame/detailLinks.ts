// Each rail view has an address so Back, bookmarks and the command menu
// can all reach the same item. Existing tab URLs still open their content.
import { withLine, productTab, type Route } from "../router";
import { sourceHref } from "../parts/sourceData";

const workspace = { workspace: "Provost", decisions: "Needs you", summaries: "Products" };
const product = {
  manage: "Manage Product", controls: "Work controls", delivery: "Delivery", measures: "Measures", summary: "Product summary",
  lines: "Switch line", remote: "Remote", deletion: "Delete Product", work: "Current work",
};
const records = {
  outcome: { actions: "Record actions", lines: "Switch line", evidence: "Intent and evidence", document: "Specification" },
  release: { actions: "Record actions", budget: "Budget and dates", velocity: "Velocity", document: "Specification" },
  feature: { actions: "Record actions", lines: "Switch line", progress: "Progress", checks: "Verification", document: "Specification", attempts: "Attempts" },
  task: { actions: "Record actions" },
};
const menus = { products: workspace, product, ...records };
const titles = { ...workspace, ...product, ...records.outcome, ...records.release, ...records.feature };
export type RailView = keyof typeof titles;

export function startAdvice(rail = false): string {
  return rail ? "Choose Start in Manage Product → Work controls" : "Choose Start on Overview";
}

export function railRoot(address: string): string {
  const [path, query] = address.split("#")[0]!.split("?");
  const params = new URLSearchParams(query);
  const search = new URLSearchParams();
  for (const key of ["f", "v"]) {
    const val = params.get(key);
    if (val && (key === "v" ? /^\d+$/ : /^FEA-\d+$/).test(val)) search.set(key, val);
  }
  return path! + (search.size ? "?" + search : "");
}

export function railHref(base: string, view: RailView): string {
  const root = railRoot(base);
  return root + (root.includes("?") ? "&" : "?") + "rail=" + view;
}

export const provostMenu = railHref("/", "workspace");

export function railView(route: Route): RailView | null {
  const query = new URLSearchParams(route.address.split("?")[1]);
  const view = query.get("rail");
  if (!view || query.has("tab") || query.has("sources") || !Object.hasOwn(menus, route.name)) return null;
  const choices = menus[route.name as keyof typeof menus];
  return Object.hasOwn(choices, view) ? view as RailView : null;
}

export function railTitle(route: Route): string | null {
  const view = railView(route);
  const query = new URLSearchParams(route.address.split("?")[1]);
  if (route.name === "cost" && query.get("tab") === "bills") return "Bills";
  if (route.name === "changed" && query.has("tab")) return query.get("tab") === "product" ? "Product changes" : "Plan changes";
  if (query.has("sources")) return query.get("sources") === "add" ? "Add Sources" : "Sources";
  return view && titles[view];
}

// The trail handles normal clicks. These are the parents of direct visits,
// including Ctrl+K, bookmarks and a reload in the middle of a menu.
export function railParent(route: Route): string | null {
  const view = railView(route);
  const { name, address } = route;
  const [path, search] = address.split("?");
  const query = new URLSearchParams(search);
  const tab = query.get("tab");
  function without(...keys: string[]) {
    for (const key of keys) query.delete(key);
    return path! + (query.size ? "?" + query : "");
  }
  if (query.has("sources")) {
    if (name === "products" && query.get("sources") !== "add") return sourceHref(address, "add");
    const here = Object.hasOwn(records, name) && query.get("sources") !== "here";
    return sourceHref(address, here ? "here" : "");
  }
  if (name === "configure") {
    if (query.has("doc")) return without("doc");
    if (query.has("setting")) return without("setting");
    if (query.has("instruction")) return without("instruction");
  }
  if (query.has("attempt")) return without("attempt");
  if (query.has("bar")) return without("bar");
  if (query.has("missing")) return without("missing");
  if (query.has("put")) return without("put");
  if (query.has("variation")) return without("variation");
  if (name === "agent-runs" || name === "profile-runs") {
    if (query.has("review")) return without("review", "local");
    if (route.thing) {
      const list = path!.slice(0, path!.lastIndexOf("/"));
      const session = query.get("session");
      return session ? list + "?session=" + encodeURIComponent(session) : list;
    }
    if (query.has("session")) return without("session");
    return name === "profile-runs" ? "/agents" : provostMenu;
  }
  if (name === "machines") {
    if (query.has("limits")) return without("limits");
    if (query.has("product")) return without("product", "line");
    if (query.has("machine")) return without("machine");
  }
  if (name === "tokens" && query.has("token")) return without("token");
  if (name === "agents" && query.has("profile")) return without("profile");
  if (name === "uploads" && query.has("job")) return without("job");
  if (view === "decisions" || view === "summaries") return provostMenu;
  if (route.product === null) {
    if (["agents", "machines", "tokens", "emergency-stop", "uploads"].includes(name)) return provostMenu;
    return null;
  }
  const base = withLine("/p/" + encodeURIComponent(route.product), { v: route.line });
  if (Object.hasOwn(records, name)) {
    if (view || tab) return railRoot(address);
    return productTab(base, name + "s");
  }
  if (name === "history" || name === "changed") {
    if (query.has("change")) return without("change");
    if (tab && name === "changed") return without("tab");
  }
  if (name === "run" && (tab || query.has("commit"))) return without("tab", "commit");
  if (name === "cost") {
    if (query.has("bill")) return without("bill");
    if (tab !== "comes") return productTab(without("ask"), "comes");
  }
  if (name === "brought" && query.has("setup")) return without("setup");
  if (name === "outside" && query.has("say")) return without("say");
  if (name === "report" && query.has("at")) return without("at");
  if (name === "leaving" && query.has("work")) return without("work");
  if (name === "need") return productTab(base, "needs");
  if (name === "product" && tab === "runs" && query.has("session")) return without("session");
  if (name === "product" && tab === "pace" && query.has("loop")) return without("loop");
  if (name === "product" && tab === "needs" && query.has("review")) return without("review");
  if (name === "product" && tab === "delivery" && query.has("delivery")) return without("delivery");
  if (name === "product" && query.has("destination")) return without("destination");
  if (view === "manage" || view === "lines") return base;
  if (view === "deletion" || view === "remote") return productTab(base, "settings");
  if (view === "work") return productTab(base, "runs");
  if (view === "summary") return railHref(base, "measures");
  if (view || (name === "variations" && !route.thing)) return railHref(base, "manage");
  if (name !== "product") return null;
  if (tab === "settings" || tab === "vision") return railHref(base, "manage");
  if (tab && ["velocity", "pace", "estimate"].includes(tab)) return railHref(base, "measures");
  if (tab && ["working", "main", "committed", "dev", "production", "delivery", "deploy"].includes(tab)) return railHref(base, "delivery");
  return null;
}

/** Old notifications and bookmarks target sections of the former single page. */
export function railFragment(route: Route, hash: string): string | null {
  const target = route.name === "feature" ? (
    hash === "#checks" ? "checks" : hash === "#attempts" ? "attempts" : hash === "#parked" ? "actions" : null
  ) : route.name === "release" && hash === "#budget" ? "budget"
    : route.name === "product" && hash === "#remote" ? "remote"
    : route.name === "product" && hash === "#work" ? "work" : null;
  if (!target || railView(route) === target) return null;
  return railHref(route.address, target) + (target === "budget" ? hash : "");
}
