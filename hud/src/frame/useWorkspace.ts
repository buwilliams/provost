import type { ComponentChildren } from "preact";
import { useCallback, useLayoutEffect, useRef, useState } from "preact/hooks";
import { ApiError, read, type Frame, type LineRow, type ProductsPage, type Session } from "../api";
import { go, productTab, type Route } from "../router";
import { draftKey, type Edits } from "./Drafts";
import { specName } from "./Specification";
import { type Dock } from "./SessionDock";
import type { Part } from "./crumbs";
import {
  activeTab,
  addressOf,
  agentTab,
  closeTab,
  destination,
  initialLayout,
  lineLabel,
  moveTab,
  pageTab,
  recordOf,
  showTab,
  tabTrail,
  type Layout,
  type WorkspaceTab,
} from "./workspaceTabs";

export interface DocumentPage {
  frame: Frame;
  route: Route;
  data?: unknown;
  children: ComponentChildren;
  again?: () => void;
  crumbs?: Part[] | null;
}

function owner(product: string, line: number) {
  return JSON.stringify([product, line]);
}
export function useWorkspace(page: DocumentPage, dock: Dock, portfolio: ProductsPage | undefined, showContent: () => void) {
  const { frame, route } = page;
  const hash = location.hash;
  const { home, menu, bare } = destination(route, hash);
  const [layout, set] = useState(initialLayout);
  const [notice, report] = useState("");
  const [retry, repeat] = useState(0);
  const documents = useRef(new Map<string, DocumentPage>()).current;
  const scroll = useRef(new Map<string, number>()).current;
  const edits = useRef<Edits>(new Map()).current;
  const [, redraw] = useState(0);
  const changed = useCallback(() => redraw(i => i + 1), []);
  useLayoutEffect(() => {
    if (!edits.size) return;
    function warn(event: BeforeUnloadEvent) {
      event.preventDefault();
      event.returnValue = true;
    }
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [edits.size]);
  const folders = useRef(new Map<string, Layout>()).current;
  const currentOwner = useRef("");
  const lines = useRef(new Map<string, LineRow>()).current;
  const selections = useRef(new Map<string, number>()).current;
  const opening = useRef<{ product: string; line?: number; compare?: boolean } | undefined>(undefined);
  const trail = useRef(new Map<string, string>()).current;
  const position = route.address + hash;
  const record = recordOf(route);
  const product = frame.banner?.product;
  const matches = (tab?: WorkspaceTab) => !!tab && !tab.session && tab.key === doc.key;
  const doc = pageTab(frame, route, hash, page.crumbs);
  const active = activeTab(layout);
  const session = (id?: string) => (id ? dock.sessions.find(s => s.id === id) : undefined);
  const selected = session(active?.session);
  const names = new Map(portfolio?.products.map(p => [p.id, p.name]));
  if (product) names.set(product.id, product.name);
  function variation(s: Session) {
    if (!s.product || !s.line) return "";
    const line =
      portfolio?.products.find(p => p.id === s.product)?.variation_needs?.find(l => l.line === s.line) ??
      lines.get(owner(s.product, s.line));
    return line ? lineLabel(line) : "Line " + s.line;
  }
  function breadcrumb(tab: WorkspaceTab, comparing = false) {
    if (!tab.product || !tab.line || tab.variation === undefined) return tabTrail(tab);
    const current =
      portfolio?.products.find(p => p.id === tab.product)?.variation_needs?.find(l => l.line === tab.line) ??
      lines.get(owner(tab.product, tab.line));
    const label = current ? lineLabel(current) : tab.variation;
    return tabTrail(tab, label || (comparing ? "main" : ""));
  }
  function describe(s: Session) {
    const name = s.product ? (names.get(s.product) ?? s.product) : s.kind === "sources" ? "Uploads" : "Provost";
    return agentTab(s, name, variation(s));
  }
  function navigate(href: string) {
    report("");
    dock.revealPage();
    if (href !== location.pathname + location.search + location.hash) go(href);
    else repeat(n => n + 1);
  }
  function visit(s: Session) {
    report("");
    dock.visit(s);
    showContent();
  }
  function activate(next: Layout, previous = active) {
    set(next);
    const item = activeTab(next);
    if (!item) return;
    showContent();
    const row = session(item.session);
    if (row) {
      // Refocusing a closed session must never resume its process implicitly.
      if (row.live) visit(row);
      else if (dock.linked) navigate(item.href);
    } else if (!item.session && (previous !== item || position !== item.href)) navigate(item.href);
  }
  function focus(index: number, key?: string) {
    const group = layout.groups[index]!;
    const next = key
      ? showTab(
          layout,
          group.tabs.find(t => t.key === key),
          index,
        )
      : { ...layout, focus: index };
    activate(next);
  }
  function draft(tab: WorkspaceTab) {
    if (!tab.product || tab.line === undefined || tab.session) return undefined;
    const name = tab.view === "Specification" ? specName(tab.record) : tab.label.startsWith("ASK-") ? tab.label : "";
    return name ? draftKey(tab.product, tab.line, name) : undefined;
  }
  function dirty(tab: WorkspaceTab) {
    return edits.has(draft(tab) ?? "");
  }
  function hasDraft(n: number) {
    return [...edits.keys()].some(key => {
      const [id, line] = JSON.parse(key);
      return id === product?.id && line === n;
    });
  }
  function forget(tab: WorkspaceTab) {
    documents.delete(tab.key);
    scroll.delete(tab.key);
    const key = draft(tab);
    if (key) edits.delete(key);
  }
  function close(index: number, tab: WorkspaceTab) {
    const last = !layout.groups.some((g, i) => i !== index && g.tabs.some(t => t.key === tab.key));
    if (last && dirty(tab) && !confirm("Discard unsaved changes to " + breadcrumb(tab) + "?")) return;
    const next = closeTab(layout, index, tab.key);
    const s = session(tab.session);
    if (last) {
      if (s) dock.detach(s);
      forget(tab);
    }
    if (index !== layout.focus || active !== tab) {
      set(next);
      return;
    }
    if (activeTab(next)) activate(next);
    else {
      set(next);
      dock.revealPage();
      closed.current = true;
    }
  }
  function detach(row: Session) {
    dock.detach(row);
    function drop(state: Layout) {
      let next = state;
      for (let i = state.groups.length - 1; i >= 0; i--) {
        if (state.groups[i]?.tabs.some(t => t.session === row.id)) next = closeTab(next, i, "session/" + row.id);
      }
      return next;
    }
    for (const [key, state] of folders) folders.set(key, drop(state));
    const next = drop(layout);
    if (selected?.id === row.id && activeTab(next)) activate(next);
    else set(next);
  }
  function split(axis: Layout["axis"]) {
    if (layout.groups.length > 1) return set({ ...layout, axis });
    if (!active) return;
    const next = showTab({ ...layout, axis }, active, 1);
    set(next);
  }
  function merge() {
    const tabs = new Map(layout.groups.flatMap(g => g.tabs.map(t => [t.key, t] as const)));
    set({ ...layout, groups: [{ tabs: [...tabs.values()], active: active?.key }], focus: 0 });
  }
  function move(from: number, key: string, to: number, before?: string) {
    activate(moveTab(layout, from, key, to, before));
  }
  function restore(id: string, n: number) {
    const key = owner(id, n);
    if (currentOwner.current === key) return layout;
    if (currentOwner.current) folders.set(currentOwner.current, layout);
    currentOwner.current = key;
    return folders.get(key) ?? initialLayout();
  }
  const last = useRef<string | undefined>(undefined);
  const pending = useRef(false);
  const wasLinked = useRef(dock.linked);
  const closed = useRef(false);
  // Address changes update just the focused group. Polls can refresh a document
  // or finish the initial matching-session lookup, never open arbitrary tabs.
  useLayoutEffect(() => {
    if (location.pathname + location.search !== route.address) return;
    const key = position + "|" + retry;
    const relinked = !wasLinked.current && dock.linked;
    wasLinked.current = dock.linked;
    const arrived = last.current !== key || (relinked && bare);
    last.current = key;
    if (product) {
      if (frame.in_view) lines.set(owner(product.id, frame.line), frame.in_view);
      selections.set(product.id, frame.line);
      if (record) {
        const title = frame.path.find(p => p.id === record)?.name;
        if (title) trail.set(owner(product.id, frame.line) + record, title);
      }
    }
    if (!menu && !bare) documents.set(doc.key, { frame, route, data: page.data, children: page.children, again: page.again });
    if (!arrived && !pending.current) return;
    if (dock.resolving) return;
    closed.current = false;
    pending.current = false;
    const request = opening.current;
    opening.current = undefined;
    let next = layout;
    if (request && request.product === product?.id && (request.line === undefined || request.line === frame.line)) {
      if (request.compare) next = { ...layout, axis: "right", focus: 1 - layout.focus };
      else next = restore(request.product, frame.line);
    }
    if (product && !currentOwner.current) currentOwner.current = owner(product.id, frame.line);
    if (menu) {
      if (next !== layout) set(next);
      return;
    }
    if (bare) {
      if (!dock.linked && selected) return;
      if (!dock.loaded || dock.busy) pending.current = true;
      const existing = dock.active;
      if (existing?.live) {
        set(showTab(next, describe(existing)));
        showContent();
      } else set(showTab(next));
      return;
    }
    set(showTab(next, doc));
    showContent();
  }, [route.address, hash, retry, frame.line, page.data, dock.loaded, dock.busy, dock.active?.id, dock.resolving, dock.linked]);
  useLayoutEffect(() => {
    if (!dock.focus || !dock.chosen) return;
    const chosen = describe(dock.chosen);
    pending.current = false;
    set(previous => showTab(previous, chosen));
    showContent();
  }, [dock.focus, dock.chosen]);
  function openProduct(id: string, href: string) {
    const n = selections.get(id);
    if (dock.linked || !selected) opening.current = { product: id, line: n };
    navigate(n === undefined ? href : addressOf(id, n));
  }
  async function select(line: LineRow, compare: boolean) {
    if (!product) return;
    const target = addressOf(product.id, line.n, record, route.f);
    const here = position;
    try {
      if (record) await read("place", { product: product.id, line: line.n, thing: record });
      if (location.pathname + location.search + location.hash !== here) return;
      if (compare) {
        const original = addressOf(product.id, frame.line, record, route.f);
        // Load the first page before the second so neither pane borrows
        // the other copy's data or revision.
        compareNext.current = productTab(target, "spec");
        navigate(productTab(original, "spec"));
      } else {
        opening.current = { product: product.id, line: line.n };
        navigate(target);
      }
    } catch (error) {
      if (location.pathname + location.search + location.hash !== here) return;
      if (record && error instanceof ApiError && error.code === "not_found") {
        opening.current = { product: product.id, line: line.n };
        navigate(addressOf(product.id, line.n));
        report(record + " is missing from " + (lineLabel(line) || "main") + ". Opened the Product instead.");
      } else report(String(error));
    }
  }
  const compareNext = useRef<string | undefined>(undefined);
  useLayoutEffect(() => {
    if (!compareNext.current || !matches(active) || active?.view !== "Specification") return;
    const href = compareNext.current;
    compareNext.current = undefined;
    opening.current = { product: product!.id, line: Number(new URL(href, location.href).searchParams.get("v")), compare: true };
    navigate(href);
  }, [active?.key, position]);
  function removed(line: LineRow) {
    if (!product) return;
    const key = owner(product.id, line.n);
    if (currentOwner.current === key) currentOwner.current = "";
    folders.delete(key);
    lines.delete(key);
    if (selections.get(product.id) === line.n) selections.delete(product.id);
    function purge(state: Layout) {
      let next = state;
      for (let i = state.groups.length - 1; i >= 0; i--)
        for (const t of state.groups[i]!.tabs) {
          if (t.product === product!.id && t.line === line.n) {
            forget(t);
            next = closeTab(next, i, t.key);
          }
        }
      return next;
    }
    for (const [id, state] of folders) folders.set(id, purge(state));
    set(purge(layout));
    if (frame.line === line.n) {
      opening.current = { product: product.id };
      navigate(product.href.split("?")[0]!);
    }
  }
  return {
    layout,
    active,
    selected,
    session,
    names,
    describe,
    breadcrumb,
    scroll,
    notice,
    report,
    dirty,
    hasDraft,
    edits,
    changed,
    focus,
    close,
    detach,
    split,
    move,
    merge,
    navigate,
    visit,
    select,
    removed,
    openProduct,
    heading:
      product && record
        ? (frame.path.find(p => p.id === record)?.name ?? trail.get(owner(product.id, frame.line) + record) ?? record)
        : undefined,
    document: (tab: WorkspaceTab) => (matches(tab) && !bare && !menu ? page : documents.get(tab.key)),
    inline:
      (home || bare || closed.current) && !active && !layout.groups[layout.focus]!.tabs.length && dock.active?.live
        ? dock.active
        : undefined,
  };
}
export type WorkspaceState = ReturnType<typeof useWorkspace>;
