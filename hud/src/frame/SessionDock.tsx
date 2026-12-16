import { createContext, type ComponentChildren } from "preact";
import { useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { change, read, type Frame, type Session } from "../api";
import { agentRunsHref, go, pageUnder, withLine, type Route } from "../router";
import { AgentTerminal } from "../terminal/AgentTerminal";
import { hearProducts, hearRuns } from "../live";
import { useOpenRow } from "./about";
import { thingHref } from "./crumbs";
import { DeliveryContext } from "./Drafts";
import { SessionTabs, sessionDescription } from "./SessionTabs";
import { sourceAddress } from "./Talk";
import { TELL, type Edge } from "./TalkEdge";
import type { AgentNavigation } from "./TopBar";
import "./sessions.css";

function productHref(session: Session): string {
  return withLine("/p/" + encodeURIComponent(session.product!), { v: session.line });
}

export function runHref(session: Session, run: string): string {
  return session.product ? pageUnder(productHref(session), "run/" + encodeURIComponent(run)) : agentRunsHref("products", run);
}

/** Session, record and Run ids are different namespaces. Unqualified FEA-1 or RUN-1
 * can name different work in every Product, including other Variations. */
export function sessionHref(session: Session): string {
  if (session.kind === "sources") return "/uploads";
  if (session.view_run) return runHref(session, session.view_run);
  if (!session.product) return "/";
  const base = productHref(session);
  const record = session.thing ?? session.features?.[0];
  return (record && thingHref(base, record)) ||
    (session.kind === "work" && session.run ? runHref(session, session.run) : base);
}

type Scope = { product?: string; line?: number; thing?: string; run?: string; view_run?: string };
function hasRun(session: Session, run: string) {
  return session.run === run || !!session.runs?.includes(run);
}

export function belongs(session: Session, scope: Scope): boolean {
  if ((session.product ?? undefined) !== scope.product) return false;
  if (scope.product && session.line && scope.line && session.line !== scope.line) return false;
  if (scope.run) return hasRun(session, scope.run);
  if (!scope.view_run && session.kind === "work" && scope.thing && session.features?.includes(scope.thing)) return true;
  return (session.thing ?? undefined) === scope.thing && (session.view_run ?? undefined) === scope.view_run;
}

const Enter = createContext<{ sessions: Session[]; open(run: string): void } | null>(null);

/** A Run opens its own session. Never create a fresh conversation from an old Run. */
export function EnterSession({ run, product }: { run: string; product?: string }) {
  const api = useContext(Enter);
  if (!api) return null;
  const row = api.sessions.find(s => belongs(s, { product, run }));
  if (!row || (!row.live && row.kind !== "agent")) return null;
  return <button class="btn" type="button" onClick={() => api.open(run)}>
    {!row.live && row.kind === "agent" ? "Resume session" : "Enter session"}
  </button>;
}

function useSessions() {
  const [list, setList] = useState<Session[]>([]);
  const [warning, setWarning] = useState("");
  const version = useRef(0);
  const refresh = useCallback(async () => {
    const ticket = ++version.current;
    try {
      const { sessions } = await read<{ sessions: Session[] }>("sessions");
      if (version.current !== ticket) return;
      // A new message may change the order of recent sessions on the server.
      // Keep the session list still while someone is choosing.
      setList(old => {
        const remaining = new Map(sessions.map(s => [s.id, s]));
        const ordered: Session[] = [];
        for (const s of old) {
          const current = remaining.get(s.id);
          if (current) ordered.push(current);
          remaining.delete(s.id);
        }
        return [...ordered, ...remaining.values()];
      });
      setWarning("");
    } catch (error) {
      if (version.current === ticket) setWarning(String(error));
    }
  }, []);
  useEffect(() => {
    const poll = () => { if (document.visibilityState !== "hidden") void refresh(); };
    poll();
    // Update the Run link as soon as the agent starts work. A periodic read
    // catches process-only changes such as an idle terminal closing.
    let scheduled: number | undefined;
    const soon = () => {
      if (scheduled === undefined) scheduled = window.setTimeout(() => {
        scheduled = undefined;
        poll();
      }, 150);
    };
    const products = hearProducts(soon);
    const runs = hearRuns(event => { if (event.moved) soon(); });
    const timer = window.setInterval(poll, 5000);
    document.addEventListener("visibilitychange", poll);
    window.addEventListener("online", poll);
    return () => {
      version.current++;
      products();
      runs();
      window.clearTimeout(scheduled);
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", poll);
      window.removeEventListener("online", poll);
    };
  }, [refresh]);
  const receive = (session: Session) => {
    version.current++;
    setList(rows => [...rows.filter(row => row.id !== session.id), session]);
  };
  return { list, refresh, receive, warning };
}

function SessionList({ label, rows, selected, busy, choose, detach }: {
  label: string; rows: Session[]; selected?: string; busy: boolean;
  choose(row: Session): void; detach?(row: Session): void;
}) {
  if (!rows.length) return null;
  return <section class="sessionList" aria-label={label}>
    <h3>{label}</h3>
    <section class="nearby">
      {rows.map(s => {
        const detail = [s.product ?? (s.kind === "sources" ? "Uploads" : "Products"), s.thing, s.run ?? s.view_run, s.state].filter(Boolean).join(" · ");
        return <section class="sessionChoice" key={s.id}>
          <button type="button" onClick={() => choose(s)} title={sessionDescription(s)} disabled={busy}
            aria-current={s.id === selected ? "true" : undefined}>
            <span class="sessionDot" data-state={s.state} />
            <span>{s.title}<small>{detail}</small></span>
          </button>
          {detach && <button type="button" class="detach" title="Detach without stopping work"
            aria-label={"Detach " + s.title} onClick={() => detach(s)}>×</button>}
        </section>;
      })}
    </section>
  </section>;
}

/** The dock is the viewer. Opening an agent or resuming a saved conversation is
 * always a user action. Navigation can follow an existing live terminal. */
export function SessionDock({ frame, route, edge, children, requests }: {
  frame: Frame;
  route: Route;
  edge: Edge;
  children(edge: Edge, agent: AgentNavigation): ComponentChildren;
  requests(edge: Edge): ComponentChildren;
}) {
  const { list, refresh, receive, warning } = useSessions();
  const row = useOpenRow();
  const delivery = useContext(DeliveryContext)?.focus;
  const product = frame.banner?.product;
  const profiles = route.name === "agents" || route.name === "profile-runs";
  const source = route.name === "products" && !!new URLSearchParams(route.address.split("?")[1]).get("sources");
  const pageRun = route.name === "run" || route.name === "agent-runs" ? route.thing ?? undefined : undefined;
  const record = route.name === "configure" ? row?.id : route.thing;
  const thing = record && /^(OUT|FEA|TSK|REL)-\d+$/.test(record) ? record : undefined;
  const scope: Scope = product ? { product: product.id, line: route.line ?? frame.line, thing } : {};
  const launch = { ...scope, view_run: pageRun };
  const intake = !frame.banner?.record.read_only && sourceAddress(route, product, thing);
  const [selected, select] = useState<string>();
  const [visiblePage, setVisiblePage] = useState(document.visibilityState !== "hidden");
  useEffect(() => {
    // Browsers limit simultaneous streams per origin. Keep one terminal
    // stream open only in the visible tab, as with the HUD's own live feed.
    const visible = () => setVisiblePage(document.visibilityState !== "hidden");
    document.addEventListener("visibilitychange", visible);
    return () => document.removeEventListener("visibilitychange", visible);
  }, []);
  const [detached, hide] = useState<string[]>([]);
  const [pinned, pin] = useState<string[]>([]);
  // An existing worker should never cover a record just because it is live.
  // Only a deliberate entry or a switch of session opens the Agent view.
  const [view, setView] = useState<string>();
  const [showRequests, show] = useState(false);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const [focus, setFocus] = useState(0);
  const flight = useRef<"opening" | "hidden" | null>(null);
  const offsets = useRef(new Map<string, number>());
  const matches = (s: Session) => s.kind === "sources" ? route.name === "uploads"
    : belongs(s, launch) || (!!pageRun && belongs(s, { ...scope, run: pageRun }));
  const visible = list.filter(s => !detached.includes(s.id) && (s.live || pinned.includes(s.id)));
  const scoped = visible.filter(matches);
  const active = scoped.find(s => s.id === selected) ?? scoped.find(s => s.live);
  const primary = visible.find(s => s.kind === "agent" && belongs(s, launch));
  const other = list.filter(s => !visible.includes(s) && (s.live || s.kind === "agent"));
  const form = source ? "Add Sources" : showRequests ? "Requests" : undefined;
  const open = source || (view === route.address && !!(form || active || problem || busy));

  function leaveTerminal() {
    if (flight.current) flight.current = "hidden";
    setProblem("");
  }
  function revealPage() {
    leaveTerminal();
    setView(undefined);
    show(false);
  }
  function choose(s: Session, navigate = true) {
    select(s.id);
    hide(ids => ids.filter(id => id !== s.id));
    pin(ids => ids.includes(s.id) ? ids : [...ids, s.id]);
    setFocus(n => n + 1);
    const target = navigate && !matches(s) ? sessionHref(s) : source ? "/" : route.address;
    setView(target);
    if (target !== route.address) go(target);
  }
  function detach(s: Session) {
    hide(ids => [...ids, s.id]);
    pin(ids => ids.filter(id => id !== s.id));
    if (s.id !== active?.id) return;
    select(undefined);
    if (open && !form) {
      const i = visible.indexOf(s);
      const next = visible[i + 1] ?? visible[i - 1];
      if (next) choose(next);
      else revealPage();
    }
  }
  async function attach(s?: Session, request: { run?: string; fresh?: boolean } = {}) {
    if (flight.current) return;
    show(false);
    setProblem("");
    setView(route.address);
    if (s?.live) {
      choose(s);
      return;
    }
    if (s && s.kind !== "agent") {
      setProblem(s.detail || "This session has ended. Its Run is still available.");
      return;
    }
    setBusy(true);
    flight.current = "opening";
    try {
      const target = s ? { session: s.id } : request.run ? { ...scope, run: request.run } : { ...launch, ...request };
      const result = await change<Session>("session/open", { ...target, cols: 100, rows: 20 });
      receive(result);
      // A delayed launch must never redirect someone who has already moved on.
      if (flight.current === "opening") choose(result, !request.run);
    } catch (error) {
      if (flight.current === "opening") setProblem(error instanceof Error ? error.message : String(error));
    } finally {
      flight.current = null;
      setBusy(false);
    }
  }
  function enter(run: string) {
    void attach(list.find(s => belongs(s, { ...scope, run })), { run });
  }
  function openRequests() {
    leaveTerminal();
    show(true);
    setView(route.address);
  }
  function toggle(folded: boolean) {
    if (folded) {
      revealPage();
      if (source) go("/");
    } else if (!source) {
      void attach(active ?? primary);
    }
  }
  useEffect(() => {
    const tell = () => {
      if (profiles || delivery || route.name === "need") openRequests();
      else void attach(primary);
    };
    window.addEventListener(TELL, tell);
    return () => window.removeEventListener(TELL, tell);
  });
  useLayoutEffect(() => {
    leaveTerminal();
    show(false);
    setView(address => address === route.address ? address : undefined);
  }, [route.address]);
  const create = () => void attach(undefined, { fresh: true });
  const navigation: AgentNavigation = {
    run: active?.run && !form && <a href={runHref(active, active.run)} class="sessionRun"
      title={sessionDescription(active)} onClick={revealPage}>
      {active.run}<span role="img" aria-label={active.state} class="sessionDot" data-state={active.state} />
    </a>,
    menu: <>
      {warning && <button type="button" onClick={refresh}>Sessions unavailable. Retry</button>}
      <button type="button" disabled={busy} onClick={create}>New session here</button>
      {!source && <button type="button" aria-pressed={showRequests && open} onClick={openRequests}>Requests</button>}
      {intake && !source && <a href={intake} onClick={() => { if (product) revealPage(); }}>Add Sources</a>}
      <SessionList label="Sessions" rows={visible} selected={form ? undefined : active?.id}
        busy={busy} choose={attach} detach={detach} />
      {active?.runs && active.runs.length > 1 && !form &&
        <section class="sessionList" aria-label="Runs in this session">
          <h3>Runs in this session</h3>
          <section class="nearby">
            {active.runs.slice().reverse().map(id => <a key={id} href={runHref(active, id)} onClick={revealPage}>{id}</a>)}
          </section>
        </section>}
      <SessionList label="Other sessions" rows={other} busy={busy} choose={attach} />
    </>,
    revealPage,
  };

  return <Enter.Provider value={{ sessions: list, open: enter }}>
    {children({ ...edge, folded: !open, fold: toggle }, navigation)}
    <section id="sessionDock" aria-label="Provost Agent" class={open ? "full" : "compact"}>
      {open && <SessionTabs rows={visible} selected={active?.id} form={form}
        busy={busy} choose={attach} detach={detach} create={create} />}
      <div id="sessionPanel" role="tabpanel" aria-labelledby={form ? "tab-form" : active && "tab-" + active.id}>
        {warning && <p class="sessionMessage" role="alert">Sessions unavailable. {warning} <button class="go" onClick={refresh}>Retry</button></p>}
        {open && (busy || problem) && <p class="sessionMessage" role={problem ? "alert" : "status"}>{problem || "Opening session…"}</p>}
        {open && visiblePage && !form && !problem && !busy && active && (active.live
          ? <AgentTerminal key={active.id} id={active.id} positions={offsets.current} refresh={refresh} focus={active.id === selected ? focus : 0} />
          : <p class="sessionMessage" role="status">{active.detail || "Session closed."}{" "}
            {active.kind === "agent" && <button class="go" onClick={() => void attach(active)}>Resume session</button>}</p>)}
        {requests({ ...edge, folded: !open || !form, fold: toggle })}
      </div>
    </section>
  </Enter.Provider>;
}
