import { useEffect, useRef, useState } from "preact/hooks";
import { change } from "../api";
import { stampOf } from "../format";
import { bytes, relations, seekTo, sourceHref, sourceTitle } from "./sourceData";
import type { Attribution, Context, Library, Proposal, Source, SourceLink } from "./sourceData";

interface View {
  library: Library;
  address: string;
  zone: string;
}

interface Actions extends View {
  locked: boolean;
  busy: boolean;
  run: (message: string, task: () => Promise<string>) => void;
}

function title(words: string): string {
  return words.charAt(0).toUpperCase() + words.slice(1);
}

function Reason({ citation }: { citation: Attribution & { interpretation?: string } }) {
  return <>
    {citation.quote && <blockquote>{citation.quote}</blockquote>}
    {citation.note && <p>{citation.note}</p>}
    {citation.interpretation && <p><b>Interpretation</b> · {citation.interpretation}</p>}
  </>;
}

function Links({ links, compact }: { links: SourceLink[]; compact?: boolean }) {
  if (compact) {
    const unique = new Map(links.map(link => [link.href, link]));
    return <ul class="srcLinks srcBatch">
      {Array.from(unique.values(), link => <li key={link.href}>
        <a href={link.href}>{title(link.kind)} · {link.name}</a>
      </li>)}
    </ul>;
  }
  return <ul class="srcLinks">
    {links.map((link, i) => <li key={i}>
      <a href={link.href}>{title(link.kind)} · {link.name}</a>
      <span class="srcMuted"> · {link.relation}{link.locator && " · " + link.locator}</span>
      <Reason citation={link} />
    </li>)}
  </ul>;
}

function Plans({ plans, address, zone }: { plans: Proposal[]; address: string; zone: string }) {
  if (!plans.length) return null;
  return <div class="srcPlans">
    <h3>Proposals</h3>
    {plans.map(plan => <a key={plan.id} class="srcRow" href={sourceHref(address, plan.id)}>
      <span>
        <strong>{plan.name}</strong>
        <span class="srcMuted"> · {plan.product ? "Existing Product" : "New Product"} · {stampOf(plan.created_ms, zone)}</span>
        <span class="srcExcerpt">{plan.summary}</span>
      </span>
      <b>{plan.status === "proposed" ? "Review →" : title(plan.status)}</b>
    </a>)}
  </div>;
}

interface Selection {
  selected: Source[];
  toggle: (source: Source) => void;
}

export function SourceLibrary({ library, address, zone, selected, toggle, locked }: View & Selection & { locked: boolean }) {
  const [find, setFind] = useState("");
  const needle = find.trim().toLowerCase();
  const sources = library.sources.filter(row =>
    [row.id, row.name, row.kind, row.preview, row.status, ...row.links.map(link => link.name)]
      .some(value => value.toLowerCase().includes(needle)));
  const plans = library.plans.filter(plan => [plan.name, plan.summary, plan.id, plan.status]
    .some(value => value.toLowerCase().includes(needle)));
  return <>
    <div class="srcActions srcFilter">
      <input type="search" aria-label="Find Sources and proposals" placeholder="Search" value={find}
        onInput={e => setFind(e.currentTarget.value)} />
      {!locked && <a class="btn srcEnd" href={sourceHref(address, address.startsWith("/?") ? "" : "add")}>
        {selected.length ? "Use selected (" + selected.length + ") →" : "+ Add Sources"}
      </a>}
    </div>
    <Plans plans={plans} address={address} zone={zone} />
    <h3>Saved Sources ({sources.length})</h3>
    {!sources.length && <p>{needle ? "No matching Sources." : "Saved notes, links and files will appear here."}</p>}
    <div class="srcList">
      {sources.map(source => <div key={source.id} class="srcRow">
        {!locked && <input type="checkbox" aria-label={"Select " + sourceTitle(source)} checked={selected.some(row => row.id === source.id)}
          onChange={() => toggle(source)} />}
        <div>
          <a class="srcName" href={sourceHref(address, source.id)}>{sourceTitle(source)}</a>
          <span class="srcMuted"> · {title(source.kind)} · {bytes(source.size)} · {stampOf(source.created_ms, zone)}</span>
          {sourceTitle(source) === source.name && <span class="srcExcerpt">{source.preview}</span>}
          {source.warning && <p class="srcWarning">{source.warning}</p>}
          {!!source.links.length && <Links links={source.links} compact />}
        </div>
        <span class="srcMuted">{title(source.status)}</span>
      </div>)}
    </div>
  </>;
}

