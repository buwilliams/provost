import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import type { FeedbackPolicy, Pointed, WindowSession } from "../api";
import { FEEDBACK_KEY, type Door } from "./door";
import { sourceHref } from "../parts/sourceData";
import { productTab, withLine } from "../router";

const notice = {
  collect: "Save only",
  analyze: "AI review · uses credits",
  build: "Auto-build · uses credits",
};

interface Progress {
  state: string;
  message: string;
  plan?: string;
  name?: string;
  href?: string;
}

interface Note {
  mode?: FeedbackPolicy; // Only for unsent notes from older frames.
  progress?: Progress;
  tried?: boolean;
  reconnecting?: boolean;
  note: string;
  text: string;
  context: {
    page: string;
    title: string;
    features: string;
    build?: string;
    observed: string;
    label?: string;
    mark?: string;
    path?: string;
  };
  saved?: { id: string; number: number; job?: string };
  error?: string;
}

interface Walk {
  walk: string;
  notes: Note[];
  draft: string;
}

function fresh(): Walk {
  return { walk: crypto.randomUUID(), notes: [], draft: "" };
}

function identity({ product, line, dev_origin, expires_ms }: WindowSession) {
  return JSON.stringify([product, line, dev_origin, expires_ms]);
}

function resume(session: WindowSession): Walk {
  try {
    const kept = JSON.parse(sessionStorage.getItem(FEEDBACK_KEY) ?? "null");
    if (kept?.session === identity(session)) {
      const walk: Walk = kept.value;
      // Never offer a reload on the strength of a cached DEV observation.
      return { ...walk, notes: walk.notes.map(n => n.progress?.state === "on_dev" && !n.tried
        ? { ...n, progress: { state: "checking", message: "" } } : n) };
    }
  } catch { /* A blocked frame can still save notes on this page. */ }
  return fresh();
}

// Save in order, independently of the composer. Replaying an interrupted POST
// on a new document uses the same observation UUID, even if the reply was lost.
export function useFeedback(session: WindowSession, door: Door) {
  const [policy, setPolicy] = useState<FeedbackPolicy>();
  useEffect(() => {
    let live = true;
    function read() {
      if (document.hidden) return;
      void door.read<{ feedback: FeedbackPolicy }>("window/progress", { product: session.product, line: session.line })
        .then(result => { if (live) setPolicy(result.feedback); }, () => { if (live) setPolicy(undefined); });
    }
    read();
    document.addEventListener("visibilitychange", read);
    return () => { live = false; document.removeEventListener("visibilitychange", read); };
  }, [session, door]);
  const [walk, set] = useState(() => resume(session));
  const [temporary, warn] = useState(false);
  const current = useRef(walk);
  function update(value: Walk) {
    current.current = value;
    set(value);
    try {
      sessionStorage.setItem(FEEDBACK_KEY, JSON.stringify({ session: identity(session), value }));
      warn(false);
    } catch { warn(true); }
  }
  const pending = walk.notes.find(n => !n.saved);
  useEffect(() => {
    if (!pending || pending.error) return;
    let live = true;
    function finish(result: Partial<Note>) {
      if (live) update({ ...current.current, notes: current.current.notes.map(n => n === pending ? { ...n, ...result } : n) });
    }
    const { note, text, context } = pending;
    void door.change<NonNullable<Note["saved"]>>("window/feedback", {
      product: session.product, line: session.line, walk: walk.walk, note, text, context, ...(pending.mode ? { mode: pending.mode } : {}),
    }).then(saved => finish({ saved }), e => finish({ error: e instanceof Error ? e.message : "Could not save." }));
    return () => { live = false; };
  }, [pending, door, session, walk.walk]);
  // Bound concurrent reads even during a long demo. Poll independently of
  // typing, folding and switching to Agent. A lost read never resends a note.
  const followed = useRef(new Set<string>());
  const [refresh, check] = useState(0);
  useEffect(() => {
    function back() {
      if (!document.hidden && followed.current.size) check(n => n + 1);
    }
    document.addEventListener("visibilitychange", back);
    return () => document.removeEventListener("visibilitychange", back);
  }, []);
  const jobs = walk.notes.filter(n => n.saved?.job).length;
  useEffect(() => {
    if (!jobs) return;
    let live = true, cursor = 0;
    let timer: ReturnType<typeof setTimeout>;
    async function poll() {
      const active = current.current.notes.filter((n, i, notes) => n.saved?.job && n.saved.job !== notes[i+1]?.saved?.job && !n.tried &&
        (followed.current.has(n.note) || !["complete", "dismissed", "stopped", "failed", "ready"].includes(n.progress?.state ?? "")));
      if (!active.length) return;
      const batch = Array.from({ length: Math.min(4, active.length) }, () => active[cursor++ % active.length]!);
      await Promise.all(batch.map(async n => {
        try {
          const progress = await door.read<Progress>("window/progress", {
            product: session.product, line: session.line, walk: walk.walk, note: n.note,
          });
          if (!live) return;
          followed.current.delete(n.note);
          if (n.reconnecting || JSON.stringify(n.progress) !== JSON.stringify(progress)) {
            update({ ...current.current, notes: current.current.notes.map(row => row === n ? { ...row, progress, reconnecting: false } : row) });
          }
        } catch {
          if (live && !n.reconnecting) {
            update({ ...current.current, notes: current.current.notes.map(row => row === n ? { ...row, reconnecting: true } : row) });
          }
        }
      }));
      if (live) timer = setTimeout(poll, 5000);
    }
    void poll();
    return () => { live = false; clearTimeout(timer); };
  }, [jobs, door, session, walk.walk, refresh]);
  return {
    ...walk, pending, temporary, policy,
    follow: (n: Note) => followed.current.add(n.note),
    tried: (note: Note) => update({ ...current.current, notes: current.current.notes.map(n => n === note ? { ...n, tried: true } : n) }),
    draftText: (draft: string) => update({ ...current.current, draft }),
    add: (text: string, context: Note["context"]) => update({ ...current.current, draft: "", notes: [...current.current.notes, { note: crypto.randomUUID(), text, context }] }),
    retry: () => update({ ...current.current, notes: current.current.notes.map(n => n === pending ? { ...n, error: undefined } : n) }),
    start: () => { followed.current.clear(); update(fresh()); },
  };
}

