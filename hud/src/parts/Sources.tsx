import { useEffect, useRef, useState } from "preact/hooks";
import { change, read } from "../api";
import type { Place } from "../api";
import type { PageProps } from "../frame/page";
import { go } from "../router";
import { saveSource, sourceContext, sourceHref } from "./sourceData";
import type { Library, Pending, Proposal, Source, Suggestions } from "./sourceData";
import { SourceComposer } from "./SourceComposer";
import { ProposalReview, SourceDetail, SourceLibrary } from "./SourceReview";
import "./sources.css";

function message(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

interface Notice {
  view: string;
  text: string;
}

/** One inbox across Products. On an existing record, new material starts with that context. */
export function Sources({ data, route, again }: PageProps<Place>) {
  const context = sourceContext(route);
  const { address } = route;
  const global = data.stop === "products";
  const first = global && !data.page.products.length && !data.page.shut.length;
  const locked = data.frame.banner?.record.read_only ?? false;
  const count = data.page.source_count;
  const query = new URLSearchParams(address.split("?")[1]);
  const view = query.get("sources") ?? (global ? "add" : "");
  const list = global ? "all" : "here";
  const composer = view === "add" && !locked;
  const display = !!view && !composer;
  const id = view.startsWith("SRC-") ? view : undefined;
  const plan = view.startsWith("PLN-") ? view : undefined;
  const href = (key: string) => sourceHref(address, key);
  const [loaded, setLoaded] = useState<{ view: string; library?: Library; failure?: string }>();
  const [batch, setBatch] = useState<Proposal[]>([]);
  const [feedback, setFeedback] = useState<Record<string, string>>({});
  const [words, setWords] = useState("");
  const [pending, setPending] = useState<Pending[]>([]);
  const [selected, setSelected] = useState<Source[]>([]);
  const [status, setStatus] = useState<Notice>();
  const [error, setError] = useState("");
  const [progress, setProgress] = useState("");
  const [reload, setReload] = useState(0);
  const retry = useRef<{ request: string; key: string } | undefined>(undefined);
  const here = useRef(true);
  const panel = useRef<HTMLElement>(null);
  const busy = !!progress;
  const library = loaded?.view === view ? loaded.library : undefined;
  const source = library?.sources.find(row => row.id === id);
  const proposal = library?.plans.find(row => row.id === plan);

  useEffect(() => () => { here.current = false; }, []);
  useEffect(() => {
    if (display || status?.view === view || error) panel.current?.scrollIntoView({ block: "start" });
  }, [view, status, error]);
  useEffect(() => {
    setError("");
    setStatus(notice => notice?.view === view ? notice : undefined);
  }, [view]);
  useEffect(() => {
    if (!display) return;
    let live = true;
    const params = id || plan || view === "all" ? { id, plan } : context;
    void read<Library>("sources", params).then(
      library => { if (live) setLoaded({ view, library }); },
      error => { if (live) setLoaded({ view, failure: message(error) }); },
    );
    return () => { live = false; };
  }, [view, reload, count]);

  async function run(label: string, task: () => Promise<string | Notice>) {
    let moved = false;
    setError("");
    setStatus(undefined);
    setProgress(label);
    try {
      const answer = await task();
      const notice = typeof answer === "string" ? { view, text: answer } : answer;
      setStatus(notice);
      if (here.current && notice.view !== view) {
        moved = true;
        go(href(notice.view));
      }
    } catch (error) {
      setError(message(error));
    } finally {
      setProgress("");
      if (here.current && !moved) {
        setReload(n => n + 1);
        again();
      }
    }
  }

  async function organize(ids: string[], prior?: Proposal, text?: string) {
    setProgress("The Agent is organizing your Sources. This can take a few minutes…");
    // A saved proposal carries its own Product and variation, even when reached
    // from the full library on a different Product's page.
    const body = { ...(prior ? {} : context), action: "organize", ids, plan: prior?.id, text };
    const request = JSON.stringify(body);
    if (retry.current?.request !== request) retry.current = { request, key: crypto.randomUUID() };
    const result = await change<Suggestions>("source", body, retry.current.key);
    retry.current = undefined;
    const first = result.plans[0];
    if (first && here.current) {
      setBatch(rows => prior && rows.some(row => row.id === prior.id)
        ? rows.flatMap(row => row.id === prior.id ? result.plans : [row]) : result.plans);
      if (!prior) setSelected([]);
    }
    return { view: first?.id ?? view, text: result.message || (first ? "Review the proposed work before applying it." : "No changes proposed.") };
  }

  function save(items: Pending[], ask: boolean) {
    void run("Saving Sources…", async () => {
      const saved = [...selected];
      for (const [i, item] of items.entries()) {
        setProgress("Saving Source " + (i + 1) + " of " + items.length + "…");
        const source = await saveSource(item, context, setProgress);
        saved.push(source);
        setSelected([...saved]);
        setPending(items.slice(i + 1));
      }
      if (ask) return organize(saved.map(source => source.id));
      return { view: list, text: "Saved. Select the Sources you want the Agent to organize together." };
    });
  }

  function remove(id: string) {
    setSelected(rows => rows.filter(row => row.id !== id));
  }

  function toggle(source: Source) {
    if (selected.some(row => row.id === source.id)) remove(source.id);
    else setSelected(rows => [...rows, source]);
  }

  const actions = library && { library, address, zone: data.frame.zone, run, locked, busy };
  const name = "Sources" + (count ? " (" + count + ")" : "");
  return (
    <section class={"sources" + (view ? " srcOpen" : "")} ref={panel} aria-label="Sources">
      <div class="srcActions srcTop">
        {composer && global ? (
          <h2>{first ? "What do you want to accomplish?" : "Give the Agent your Sources"}</h2>
        ) : view ? (
          <h2>{composer ? "Add Sources" : id ? "Source" : plan ? "Review proposal" : view === "all" ? "All Sources" : name}</h2>
        ) : <a class="srcEntry" href={href(list)}>{name} <span aria-hidden="true">›</span></a>}
        <div class="srcActions srcEnd">
          {!busy && <>
            {view !== list && view && <a href={href(list)}>{global ? "Browse " + name : "Sources here"}</a>}
            {!global && display && view !== "all" && <a href={href("all")}>All Sources</a>}
            {!composer && !locked && (!display || id || plan) && <a href={href(global ? "" : "add")}>+ Add Sources{selected.length ? " (" + selected.length + ")" : ""}</a>}
            {view && !global && <a href={href("")}>Close</a>}
          </>}
        </div>
      </div>
      {composer && first && <p class="srcIntro">Give Provost everything you know. The Agent will organize the work and propose how to show you got what you wanted.</p>}
      {composer &&
        <SourceComposer first={first} selected={selected} remove={remove} pending={pending} queue={setPending} busy={busy} save={save}
          words={words} setWords={setWords} />}
      {progress && <p class="srcNotice" role="status">{progress}</p>}
      {status?.view === view && <p class="srcNotice" role="status">{status.text}</p>}
      {error && <p role="alert" class="err">{error}</p>}
      {display && <>
        {!library && (loaded?.view === view && loaded.failure
          ? <p class="err" role="alert">{loaded.failure} <button class="btn" onClick={() => setReload(n => n + 1)}>Try again</button></p>
          : <p role="status">Loading Sources…</p>)}
        {actions && (
          id ? source
            ? <SourceDetail {...actions} context={context} source={source} at={query.get("at") ?? ""} selected={selected} toggle={toggle} />
            : <p role="alert">Source unavailable.</p>
          : plan ? proposal ? <>
            {batch.length > 1 && batch.some(row => row.id === plan) && <div class="srcActions srcTabs">
              <b>{batch.length} proposals</b>
              {batch.map(row => <a key={row.id} class="srcChip" href={href(row.id)}
                aria-current={row.id === plan ? "page" : undefined}>{row.name}</a>)}
            </div>}
            <ProposalReview {...actions} key={plan} plan={proposal} words={feedback[plan] ?? ""}
              setWords={words => setFeedback(all => ({ ...all, [plan]: words }))}
              revise={(prior, text) => run("Revising proposal…", () => organize(prior.ids, prior, text))} />
          </> : <p role="alert">Proposal unavailable.</p>
          : <SourceLibrary {...actions} selected={selected} toggle={toggle} />
        )}
      </>}
    </section>
  );
}