function LinkSource({ source, run, busy, context, library }: Actions & { source: Source; context: Context }) {
  const [product, setProduct] = useState(context.product ?? "");
  const [thing, setThing] = useState(context.thing ?? "");
  const [relation, setRelation] = useState("observation");
  const [locator, setLocator] = useState("");
  const [quote, setQuote] = useState("");
  const [note, setNote] = useState("");

  function submit() {
    run("Linking Source…", async () => {
      await change("source", {
        action: "link", id: source.id, product, thing: thing.trim() || undefined,
        line: product === context.product ? context.line : undefined, relation, note, locator, quote: quote || undefined,
      });
      setNote("");
      setLocator("");
      setQuote("");
      return "Source linked.";
    });
  }

  return <details class="srcManual">
    <summary>Link this Source to existing work</summary>
    <p class="srcMuted">Your citation and notes will become part of the Product history.</p>
    <form onSubmit={e => { e.preventDefault(); submit(); }}>
      <label>Product
        <select value={product} required onChange={e => { setProduct(e.currentTarget.value); setThing(""); }}>
          <option value="">Choose a Product</option>
          {library.products.map(row => <option key={row.id} value={row.id}>{row.name}</option>)}
        </select>
      </label>
      <label>Outcome, Release, Feature or Task ID
        <input value={thing} placeholder="Leave blank for the Product" onInput={e => setThing(e.currentTarget.value)} />
      </label>
      <label>Relation
        <select value={relation} onChange={e => setRelation(e.currentTarget.value)}>
          {relations.map(r => <option key={r} value={r}>{title(r)}</option>)}
        </select>
      </label>
      <label>Page, time or passage
        <input value={locator} placeholder="Page 2 or 01:25" onInput={e => setLocator(e.currentTarget.value)} />
      </label>
      <label>Exact excerpt
        <textarea value={quote} rows={2} maxLength={500} placeholder="Copy up to 500 characters from the reading" onInput={e => setQuote(e.currentTarget.value)} />
      </label>
      <label>Why it matters
        <input value={note} onInput={e => setNote(e.currentTarget.value)} />
      </label>
      <button class="btn" disabled={!product || busy}>Link Source</button>
    </form>
  </details>;
}

function Reading({ text, at }: { text: string; at: string }) {
  const excerpt = useRef<HTMLElement>(null);
  const start = at && text ? text.indexOf(at) : -1;
  useEffect(() => {
    const mark = excerpt.current;
    const box = mark?.parentElement;
    if (mark && box) box.scrollTop = mark.offsetTop - box.clientHeight / 3;
  }, [text, at]);
  return <div class="srcText" tabIndex={0}>
    {start < 0 ? text : <>{text.slice(0, start)}<mark ref={excerpt}>{at}</mark>{text.slice(start + at.length)}</>}
  </div>;
}

