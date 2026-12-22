import type { Frame, LineRow, Session } from "../api";
import { pageUnder, productTab, withLine, type Route } from "../router";
import { thingHref, type Part } from "./crumbs";
import { railTitle, railView } from "./detailLinks";
import { conversationName } from "./SessionMenu";
import { sessionHref } from "./SessionDock";

export const collections = ["outcomes", "releases", "features"] as const;
export const contract = /^(OUT|REL|FEA|TSK|FND)-[1-9]\d*$/;
export function lineLabel(line?: Pick<LineRow, "main" | "letter"> | null) {
  return line && !line.main ? line.letter || "Original" : "";
}
export function addressOf(product: string, line: number | null, record?: string | null, parent?: string | null) {
  const base = withLine("/p/" + encodeURIComponent(product), { v: line });
  const href = (record && thingHref(base, record)) || base;
  return parent && (record?.startsWith("TSK-") || record?.startsWith("FND-"))
    ? href + (href.includes("?") ? "&" : "?") + "f=" + parent
    : href;
}
export function recordOf(route: Route) {
  const query = new URLSearchParams(route.address.split("?")[1]);
  const id = route.thing ?? query.get("at") ?? query.get("record");
  return id && contract.test(id) ? id : undefined;
}
export function activityHref(base: string, record?: string) {
  return pageUnder(base, "history" + (record ? "?thing=" + record : ""));
}

const pageLabels: Record<string, string> = {
  "agent-runs": "Agent Runs",
  "profile-runs": "Profile runs",
  "emergency-stop": "Shutdown",
  products: "Products",
  agents: "Agent profiles",
  history: "Activity",
  variations: "Variations",
  need: "Decision",
  configure: "Settings",
  changed: "Changes",
  leaving: "Work details",
  brought: "Product setup",
  outside: "From outside",
  stands: "Standing instructions",
  deploy: "Environments",
  needs: "Needs You",
  spec: "Specification",
  "#new": "New Product",
  "#plan": "Start with a plan",
  "#plan-spec": "Plan from specification",
  "#plan-repo": "Plan from repository",
  "#bring": "Bring in a Product",
};
export const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
export function destination(route: Route, hash = "") {
  const params = new URLSearchParams(route.address.split("?")[1]);
  const tab = params.get("tab");
  const view = railView(route);
  const collection = route.name === "product" ? collections.find(key => key === tab) : undefined;
  const home = route.name === "products" && !params.size && !pageLabels[hash];
  const settings = !route.product && !home;
  const bare = ["product", "outcome", "feature", "release"].includes(route.name) && !view && !tab && !params.has("sources");
  const spec = tab === "spec" || view === "document" || (route.name === "task" && !tab && !view && !params.has("sources"));
  const page = spec
    ? "Specification"
    : tab === "deploy"
      ? "Delivery"
      : pageLabels[hash] ||
        (view === "decisions" ? "Needs You" : railTitle(route)) ||
        pageLabels[tab || route.name] ||
        capital(tab || route.name);
  return { collection, home, settings, bare, spec, page, tab, menu: home || !!collection || view === "workspace" };
}

export interface WorkspaceTab {
  key: string;
  label: string;
  view: string;
  root: string;
  variation?: string;
  detail: string;
  href: string;
  session?: string;
  product?: string;
  line?: number;
  record?: string;
}

export function tabTrail(tab: WorkspaceTab, variation = tab.variation) {
  return [tab.root, variation, tab.detail, tab.view].filter(Boolean).join(" / ");
}

export function pageTab(frame: Frame, route: Route, hash: string, crumbs?: Part[] | null): WorkspaceTab {
  const { page, spec, tab } = destination(route, hash);
  const product = frame.banner?.product;
  const id = recordOf(route);
  const shared = route.name === "variations" || tab === "velocity" || tab === "pace";
  const record = shared ? undefined : id;
  const heading = frame.path.find(p => p.id === record)?.name;
  const view = route.name === "notfound" ? "Unavailable" : page;
  const line = product ? frame.line : undefined;
  const base = product ? withLine(route.address, { v: line }) : route.address;
  const href = base + hash;
  const canonical = new URL(href, location.origin);
  canonical.searchParams.sort();
  const key = shared
    ? [product?.id, view].join("/")
    : spec && product
      ? productTab(addressOf(product.id, frame.line, id), "spec")
      : canonical.pathname + canonical.search + canonical.hash;
  const detail = shared
    ? ""
    : record
      ? [heading, record].filter(Boolean).join(" · ")
      : route.thing || (route.name === "configure" && crumbs?.at(-1)?.label !== view ? crumbs?.at(-1)?.label : "");
  const variation = product && !shared ? lineLabel(frame.in_view) : undefined;
  return {
    key,
    label: shared ? view : record || route.thing || view,
    view,
    root: product?.name || "Provost",
    variation,
    detail: detail || "",
    href,
    record,
    product: product?.id,
    line,
  };
}

export function agentTab(s: Session, name: string, variation: string): WorkspaceTab {
  const record = s.thing ?? s.features?.[0];
  const detail = record ? [s.title !== record && s.title, record].filter(Boolean).join(" · ") : undefined;
  const path = [detail, s.view_run, s.view].filter(Boolean).join(" / ");
  return {
    key: "session/" + s.id,
    session: s.id,
    product: s.product,
    line: s.line,
    record,
    href: sessionHref(s),
    label:
      record || s.view_run || s.view || (s.kind === "agent" ? (s.product ? "Agent" : "Provost Agent") : conversationName(s)),
    view: "Session",
    root: name,
    variation,
    detail: path,
  };
}

export interface Group {
  tabs: WorkspaceTab[];
  active?: string;
}
export interface Layout {
  groups: Group[];
  focus: number;
  axis: "right" | "below";
}
export const initialLayout = (): Layout => ({ groups: [{ tabs: [] }], focus: 0, axis: "right" });
export function activeTab(layout: Layout, index = layout.focus) {
  const group = layout.groups[index];
  return group?.tabs.find(t => t.key === group.active);
}
export function showTab(layout: Layout, tab?: WorkspaceTab, index = layout.focus): Layout {
  const groups = layout.groups.slice();
  const tabs = groups[index]?.tabs.slice() ?? [];
  if (tab) {
    const existing = tabs.findIndex(t => t.key === tab.key);
    if (existing < 0) tabs.push(tab);
    else tabs[existing] = tab;
  }
  groups[index] = { tabs, active: tab?.key };
  return { ...layout, groups, focus: index };
}
export function closeTab(layout: Layout, index: number, key: string): Layout {
  const groups = layout.groups.slice();
  const group = groups[index]!;
  const tabs = group.tabs.filter(t => t.key !== key);
  const at = group.tabs.findIndex(t => t.key === key);
  if (!tabs.length && groups.length > 1) {
    groups.splice(index, 1);
    return { ...layout, groups, focus: 0 };
  }
  groups[index] = { tabs, active: group.active === key ? (tabs[at] ?? tabs[at - 1])?.key : group.active };
  return { ...layout, groups };
}
export function moveTab(layout: Layout, from: number, key: string, to: number, before?: string): Layout {
  const tab = layout.groups[from]?.tabs.find(t => t.key === key);
  if (!tab || key === before || !layout.groups[to]) return layout;
  const next = showTab(layout, tab, to);
  const tabs = next.groups[to]!.tabs.filter(t => t.key !== key);
  const at = tabs.findIndex(t => t.key === before);
  tabs.splice(at < 0 ? tabs.length : at, 0, tab);
  next.groups[to]!.tabs = tabs;
  return from === to ? next : closeTab(next, from, key);
}
