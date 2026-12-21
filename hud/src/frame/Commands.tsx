import type { RefObject } from "preact";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { read, type Configure, type Frame, type ProductsPage, type Session } from "../api";
import type { Route } from "../router";
import { currentRecordChoices, idChoices, recordChoices, sessionChoices, workspaceChoices, type Target, type Visit } from "./commandChoices";
import { railChoices, reachControl } from "./commandControls";
import { normalize, searchChoices, type Choice } from "./commandSearch";
import "./commands.css";

export function openCommands() {
  window.dispatchEvent(new Event("provost:commands"));
}

interface Props {
  frame: Frame;
  data?: unknown;
  route: Route;
  portfolio?: ProductsPage;
  sessions: Session[];
  choose(row: Session): void;
  navigate(href: string): void;
  actions: Choice[];
  details?: RefObject<HTMLElement | null>;
  reveal?(): void;
}

export function Commands(props: Props) {
  const [open, setOpen] = useState(false);
  const [pending, setPending] = useState<{ from: string; to: string; target: Target } | null>(null);
  const address = props.route.address;
  useEffect(() => {
    const show = () => setOpen(true);
    const key = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.key?.toLowerCase() !== "k") return;
      event.preventDefault();
      event.stopPropagation();
      if (!event.repeat) setOpen(value => !value);
    };
    window.addEventListener("provost:commands", show);
    // Capture before the focused agent terminal can consume Ctrl+K.
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("provost:commands", show);
      window.removeEventListener("keydown", key, true);
    };
  }, []);
  useLayoutEffect(() => setOpen(false), [address]);
  const visit: Visit = useCallback((href, target) => {
    setPending(target ? { from: address, to: href.split("#")[0]!, target } : null);
    props.navigate(href);
  }, [address, props.navigate]);
  useLayoutEffect(() => {
    if (!pending || (address !== pending.to && address === pending.from)) return;
    if (address === pending.to && props.details?.current) reachControl(props.details.current, pending.target);
    setPending(null);
  }, [address, pending]);
  return open ? <Menu {...props} visit={visit} dismiss={() => setOpen(false)} /> : null;
}

/** Read one Product's records per search, on demand. Naming another Product searches
 * its main line. Never offer the previous Product's results while a read is pending. */
function useRecords(product: string | null, line: number | null, visit: Visit) {
  const [found, setFound] = useState<{ product: string; line: number | null; items: ReturnType<typeof recordChoices>; error?: boolean }>();
  const navigate = useRef(visit);
  navigate.current = visit;
  useEffect(() => {
    if (!product || (found?.product === product && found.line === line && !found.error)) return;
    let active = true;
    const timer = window.setTimeout(async () => {
      try {
        const data = await read<Configure>("configure", { product, line });
        if (active) {
          if (data.product.id !== product) throw new Error("Product changed");
          const items = recordChoices(data, line, (...args) => navigate.current(...args));
          setFound({ product, line, items });
        }
      } catch {
        if (active) setFound({ product, line, items: [], error: true });
      }
    }, 100);
    return () => { active = false; window.clearTimeout(timer); };
  }, [product, line]);
  return found?.product === product && found?.line === line ? found : undefined;
}

function keyOf(item: Choice) {
  return item.session ?? item.href ?? [item.title, item.detail].join("\n");
}

