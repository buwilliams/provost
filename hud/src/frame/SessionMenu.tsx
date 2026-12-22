import type { ComponentChildren } from "preact";
import { useRef, useState } from "preact/hooks";
import type { Session } from "../api";
import { agentRunsHref, productTab, withLine, withSession } from "../router";

export function conversationName(s: Session): string {
  if (s.kind !== "agent") return s.title;
  if (s.conversation_title) return s.conversation_title;
  if (!s.run && (s.detail || !s.live)) return s.title;
  if (!s.run) return s.unused ? "New conversation" : "Unsent draft";
  return s.view_run ? "About " + s.view_run : "Conversation";
}

export function runsHref(s: Session) {
  const list = s.product
    ? productTab(withLine("/p/" + encodeURIComponent(s.product), { v: s.line }), "runs")
    : agentRunsHref("products");
  return withSession(list, s.id);
}

export function sessionLocation(s: Session, products?: ReadonlyMap<string, string>) {
  const product = s.product ? products?.get(s.product) ?? s.product : s.kind === "sources" ? "Uploads" : "Provost";
  return [product,
    s.line && "Line " + s.line, s.thing ?? s.features?.[0], s.view, s.view_run && "About " + s.view_run]
    .filter(Boolean).join(" · ");
}

// A completed turn is ready for input. Only Needs you can say an answer is owed.
export function ready(s: Session) {
  return s.live && !s.unused && s.kind === "agent" && s.state === "idle" && !!s.run;
}

export function sessionState(s: Session) {
  if (ready(s)) return "Ready";
  if (s.state === "running") return "Working";
  return s.unused ? "New" : s.state[0]!.toUpperCase() + s.state.slice(1);
}

export function sessionDescription(s: Session) {
  return [conversationName(s), sessionLocation(s), s.run, s.state, s.detail].filter(Boolean).join(" · ");
}

/** Search across Products by default. Moving focus never attaches a terminal. */
export function SessionMenu({ rows, product, products, active, detached, busy, choose, detach, children, onNavigate }: {
  rows: Session[];
  product?: string;
  products: ReadonlyMap<string, string>;
  active?: Session;
  busy: boolean;
  choose(s: Session): void;
  detach(s: Session): void;
  children: ComponentChildren;
  onNavigate(event: MouseEvent): void;
  detached: string[];
}) {
  const [all, setAll] = useState(true);
  const [filter, setFilter] = useState("");
  const menu = useRef<HTMLDivElement>(null);
  function move(event: KeyboardEvent) {
    if (event.key === "Enter" && event.target instanceof HTMLInputElement && event.target.type === "search") {
      event.preventDefault();
      menu.current?.querySelector<HTMLButtonElement>(".sessionChoice button")?.click();
      return;
    }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const links = [...menu.current!.querySelectorAll<HTMLElement>("button:not(:disabled):not(.detach),a:not(.conversationRuns),input")];
    const index = links.findIndex(el => el === document.activeElement);
    const next = event.key === "ArrowDown" ? index + 1 : index <= 0 ? links.length - 1 : index - 1;
    if (links.length) links[next % links.length]?.focus();
  }
  // Only disambiguate repeated openings. A later Run never renames the conversation.
  const names = new Map<string, number>();
  const query = filter.toLowerCase().trim();
  const local = product ? rows.filter(s => s.product === product) : rows;
  const results = (all ? rows : local).map((s, i) => {
    const name = conversationName(s);
    const where = sessionLocation(s, products);
    const label = name + " · " + where;
    names.set(label, (names.get(label) ?? 0) + 1);
    const hidden = detached.includes(s.id);
    const status = !s.live ? "saved" : hidden ? "detached" : ready(s) ? "ready" : s.state;
    const role = s.kind === "work" ? "Worker" : s.kind === "sources" ? "Organizing Sources" : "";
    return { s, i, name, where, label, hidden, status, role };
  }).filter(({ s, label, status, role }) =>
    [label, s.product, s.title, role, status, s.run, ...(s.runs ?? []), ...(s.features ?? [])].join(" ").toLowerCase().includes(query));
  const searchable = rows.length > 0 || !!query;
  return <div class="agentMenu sessionList" id="agentMenu" ref={menu} onKeyDown={move}>
      {!query && <h2>Sessions</h2>}
      {searchable && <input type="search" aria-label="Search sessions" placeholder="Find a session, Product, record or Run"
        value={filter} onInput={event => setFilter(event.currentTarget.value)} />}
      {local.length < rows.length && <label class="sessionScope">
        <input type="checkbox" checked={all} onChange={e=>setAll(e.currentTarget.checked)} />
        All Products
      </label>}
      {!query && children}
      {searchable && <section aria-label="Session history">
        {!results.length && <p role="status">No matching sessions</p>}
        {results.map(({ s, i, name, where, label, hidden, status, role }) => {
          const first = s.runs?.[0] ?? s.run;
          const distinction = names.get(label)! > 1 ? (first ?? "Draft " + (i + 1)) : null;
          return <div class="sessionChoice" key={s.id}>
            <button type="button" onClick={() => choose(s)} title={sessionDescription(s)} disabled={busy}
              aria-current={s.id === active?.id ? "true" : undefined}>
              <span class="sessionDot" data-state={ready(s) ? "ready" : s.state} />
              <span><span class="conversationName">{name}</span>
                <small>{[where, role, distinction, status].filter(Boolean).join(" · ")}</small>
              </span>
            </button>
            {s.kind === "agent" && first && <a class="conversationRuns" href={runsHref(s)} onClick={onNavigate}
              aria-label={"View Runs for " + name}>View Runs</a>}
            {s.live && !hidden && <button type="button" class="detach" title="Detach without stopping work"
              aria-label={"Detach " + name} disabled={busy} onClick={() => detach(s)}>×</button>}
          </div>;
        })}
      </section>}
  </div>;
}
