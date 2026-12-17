import { createContext } from "preact";
import { useCallback, useEffect, useRef, useState } from "preact/hooks";
import { change, read, type Made } from "../api";
import type { CollectionState } from "../parts/Collection";
import { hearLive, hearProducts } from "../live";
import { agentRunsHref } from "../router";
import type { Answer, Profile, Scope } from "./HomeConversation";
import "./homeRuns.css";

export interface HomeRun extends Partial<Answer> {
  run: string;
  scope: Scope;
  state: "queued" | "working" | "answered" | "failed";
  text: string;
  file?: string;
  selection?: Profile;
  agent?: string;
  created_ms: number;
  started_ms: number | null;
  ended_ms: number | null;
}

export interface History {
  turns: HomeRun[];
  more: boolean;
}
const number = (turn: HomeRun) => Number(turn.run.slice(4));
export const active = (turn: HomeRun) => turn.state === "queued" || turn.state === "working";
export const runStates = { queued: "Queued", working: "Working", answered: "Answered", failed: "Failed" };
const errorText = (e: unknown) => e instanceof Error ? e.message : String(e);
const page = 30;

/** A receipt, a live read and an older page can arrive in any order. Never rewind a Run. */
function merged(held: HomeRun[], incoming: HomeRun[]) {
  const rows = new Map(held.map(row => [row.run, row]));
  for (const row of incoming) {
    const old = rows.get(row.run);
    if (!old || old.state === "queued" || (old.state === "working" && row.state !== "queued")) rows.set(row.run, row);
    else if (row.created_product && !old.created_product) rows.set(row.run, { ...old, created_product: row.created_product });
  }
  return [...rows.values()].sort((a, b) => number(a) - number(b));
}

type CreationState = { busy?: true; product?: Made["product"]; error?: string };

/** Chat and the Run page can both show the same older creation request. */
function useCreations() {
  const [results, setResults] = useState<Record<string, CreationState>>({});
  const pending = useRef(new Set<string>());
  function created(id: string, product: Made["product"]) {
    setResults(old => ({ ...old, [id]: { product } }));
  }
  async function createPaused(id: string, words: string) {
    if (pending.current.has(id) || results[id]?.product) return;
    pending.current.add(id);
    setResults(old => ({ ...old, [id]: { busy: true } }));
    try {
      // The kernel can recover a saved Run's receipt after a lost reply or a refresh.
      const key = id.startsWith("RUN-") ? "home-create-" + id : id;
      const answer = await change<Made>("make", { kind: "product", words, paused: true }, key);
      created(id, answer.product);
    } catch (error) {
      setResults(old => ({ ...old, [id]: { error: errorText(error) } }));
    } finally {
      pending.current.delete(id);
    }
  }
  return { results, created, createPaused };
}

/** The kernel owns the queue and the context, even when no browser is open. */
export function useHomeRuns(scope: Scope | null, session?: string) {
  const creations = useCreations();
  const [data, setData] = useState<(History & { scope: Scope }) | null>(null);
  const tables = useRef<Record<Scope, CollectionState>>({ products: {}, profiles: {} });
  const [failure, setFailure] = useState("");
  const [earlier, setEarlier] = useState(false);
  const shown = data?.scope === scope ? data : null;
  const turns = shown?.turns ?? [];
  const waiting = turns.find(active);
  const pending = !!waiting;
  const current = useRef({ scope, through: waiting ?? turns.at(-1) });
  current.current = { scope, through: waiting ?? turns.at(-1) };
  const generation = useRef(0);
  const refresh = useCallback(async (before?: number) => {
    if (!scope) return;
    const through = before ? undefined : current.current.through;
    const stamp = before ? null : ++generation.current;
    const stale = () => scope !== current.current.scope || (stamp !== null && stamp !== generation.current);
    if (before) setEarlier(true);
    try {
      // A busy queue or a long disconnect can span more than one page.
      // Catch up through the earliest pending Run, without losing older messages.
      let result = await read<History>("conversation", { home: scope, before, limit: page, session });
      while (!stale() && through && result.more && result.turns[0] && number(result.turns[0]) > number(through)) {
        const cursor = number(result.turns[0]);
        const earlier = await read<History>("conversation", { home: scope, before: cursor, limit: page, session });
        if (!earlier.turns[0] || number(earlier.turns[0]) >= cursor) break;
        result = { turns: [...earlier.turns, ...result.turns], more: earlier.more };
      }
      if (stale()) return;
      setFailure("");
      setData(old => {
        if (old?.scope !== scope) return { scope, ...result };
        const rows = merged(old.turns, result.turns);
        const more = before || !old.turns.length || rows[0]?.run === result.turns[0]?.run ? result.more : old.more;
        return { scope, turns: rows, more };
      });
    } catch (error) {
      if (!stale()) setFailure(errorText(error));
    } finally {
      if (before) setEarlier(false);
    }
  }, [scope, session]);

  useEffect(() => {
    setFailure("");
    if (!scope) return;
    void refresh();
    const changed = hearProducts(() => void refresh());
    let disconnected = false;
    const live = hearLive(on => {
      if (on && disconnected) void refresh();
      disconnected = !on;
    });
    return () => { generation.current++; changed(); live(); };
  }, [scope, refresh]);
  useEffect(() => {
    if (!scope || (!pending && !failure)) return;
    // A dropped stream or a missed notification must not leave a turn looking busy.
    const timer = setInterval(() => { if (!document.hidden) void refresh(); }, 5000);
    return () => clearInterval(timer);
  }, [scope, pending, failure, refresh]);

  // A lost acknowledgement can be retried without paying for a second turn.
  const retries = useRef<Partial<Record<Scope, { body: string; key: string }>>>({});
  async function send(text: string, profile: Profile | null, file: { name: string; text: string } | null) {
    if (!scope) return;
    const body = { text, home: { scope, queue: true, profile: profile ?? undefined }, file_name: file?.name, file_text: file?.text };
    const encoded = JSON.stringify(body);
    const retry = retries.current[scope];
    const key = retry?.body === encoded ? retry.key : crypto.randomUUID();
    retries.current[scope] = { body: encoded, key };
    const { turn } = await change<{ turn: HomeRun }>("say", body, key);
    delete retries.current[scope];
    if (scope !== current.current.scope) return;
    setData(old => old?.scope === scope ? { ...old, turns: merged(old.turns, [turn]) } : { scope, turns: [turn], more: false });
    void refresh();
  }

  const older = shown?.more && turns[0] ?
    <button type="button" class="go" disabled={earlier} onClick={() => void refresh(number(turns[0]!))}>Earlier</button> : null;
  const error = failure && <p role="alert" class="err">{failure} <button class="go" onClick={() => void refresh()}>Retry</button></p>;
  return { turns, pending, send, older, error, creations, table: scope ? tables.current[scope] : undefined, loading: !shown && !failure };
}

/** The page and the sidebar share a single live queue, including earlier pages. */
export const HomeRuns = createContext<ReturnType<typeof useHomeRuns> | null>(null);

export function RunStatus({ turn }: { turn: HomeRun }) {
  return <><a href={agentRunsHref(turn.scope, turn.run)}>{turn.run}</a> · {runStates[turn.state]}</>;
}