interface Props {
  book: ReturnType<typeof useFeedback>;
  session: WindowSession;
  screen: { screen: string; title: string; features: string[] } | null;
  pointed: Pointed | null;
  pointing: boolean;
  build?: string;
  point(on: boolean): void;
  clear(): void;
  reload(): void;
  move(): void;
  left: boolean;
  discuss(text: string): void;
}

export function Feedback({ book, screen, session, pointed, pointing, build, point, clear, move, left, reload, discuss }: Props) {
  const [history, show] = useState(false);
  const input = useRef<HTMLTextAreaElement>(null);
  const { notes, pending, draft } = book;
  const count = notes.length;
  const path = (pointed?.screen ?? screen?.screen ?? "/").split(/[?#]/)[0];
  const page = path?.startsWith("/") && !path.startsWith("//") ? path : "/";
  const label = pointed?.label || pointed?.text || pointed?.path || pointed?.mark || undefined;
  const product = productTab(withLine("/p/" + encodeURIComponent(session.product), { v: session.line }), "sources");
  const [details, inspect] = useState(false);
  useLayoutEffect(() => {
    if (pointed) input.current?.focus();
  }, [pointed]);
  function submit(text: string) {
    if (!text.trim() || !screen) return;
    book.add(text, {
      page, title: screen.title, features: screen.features.join(", "), build,
      label, path: pointed?.path ?? undefined, mark: pointed?.mark ?? undefined, observed: new Date().toISOString(),
    });
    inspect(false);
    if (pointing) point(false);
    clear();
    input.current?.focus();
  }
  function review() {
    const ids = [...new Set(notes.map(n => n.saved?.id).filter(Boolean))];
    discuss("Review my DEV walkthrough in Sources (" + ids.join(", ") + "). Read the notes in order, including corrections. Answer questions and propose any changes to Outcomes, Features or Tasks. Cite the notes and wait for my decision before changing anything.");
  }
  function status(n: Note) {
    if (!n.saved?.job) return null;
    const job = n.saved.job;
    const first = notes.find(row => row.saved?.job === job)?.saved?.number;
    const label = first && first < n.saved.number ? "Notes " + first + "–" + n.saved.number : "Note " + n.saved.number;
    if (n.reconnecting) return <div class="fb-progress">{label} · Saved · Reconnecting…</div>;
    const p = n.progress;
    const labels: Record<string,string> = {
      checking: "Checking DEV…", queued: "Gathering notes…", reading: "Reading…", organizing: "Analyzing…", ready: "Proposal ready",
      failed: "Analysis stopped", dismissed: "Dismissed", complete: "Analyzed", building: "Work queued or underway",
      stopped: "Work set aside", paused: "Work paused", waiting_dev: "Done · awaiting DEV confirmation", on_dev: "Ready on DEV",
    };
    return <div class="fb-progress">
      <span>{label} · {labels[p?.state ?? "queued"]} </span>
      {p?.href && <a href={p.href}>{p.name} ↗</a>}
      {p?.state === "on_dev" && !n.tried && <button disabled={!!pending || book.temporary} title="Reload this page to try the change"
        onClick={() => { book.tried(n); reload(); }}>Try it ↻</button>}
      {p?.state === "ready" && p.plan && <a onClick={() => book.follow(n)} href={sourceHref(product, p.plan)}>Review ↗</a>}
      {p?.state === "failed" && <a onClick={() => book.follow(n)} href="/uploads">Open Uploads ↗</a>}
      {p?.message && ["complete", "ready", "failed"].includes(p.state) && <p>{p.message}</p>}
    </div>;
  }
  const latest = notes.at(-1);
  const ready = notes.find((n,i) => n.progress?.state === "on_dev" && !n.tried && n.saved?.job !== notes[i+1]?.saved?.job);
  const featured = ready ?? (latest?.saved?.job && !latest.tried ? latest : undefined);
  return (
    <section class="feedback" aria-label="Walkthrough">
      <div class="fb-line">
        <button class="fb-count" aria-expanded={history} onClick={() => { inspect(false); show(!history); }}>
          {count} {count === 1 ? "note" : "notes"} {history ? "▴" : "▾"}
        </button>
        <a class="fb-policy" title="Feedback settings for this Product" href={withLine("/p/" + encodeURIComponent(session.product) + "/configure?tab=stands#feedback", { v: session.line })}>{book.policy ? notice[book.policy] : "Feedback settings"} ↗</a>
        <span role="status">{pending ? pending.error ? "Unsaved" : "Saving…" : count ? "✓ Saved to Sources" : "Saves to Sources"}</span>
      </div>
      {!history && featured && <div aria-live="polite">{status(featured)}</div>}
      {history && <div class="fb-history">
        {count === 0 && <p>Use the page as usual. Point to add an element, or leave a note about the whole page.</p>}
        {count > 0 && <div class="fb-line">
          <a href={sourceHref(product, notes.at(-1)?.saved?.id ?? "")}>Open Sources ↗</a>
          <button disabled={!!pending} onClick={review} title="Prepare a request in Agent mode">Review with Agent</button>
          <button disabled={!!pending || !!draft} onClick={() => { book.start(); show(false); clear(); }}>New walkthrough</button>
        </div>}
        {notes.slice().reverse().map((n, i, entries) => <article key={n.note}>
          <small>{n.saved ? <a href={sourceHref(product, n.saved.id, "Note " + n.saved.number)}>Note {n.saved.number} ↗</a> : n.error ? "Unsaved" : "Queued"} · {n.context.label || n.context.title || n.context.page}</small>
          <p>{n.text}</p>
          {entries[i-1]?.saved?.job !== n.saved?.job && status(n)}
          <button onClick={() => discuss(["Let’s discuss this feedback.", n.saved && n.saved.id + " · Note " + n.saved.number, n.context.page, n.context.label, n.text].filter(Boolean).join("\n"))}>Discuss with Agent →</button>
        </article>)}
      </div>}
      {pending?.error && <div role="alert">{pending.error} <button onClick={book.retry}>Retry</button></div>}
      {book.temporary && <p role="alert">Tab storage unavailable. Wait for saves before leaving this page.</p>}
      <div class="fb-target">
        <button aria-pressed={pointing} onClick={() => point(!pointing)}>
          <svg width="15" height="15" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><circle cx="10" cy="10" r="6"/><path d="M10 0v6m0 8v6M0 10h6m8 0h6"/></svg>
          {pointing ? "Cancel" : "Point"}
        </button>
        <button class="fb-subject" aria-expanded={details} title="Show page details saved with this note"
          onClick={() => { show(false); inspect(!details); }}>
          <span>{pointing ? "Select an element on the page" : label || screen?.title || page}</span> {details ? "▴" : "▾"}
        </button>
        {pointed && <button aria-label="Remove selection" onClick={clear}>×</button>}
        <button class="fb-move" onClick={move} title={left ? "Move to the right" : "Move to the left"} aria-label={left ? "Move to the right" : "Move to the left"}>
          <svg width="16" height="16" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
            <rect x="2" y="3" width="16" height="14" rx="2"/><path d={left ? "M13 3v14" : "M7 3v14"}/>
          </svg>
        </button>
      </div>
      {details && <div class="fb-details">
        <b>Saved with this note</b>
        <p>{session.product} · line {session.line}{build && " · " + build}</p>
        <p>{screen?.title} · {page}</p>
        {pointed && <p>{[label, pointed.mark, pointed.path].filter(Boolean).join(" · ")}</p>}
        {!!screen?.features.length && <p>{screen.features.join(", ")}</p>}
        <small>Includes the time. Product agents can read saved notes.</small>
      </div>}
      <div class="fb-write">
        <textarea aria-label="Leave feedback" ref={input} rows={2} maxLength={8000} value={draft} placeholder="What did you notice?"
          title="Enter saves. Shift + Enter adds a line."
          onInput={e => book.draftText(e.currentTarget.value)}
          onKeyDown={e => {
            if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); submit(e.currentTarget.value); }
          }} />
        <button disabled={!screen || !draft.trim()} onClick={() => submit(draft)} aria-label="Save note" title="Save note (Enter)">
          <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10 16V4m-6 6 6-6 6 6"/></svg>
        </button>
      </div>
    </section>
  );
}
