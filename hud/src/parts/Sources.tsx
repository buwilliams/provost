import { useContext, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { change, read } from "../api";
import type { Place } from "../api";
import type { PageProps } from "../frame/page";
import { placeKey } from "../frame/page";
import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { UploadContext, type UploadJob } from "../frame/Uploads";
import { SourceDrop, useSourceDropHold } from "../frame/Drafts";
import { current, go } from "../router";
import { maxBatch, saveSource, sourceContext, sourceHref, sourceTitle } from "./sourceData";
import type { Library, Pending, Proposal, Source, Suggestions } from "./sourceData";
import { SourceComposer } from "./SourceComposer";
import type { CollectionState } from "./Collection";
import { ProductSources, SourceTable } from "./SourceTables";
import { ProposalReview, SourceDetail } from "./SourceReview";
import "./sources.css";

function message(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

interface Notice {
  view: string;
  text: string;
}

/** Before a Product exists, only offer to resume unfinished intake. */
function AwaitingProduct({ library, address, selected, select }: {
  library: Library; address: string; selected: Source[]; select: (rows: Source[]) => void;
}) {
  const uploads = useContext(UploadContext);
  const rail = useContext(InDetailsRail);
  const [choosing, setChoosing] = useState(false);
  const plans = library.plans.filter(plan => !plan.product && plan.status === "proposed");
  const saved = library.sources.filter(source => source.status === "saved" && !uploads?.activeIds.has(source.id));
  const ids = new Set(selected.map(row => row.id));
  const all = saved.every(row => ids.has(row.id));
  if (!plans.length && !saved.length) return null;
  const toggleAll = () => select(all ? selected.filter(row => !saved.some(s => s.id === row.id))
    : [...selected, ...saved.filter(row => !ids.has(row.id))]);
  if (rail) return <>
    <h3>Awaiting a Product</h3>
    <div class="detailGroup">
      {!choosing && plans.map(plan => <DetailRow key={plan.id} label={plan.name} note="Review proposal" href={sourceHref(address, plan.id)} />)}
      {saved.map(source => choosing ? <label key={source.id} class="sourceChoice">
        <input type="checkbox" checked={ids.has(source.id)}
          onChange={() => select(ids.has(source.id) ? selected.filter(row => row.id !== source.id) : [...selected, source])} />
        {sourceTitle(source)}
      </label> : <DetailRow key={source.id} label={sourceTitle(source)} href={sourceHref(address, source.id)} />)}
    </div>
    {saved.length > 0 && <div class="detailActions">
      <button type="button" class="btn sm" aria-pressed={choosing} onClick={() => setChoosing(!choosing)}>
        {choosing ? "Done selecting" : "Select Sources"}
      </button>
      {choosing && saved.length > 1 && saved.length <= maxBatch && <button type="button" class="btn sm" onClick={toggleAll}>
        {all ? "Clear selection" : "Select all"}
      </button>}
    </div>}
  </>;
  return <details class="srcManual">
    <summary>Awaiting a Product ({plans.length + saved.length})</summary>
    <div class="srcBatch">
      {plans.map(plan => <a class="srcChip" key={plan.id} href={sourceHref(address, plan.id)}>Review {plan.name}</a>)}
      {saved.length > 1 && saved.length <= maxBatch && <button class="srcTool" type="button"
        onClick={toggleAll}>{all ? "Clear selection" : "Select all"}</button>}
      {saved.map(source => <span class="srcChip" key={source.id}>
        <input type="checkbox" aria-label={"Select " + sourceTitle(source)} checked={ids.has(source.id)}
          onChange={() => select(ids.has(source.id) ? selected.filter(row => row.id !== source.id) : [...selected, source])} />
        <a href={sourceHref(address, source.id)}>{sourceTitle(source)}</a>
      </span>)}
    </div>
  </details>;
}

/** Global intake is hosted by the requests panel, outside DetailsRail. */
export function Sources(props: PageProps<Place>) {
  const rail = useContext(InDetailsRail);
  if (!rail && props.data.stop === "products" && props.data.frame.sessions) {
    return <div class="detailRail">
      <InDetailsRail.Provider value><SourceView {...props} /></InDetailsRail.Provider>
    </div>;
  }
  return <SourceView {...props} />;
}

/** Browse within the Product or the record in view. Products itself is for intake. */
function SourceView({ data, route, again }: PageProps<Place>) {
  const rail = useContext(InDetailsRail);
  const context = sourceContext(route);
  const { address } = route;
  const global = data.stop === "products";
  const first = global && !data.page.products.length && !data.page.shut.length;
  const locked = data.frame.banner?.record.read_only ?? false;
  const count = data.page.source_count;
  const query = new URLSearchParams(address.split("?")[1]);
  const product = data.stop === "product";
  const page = product || route.name === "uploads";
  const requested = query.get("sources");
  const id = requested?.startsWith("SRC-") ? requested : undefined;
  const plan = requested?.startsWith("PLN-") ? requested : undefined;
  // Old "all" bookmarks open the nearest scoped view. Global links may open a single receipt or citation.
  const view = global ? id ?? plan ?? "add" : requested === "all" ? "here" : requested ?? (product ? "here" : "");
  const document = product && view === "docs" ? query.get("doc") : null;
  const composer = view === "add" && !locked;
  const display = !!view && !composer && !document;
  const resume = global && composer && !!count;
  const href = (key: string) => sourceHref(address, key);
  const [loaded, setLoaded] = useState<{ view: string; library?: Library; failure?: string }>();
  const [batch, setBatch] = useState<Proposal[]>([]);
  const drop = useContext(SourceDrop);
  const uploads = useContext(UploadContext);
  const key = placeKey(route);
  const draft = drop?.drafts.get(key);
  const [feedback, setFeedback] = useState<Record<string, string>>(draft?.feedback ?? {});
  const [words, setWords] = useState(draft?.words ?? "");
  const [pending, setPending] = useState<Pending[]>(draft?.pending ?? []);
  const [selected, setSelected] = useState<Source[]>(draft?.selected ?? []);
  useLayoutEffect(() => {
    if (words || pending.length || selected.length || Object.values(feedback).some(Boolean)) {
      drop?.drafts.set(key, { words, pending, selected, feedback });
    } else drop?.drafts.delete(key);
  }, [drop?.drafts, key, words, pending, selected, feedback]);
  const [status, setStatus] = useState<Notice>();
  const [error, setError] = useState("");
  const [progress, setProgress] = useState("");
  const [reload, setReload] = useState(0);
  const retry = useRef<{ request: string; key: string } | undefined>(undefined);
  const here = useRef(true);
  const panel = useRef<HTMLElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  const busy = !!progress;
  useSourceDropHold(busy);
  const library = loaded?.view === view ? loaded.library : undefined;
  const source = library?.sources.find(row => row.id === id);
  const proposal = library?.plans.find(row => row.id === plan);

  useLayoutEffect(() => () => { here.current = false; }, []);
  useEffect(() => {
    if (global) {
      if (panel.current) panel.current.scrollTop = 0;
    } else if (display || status?.view === view || error) panel.current?.scrollIntoView({ block: "start" });
  }, [view, status, error]);
  useEffect(() => {
    setError("");
    setStatus(notice => notice?.view === view ? notice : undefined);
  }, [view]);
  useEffect(() => {
    if (!display && !resume) return;
    let live = true;
    // A citation can refer to a sibling record, but must stay in the same Product and variation.
    const params = resume ? { unassigned: "true" }
      : id || plan ? { product: context.product, line: context.line, id, plan } : context;
    void read<Library>("sources", params).then(
      library => { if (live) setLoaded({ view, library }); },
      error => { if (live) setLoaded({ view, failure: message(error) }); },
    );
    return () => { live = false; };
  }, [view, display, resume, reload, count, uploads?.version]);

  async function run(label: string, task: () => Promise<string | Notice>) {
    let moved = false;
    setError("");
    setStatus(undefined);
    setProgress(label);
    try {
      const answer = await task();
      const notice = typeof answer === "string" ? { view, text: answer } : answer;
      setStatus(notice);
      // The request can finish after the owner has returned to chat, even
      // while the router is still waiting for the next page's read.
      if (here.current && current().address === address && notice.view !== view) {
        moved = true;
        go(href(notice.view));
      }
    } catch (error) {
      setError(message(error));
    } finally {
      setProgress("");
      if (plan) uploads?.refresh();
      if (here.current && !moved) {
        setReload(n => n + 1);
        again();
      }
    }
  }

  async function organize(ids: string[], prior?: Proposal, text?: string) {
    // A revision keeps the Product and variation of the original proposal.
    const body = { ...(prior ? {} : context), action: "organize", ids, plan: prior?.id, text, background: prior ? undefined : true };
    const request = JSON.stringify(body);
    if (retry.current?.request !== request) retry.current = { request, key: crypto.randomUUID() };
    if (!prior) {
      const result = await change<{ job: UploadJob }>("source", body, retry.current.key);
      retry.current = undefined;
      uploads?.received(result.job);
      setSelected([]);
      return { view, text: "Saved. Follow progress in Uploads." };
    }
    const result = await change<Suggestions>("source", body, retry.current.key);
    retry.current = undefined;
    const first = result.plans[0];
    if (first && here.current) {
      setBatch(rows => prior && rows.some(row => row.id === prior.id)
        ? rows.flatMap(row => row.id === prior.id ? result.plans : [row]) : result.plans);
    }
    return { view: first?.id ?? view, text: result.message || (first ? "Review the proposed work before applying it." : "No changes proposed.") };
  }

  function upload(files: File[]) {
    if (!locked && files.length) uploads?.upload(files, context);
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
      if (global) return "Saved. You can organize these now or return to them under Awaiting a Product.";
      return { view: "here", text: "Saved. Select the Sources you want the Agent to organize together." };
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
  const title = composer ? "Add Sources" : id ? "Source" : proposal?.created_product ? "Product summary" : plan ? "Review proposal" : name;
  const home = product && !document && (view === "here" || view === "plans" || view === "docs");
  const listState = useRef<CollectionState>({});
  const table = { library, address, view, zone: data.frame.zone, locked, selected, toggle, state: view === "here" ? listState.current : undefined };
  const add = selected.length ? "Use selected (" + selected.length + ") →" : "+ Add Sources";
  const canDrop = () => product && !locked && !composer && !busy && !document && !drop?.holds.size;
  return (
    <section class={"sources" + (page ? " srcPage" : view ? " srcOpen" : "")}
      ref={panel} aria-label="Sources"
      onDragOver={e => {
        if (!canDrop() || !e.dataTransfer?.types.includes("Files")) return;
        e.preventDefault();
        e.dataTransfer.dropEffect = "copy";
      }}
      onDrop={e => {
        if (!canDrop() || !e.dataTransfer?.files.length) return;
        e.preventDefault();
        upload(Array.from(e.dataTransfer.files));
      }}>
      {rail ? <>
        {!view ? <div class="detailGroup"><DetailRow label={name} href={href("here")} /></div>
          : (!id && !plan && !document) && <div class="overviewHead"><h1>{home ? "Sources" : title}</h1></div>}
      </> : <div class={page ? "overviewHead" : "srcActions srcTop"}>
        {page ? <h1>{home ? "Sources" : document ? "Document" : title}</h1> : view ? <h2>{title}</h2>
          : <a class="srcEntry" href={href("here")}>{name} <span aria-hidden="true">›</span></a>}
        <div class={page ? "tools" : "srcActions srcEnd"}>
          {global && !page && <a href={href("")}>Back to chat</a>}
          {!busy && <>
            {!global && view && view !== "here" && !home && <a href={href("here")}>Sources here</a>}
            {home && !locked && <>
              <input type="file" multiple hidden ref={picker} aria-label="Upload Sources"
                onChange={e => { upload(Array.from(e.currentTarget.files ?? [])); e.currentTarget.value = ""; }} />
              <button class="btn sm" onClick={() => picker.current?.click()}>Choose files</button>
            </>}
            {!composer && !locked && <a class={page ? "btn sm srcMain" : ""} href={href("add")}>{add}</a>}
            {view && !global && !product && <a href={href("")}>Close</a>}
          </>}
        </div>
      </div>}
      {composer && first && <p class="srcIntro">Give Provost everything you know. The Agent will organize the work and propose how to show you got what you wanted.</p>}
      {composer &&
        <SourceComposer global={global} first={first} selected={selected} remove={remove} pending={pending} queue={setPending} busy={busy} save={save} upload={upload}
          words={words} setWords={setWords} />}
      {resume && library && !busy && <AwaitingProduct library={library} address={address} selected={selected} select={setSelected} />}
      {progress && <p class="srcNotice" role="status">{progress}</p>}
      {status?.view === view && <p class="srcNotice" role="status">{status.text}</p>}
      {error && <p role="alert" class="err">{error}</p>}
      {product && (home || document) &&
        <ProductSources {...table} data={data} line={route.line} document={document} />}
      {(display || resume) && !library && (loaded?.view === view && loaded.failure
          ? <p class="err" role="alert">{loaded.failure} <button class="btn" onClick={() => setReload(n => n + 1)}>Try again</button></p>
          : <p role="status">Loading Sources…</p>)}
      {display && <>
        {!home && actions && (
          id ? source
            ? <SourceDetail {...actions} context={context} source={source} at={query.get("at") ?? ""} selected={selected} toggle={toggle} />
            : <p role="alert">Source unavailable.</p>
          : plan ? proposal ? <>
            {batch.length > 1 && batch.some(row => row.id === plan) && (rail ? <div class="detailGroup">
              {batch.filter(row => row.id !== plan).map(row => <DetailRow key={row.id} href={href(row.id)} label={row.name} note="Related proposal" />)}
            </div> : <div class="srcActions srcTabs">
              <b>{batch.length} proposals</b>
              {batch.map(row => <a key={row.id} class="srcChip" href={href(row.id)}
                aria-current={row.id === plan ? "page" : undefined}>{row.name}</a>)}
            </div>)}
            <ProposalReview {...actions} key={plan} plan={proposal} words={feedback[plan] ?? ""}
              setWords={words => setFeedback(all => ({ ...all, [plan]: words }))}
              revise={(prior, text) => run("Revising proposal…", () => organize(prior.ids, prior, text))} />
          </> : <p role="alert">Proposal unavailable.</p>
          : <SourceTable {...table} />
        )}
      </>}
    </section>
  );
}
