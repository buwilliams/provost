// Menus keep their own address so the browser and the rail can both go Back.
// Existing Product tabs keep their URLs, filters and Variation.
import { withLine, type Route } from "../router";

const workspace = { workspace: "Provost", decisions: "Needs you" };
const product = {
  manage: "Manage Product", controls: "Work controls", delivery: "Delivery", measures: "Measures", summary: "Product summary",
};
export type RailView = keyof typeof workspace | keyof typeof product;

/** Kernels without interactive sessions still use the original overview. */
export function startAdvice(rail = false): string {
  return rail ? "Choose Start in Manage Product → Work controls" : "Choose Start on Overview";
}

export function railHref(base: string, view: RailView): string {
  const [path, query] = base.split("#")[0]!.split("?");
  const v = new URLSearchParams(query).get("v");
  const search = new URLSearchParams();
  if (v && /^\d+$/.test(v)) search.set("v", v);
  search.set("rail", view);
  return path + "?" + search;
}

export function railView(route: Route): RailView | null {
  const query = new URLSearchParams(route.address.split("?")[1]);
  const view = query.get("rail");
  if (!view || query.has("tab") || query.has("sources")) return null;
  const choices = route.name === "products" ? workspace : route.name === "product" ? product : {};
  return Object.hasOwn(choices, view) ? view as RailView : null;
}

export function railTitle(route: Route): string | null {
  const view = railView(route);
  return view && { ...workspace, ...product }[view];
}

export function railParent(route: Route): string | null {
  const view = railView(route);
  if (view === "decisions") return railHref("/", "workspace");
  if (route.product === null) {
    if (["agents", "machines", "tokens", "emergency-stop"].includes(route.name) ||
        (route.name === "agent-runs" && !route.thing && !route.address.includes("review=")) ||
        (route.name === "uploads" && !route.address.includes("sources="))) return railHref("/", "workspace");
    return null;
  }
  const base = withLine("/p/" + encodeURIComponent(route.product), { v: route.line });
  if (view === "manage") return base;
  if (view === "summary") return railHref(base, "measures");
  if (view || (route.name === "variations" && !route.thing)) return railHref(base, "manage");
  if (route.name !== "product") return null;
  const tab = new URLSearchParams(route.address.split("?")[1]).get("tab");
  if (tab === "settings" || tab === "vision") return railHref(base, "manage");
  if (tab && ["velocity", "pace", "estimate"].includes(tab)) return railHref(base, "measures");
  if (tab && ["working", "main", "committed", "dev", "production", "delivery", "deploy"].includes(tab)) return railHref(base, "delivery");
  return null;
}
