import { useContext, useEffect, useRef, useState } from "preact/hooks";
import { change, read } from "../api";
import type { Place } from "../api";
import type { PageProps } from "../frame/page";
import { SourceDrop, useSourceDropHold } from "../frame/Drafts";
import { go } from "../router";
import { maxBatch, maxFile, saveSource, sourceContext, sourceHref } from "./sourceData";
import type { Library, Pending, Proposal, Source, Suggestions } from "./sourceData";
import { SourceComposer } from "./SourceComposer";
import { Originals, Proposals, SourceDocuments } from "./SourceTables";
import { ProposalReview, SourceDetail } from "./SourceReview";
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
  const product = data.stop === "product";
  const view = query.get("sources") ?? (global ? "add" : product ? "here" : "");
  const documents = product && view === "docs";
  const list = global ? "all" : "here";
  const composer = view === "add" && !locked;
  const display = !!view && !composer && !documents;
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
  const drop = useContext(SourceDrop);
  const [skipped, setSkipped] = useState("");
  const [drag, setDrag] = useState(false);
  const [transfer, setTransfer] = useState<{ files: Pending[]; ids: string[] }>();
  const picker = useRef<HTMLInputElement>(null);
  const busy = !!progress;
  useSourceDropHold(busy || !!transfer);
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

  // The shared tab may receive a drop before this Product has opened.
  useEffect(() => {
    if (!drop?.files.length || drop.address !== address) return;
    drop.take("", []);
    if (!locked && !drop.holds.size) upload(drop.files);
  }, [drop?.files, address]);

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

  async function organize(ids: string[], prior?: Proposal, text?: string, files = false) {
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
      if (!prior && !files) setSelected([]);
    }
    return { view: first?.id ?? view, text: result.message || (first ? "Review the proposed work before applying it." : "No changes proposed.") };
  }

  // Only the newly dropped files go automatically. A draft and a prior selection
  // stay private until the owner submits them. Retain receipts across retries.
  function upload(files: File[]) {
    if (!files.length || locked) return;
    const valid: File[] = [], skipped: File[] = [];
    for (const file of files) (file.size && file.size <= maxFile ? valid : skipped).push(file);
    if (skipped.length) {
      setSkipped("Choose nonempty files up to 1 GB. Skipped " + skipped.map(f => f.name).join(", ") + ".");
    } else setSkipped("");
    if (!valid.length) return;
    const work = { files: valid.map(file => ({ file, name: file.name })), ids: [] };
    setTransfer(work);
    sendFiles(work);
  }

  function sendFiles(work: { files: Pending[]; ids: string[] }) {
    void run("Saving files…", async () => {
      while (work.files.length) {
        const saved = await saveSource(work.files[0]!, context, setProgress);
        work.ids.push(saved.id);
        work.files.shift();
      }
      let result: Notice | undefined;
      while (work.ids.length) {
        try {
          result = await organize(work.ids.slice(0, maxBatch), undefined, undefined, true);
        } catch (error) {
          throw new Error("Files saved. " + message(error));
        }
        work.ids.splice(0, maxBatch);
      }
      setTransfer(undefined);
      return result!;
    });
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
  const title = composer ? "Add Sources" : id ? "Source" : plan ? "Review proposal" : view === "all" ? "All Sources" : name;
  const home = product && (view === "here" || view === "plans" || documents);
  const add = selected.length ? "Use selected (" + selected.length + ") →" : "+ Add Sources";
  const canDrop = product && !locked && !composer && !busy && !transfer && !query.has("doc");
  const pendingPlans = home && library?.plans.filter(p => p.status === "proposed").length;
  return (
    <section class={"sources" + (product ? " srcPage" : view ? " srcOpen" : "") + (drag ? " srcDrag" : "")}
      ref={panel} aria-label="Sources"
      onDragOver={e => {
        if (!e.dataTransfer?.types.includes("Files")) return;
        e.preventDefault();
        if (!composer) e.dataTransfer.dropEffect = canDrop ? "copy" : "none";
        if (canDrop) setDrag(true);
      }}
      onDragLeave={e => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDrag(false); }}
      onDrop={e => {
        e.preventDefault();
        setDrag(false);
        if (canDrop && e.dataTransfer) upload(Array.from(e.dataTransfer.files));
      }}>
      <div class={product ? "overviewHead" : "srcActions srcTop"}>
        {product ? <h1>{home ? "Sources" : title}</h1> : composer && global ? (
          <h2>{first ? "What do you want to accomplish?" : "Give the Agent your Sources"}</h2>
        ) : view ? <h2>{title}</h2>
          : <a class="srcEntry" href={href(list)}>{name} <span aria-hidden="true">›</span></a>}
        <div class={product ? "tools" : "srcActions srcEnd"}>
          {!busy && <>
            {view !== list && view && !home && <a href={href(list)}>{global ? "Browse " + name : "Sources here"}</a>}
            {!global && display && view !== "all" && !plan && !id && <a href={href("all")}>All Sources</a>}
            {!composer && !locked && <a class={product ? "btn sm srcMain" : ""} href={href(global ? "" : "add")}>{add}</a>}
            {view && !global && !product && <a href={href("")}>Close</a>}
          </>}
        </div>
      </div>
      {home && <nav class="srcViews" aria-label="Source views">
        <a href={href("here")} aria-current={view === "here" ? "page" : undefined}>Originals</a>
        <a href={href("docs")} aria-current={documents ? "page" : undefined}>Documents and specs</a>
        <a href={href("plans")} aria-current={view === "plans" ? "page" : undefined}>Proposals{pendingPlans ? " (" + pendingPlans + " for review)" : ""}</a>
      </nav>}
      {canDrop && view === "here" && <div class="srcDrop">
        <input type="file" multiple hidden ref={picker} aria-label="Upload Sources"
          onChange={e => { upload(Array.from(e.currentTarget.files ?? [])); e.currentTarget.value = ""; }} />
        <button class="srcTool" onClick={() => picker.current?.click()}>Choose files</button>
        <span>or drop them here</span>
        <span class="srcMuted">The Agent receives file readings, previews and Product context automatically. This can use credits.</span>
      </div>}
      {documents && <SourceDocuments data={data} line={route.line} address={address} selected={query.get("doc")} />}
      {composer && first && <p class="srcIntro">Give Provost everything you know. The Agent will organize the work and propose how to show you got what you wanted.</p>}
      {composer &&
        <SourceComposer global={global} first={first} selected={selected} remove={remove} pending={pending} queue={setPending} busy={busy || !!transfer} save={save} upload={upload}
          words={words} setWords={setWords} />}
      {progress && <p class="srcNotice" role="status">{progress}</p>}
      {status?.view === view && <p class="srcNotice" role="status">{status.text}</p>}
      {skipped && <p role="alert" class="srcWarning">{skipped}</p>}
      {error && <p role="alert" class="err">{error}</p>}
      {transfer && !busy && <div class="srcActions">
        <button class="btn sm" onClick={() => sendFiles(transfer)}>Retry {transfer.files.length ? "upload" : "organization"}</button>
        <button class="srcTool" onClick={() => { setTransfer(undefined); setError(""); }}>Dismiss</button>
      </div>}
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
          : view === "plans" ? <Proposals rows={actions.library.plans} address={address} zone={actions.zone} />
          : <>
            <Originals rows={actions.library.sources} address={address} zone={actions.zone} locked={locked} selected={selected} toggle={toggle} />
            {!home && actions.library.plans.length > 0 && <>
              <h3>Proposals</h3>
              <Proposals rows={actions.library.plans} address={address} zone={actions.zone} />
            </>}
          </>
        )}
      </>}
    </section>
  );
}