function Menu({ frame, data, route, portfolio, sessions, actions, choose, details, reveal, visit, dismiss }:
  Props & { visit: Visit; dismiss(): void }) {
  const modal = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const results = useRef<HTMLDivElement>(null);
  const [text, change] = useState("");
  const [cursor, move] = useState<{ key: string; index: number } | null>(null);
  const query = normalize(text);
  const named = portfolio?.products.find(p => [p.name, p.id].some(name => (" " + query + " ").includes(" " + normalize(name) + " ")));
  const product = query ? named?.id ?? route.product : null;
  const name = named?.name ?? frame.banner?.product.name ?? product ?? "Provost";
  const line = product === route.product ? route.line : null;
  const records = useRecords(product, line, visit);
  const find = useMemo(() => {
    const contextual = new Set(actions.map(action => action.href).filter(Boolean));
    const current = currentRecordChoices(data, route, visit);
    const others = records?.items.filter(item => item.product !== current[0]?.product || item.record !== current[0]?.record);
    const destinations = [...current, ...workspaceChoices(frame, portfolio, route, visit, data), ...(others ?? [])];
    const choices: Choice[] = [
      ...sessionChoices(sessions, portfolio, route.product, choose),
      ...actions,
      ...destinations.filter(item => !item.href || !contextual.has(item.href)),
    ];
    const search = searchChoices([...choices, ...railChoices(details?.current ?? null, choices, visit, reveal)]);
    return (query: string) => {
      const results = search(query);
      const top = results[0];
      // A late record label containing e.g. “acceptance” must not displace
      // the current Outcome's exact alias while the user is pressing Enter.
      if (query && top && "record" in top && !top.local && top.product === route.product && normalize(top.title) !== query) {
        const match = results.find(item => item.local && "record" in item && normalize(item.keywords ?? "").split(" ").includes(query));
        if (match) return [match, ...results.filter(item => item !== match)];
      }
      return results;
    };
  }, [frame, data, route, portfolio, sessions, actions, records, choose, visit, reveal, details]);
  const matches = useMemo(() => {
    const found = find(query);
    if (!/\d/.test(query)) return found;
    const direct = searchChoices(idChoices(query, product, name, line, visit))(query);
    if (!direct.length) return found;
    return [...direct.map(id => found.find(row => row.href === id.href) ?? id),
      ...found.filter(row => !direct.some(id => id.href === row.href))];
  }, [find, query, product, name, line, visit]);
  const visible = query ? matches.slice(0, 80) : matches;
  // Keep the intended choice under Enter while live sessions or record matches arrive.
  const same = cursor && visible[cursor.index];
  const selected = !visible.length ? -1 : !cursor ? 0 : same && keyOf(same) === cursor.key
    ? cursor.index : Math.max(0, visible.findIndex(item => keyOf(item) === cursor.key));
  function select(index: number) {
    const item = visible[index];
    if (item) move({ key: keyOf(item), index });
  }
  const loading = !!product && !records;
  useLayoutEffect(() => {
    const dialog = modal.current!;
    const previous = document.activeElement;
    dialog.showModal();
    input.current?.focus();
    return () => {
      if (dialog.open) {
        dialog.close();
        if (previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true });
      }
    };
  }, []);
  useLayoutEffect(() => {
    if (!results.current) return;
    if (selected <= 0) results.current.scrollTop = 0;
    else results.current.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: "nearest" });
  }, [query, selected]);
  function pick(item: Choice) {
    modal.current?.close();
    dismiss();
    item.run();
  }
  function key(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.isComposing) return;
    if (event.key === "Escape") {
      event.preventDefault();
      dismiss();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (visible.length) select((selected + (event.key === "ArrowDown" ? 1 : -1) + visible.length) % visible.length);
      input.current?.focus();
    } else if (event.key === "Enter" && event.target === input.current) {
      event.preventDefault();
      const item = visible[selected];
      if (item && !event.repeat) pick(item);
    }
  }
  return <dialog id="commands" ref={modal} aria-label="Search Provost" onKeyDown={key}
    onCancel={dismiss} onClick={event => { if (event.target === event.currentTarget) dismiss(); }}>
    <div class="commandQuery">
      <svg class="wsIcon" viewBox="0 0 24 24" aria-hidden="true"><circle cx="10" cy="10" r="7" /><path d="m15 15 6 6" /></svg>
      <input ref={input} type="text" role="combobox" aria-label="Search sessions, pages and actions"
        placeholder={window.innerWidth <= 520 ? "Search Provost…" : "Search sessions, pages and actions…"} autoComplete="off" spellcheck={false}
        aria-expanded="true" aria-autocomplete="list" aria-controls="commandResults"
        aria-activedescendant={selected >= 0 ? "command-" + selected : undefined}
        value={text} onInput={event => { change(event.currentTarget.value); move(null); }} />
      <button type="button" aria-label="Close search" onClick={dismiss}>Esc</button>
    </div>
    <div id="commandResults" ref={results} role="listbox" aria-label="Matches">
      {visible.map((item, index) => <>
        {!query && (index === 0 || (!!item.status !== !!visible[index - 1]?.status)) &&
          <div role="presentation" class="commandGroup">{item.status ? "Open sessions" : "Quick actions"}</div>}
        <div id={"command-" + index} role="option" aria-selected={index === selected}
          onPointerMove={e => { if (e.pointerType === "mouse" && index !== selected) select(index); }}
          onPointerDown={e => { if (e.pointerType === "mouse") e.preventDefault(); }}
          onClick={() => pick(item)}>
          {item.status ? <span aria-hidden="true" class="commandStatus" data-status={item.status} />
            : <svg class="wsIcon" viewBox="0 0 24 24" aria-hidden="true"><path d={item.href ? "M9 6l6 6-6 6" : "M5 19L19 5M7 5h12v12"} /></svg>}
          <span>{item.title}</span><small>{item.detail}</small>
        </div>
      </>)}
      {!visible.length && <p>{loading ? "Searching…" : "No matches"}</p>}
    </div>
    <footer>
      <span role="status">{visible.length < matches.length && visible.length + " of "}{matches.length}
        {matches.length === 1 ? " result" : " results"}{loading ? " · Searching records…" : records?.error && " · Records unavailable"}</span>
      <span>↑ ↓ &nbsp; Move &nbsp;&nbsp; ↵ &nbsp; Select</span>
    </footer>
  </dialog>;
}