export function SourceDetail(props: Actions & Selection & { context: Context; source: Source; at: string }) {
  const { source, at, library, selected, toggle, address, zone } = props;
  const media = source.href + seekTo(at);
  const checked = selected.some(row => row.id === source.id);

  return <>
    <h3>{sourceTitle(source)}</h3>
    <div class="srcActions">
      <span class="srcMuted">{title(source.kind)} · {bytes(source.size)} · {stampOf(source.created_ms, zone)}</span>
      <a href={source.href} download={source.name}>Download original</a>
      {!props.locked && <button type="button" class="btn srcEnd" aria-pressed={checked} onClick={() => toggle(source)}>
        {checked ? "Selected ✓" : "Select for Agent"}
      </button>}
      {checked && <a href={sourceHref(address, address.startsWith("/?") ? "" : "add")}>Use selected →</a>}
    </div>
    {source.warning && <p class="srcWarning">{source.warning}</p>}
    {at && <p><b>Referenced at</b> · {at}</p>}
    {source.url && /^https?:\/\//i.test(source.url) && <a href={source.url} target="_blank" rel="noopener noreferrer">{source.url} ↗</a>}
    {source.kind === "image" && <img class="srcPreview" src={source.href} alt={source.name} />}
    {source.kind === "video" && <video class="srcPreview" controls preload="metadata" src={media} />}
    {source.kind === "audio" && <audio class="srcPreview" controls preload="metadata" src={media} />}
    {(source.text || source.preview) && <Reading text={source.text || source.preview} at={at} />}
    {!!source.links.length && <><h3>Linked work</h3><Links links={source.links} /></>}
    {!props.locked && library.products.length > 0 && <LinkSource {...props} />}
    <Plans plans={library.plans} address={address} zone={zone} />
  </>;
}

export function ProposalReview({ plan: loaded, address, zone, library, run, locked, busy, revise, words, setWords }: Actions & {
  plan: Proposal;
  words: string;
  setWords: (words: string) => void;
  revise: (plan: Proposal, words: string) => void;
}) {
  const [receipt, setReceipt] = useState<{ href?: string; plan: Proposal }>();
  const plan = receipt?.plan ?? loaded;
  const product = library.products.find(row => row.id === plan.product);
  const sources = new Map(library.sources.map(row => [row.id, sourceTitle(row)]));
  const sourceName = (id: string) => sources.get(id) ?? id;
  const ready = plan.status === "proposed";

  function confirm(action: "apply" | "dismiss") {
    run(action === "apply" ? "Applying proposal…" : "Dismissing proposal…", async () => {
      setReceipt(await change<{ href?: string; plan: Proposal }>("source", { action, plan: plan.id }));
      return action === "apply" ? "Proposal applied." : "Proposal dismissed. Your Sources are still saved.";
    });
  }

  return <>
    <div class="srcActions">
      <h3>{plan.name}</h3>
      <span class="srcMuted">{plan.product ? "Existing Product" : "New Product"} · {stampOf(plan.created_ms, zone)} · {ready ? "For review" : title(plan.status)}</span>
      {(receipt?.href ?? product?.href) && <a class="btn srcEnd" href={receipt?.href ?? product?.href}>Open Product →</a>}
    </div>
    <p class="srcSummary">{plan.summary}</p>
    {plan.previous && <p class="srcMuted">
      <a href={sourceHref(address, plan.previous)}>Earlier proposal</a>{plan.guidance && " · " + plan.guidance}
    </p>}
    <div class="srcBatch">
      {plan.ids.map(id => <a key={id} class="srcChip" href={sourceHref(address, id)}>{sourceName(id)}</a>)}
    </div>
    {library.sources.map(source => source.warning && <p key={source.id} class="srcWarning">
      {sourceTitle(source)} · {source.warning}
    </p>)}
    {plan.questions.length > 0 && <div class="srcQuestions">
      <b>Open questions</b>
      <ul>{plan.questions.map((question, i) => <li key={i}>{question}</li>)}</ul>
    </div>}
    {plan.links.length > 0 && <><h3>Linked work</h3><Links links={plan.links} compact /></>}
    {plan.items.map(item => {
      const parent = plan.items.find(row => row.ref === item.parent);
      return <article key={item.ref} class={"srcItem src-" + item.kind}>
        <span class="srcClass">
          {item.target ? "Link to " + item.target : "New " + title(item.kind)}
          {item.parent && <span class="srcMuted"> · {parent?.name ?? item.parent}</span>}
        </span>
        <h4>{item.name}</h4>
        <p>{item.text}</p>
        {!!item.citations.length && <details class="srcCitations" open={item.citations.length <= 2}>
          <summary>Sources ({item.citations.length})</summary>
          <ul class="srcLinks">
            {item.citations.map((cite, index) => <li key={index}>
            <b>{title(cite.relation)}</b> · <a href={sourceHref(address, cite.source, cite.locator)}>
              {sourceName(cite.source)}{cite.locator && " · " + cite.locator}
            </a><Reason citation={cite} />
            </li>)}
          </ul>
        </details>}
      </article>;
    })}
    {ready && !locked && <div class="srcDecision">
      <label>What should the Agent change?
        <textarea rows={2} value={words} onInput={e => setWords(e.currentTarget.value)}
          placeholder="Answer questions, clarify what counts as done, or correct the proposal…" />
      </label>
      <div class="srcActions">
        <button class="btn" disabled={busy || !words.trim()} onClick={() => revise(plan, words)}>Revise with Agent (uses credits)</button>
        <button class="srcTool" disabled={busy} onClick={() => confirm("dismiss")}>Dismiss</button>
        <button class="btn srcMain srcEnd" disabled={busy || !!words.trim()} onClick={() => confirm("apply")}>Apply proposal</button>
      </div>
      <p class="srcMuted">Applying adds work, cited excerpts and notes to Product history. {plan.product
        ? "Approved work can start immediately if this Product is active."
        : "The new Product starts paused. Review it and resume when ready."}</p>
    </div>}
  </>;
}
