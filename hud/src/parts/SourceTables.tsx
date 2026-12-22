import { useContext, useState } from "preact/hooks";
import { UploadContext } from "../frame/Uploads";
import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import type { DocRef, PlaceAt } from "../api";
import { stampOf } from "../format";
import { withLine } from "../router";
import { Collection, type CollectionState } from "./Collection";
import { DocSection } from "./Doc";
import { docName, useDocs } from "./Docs";
import { bytes, sourceHref, sourceTitle } from "./sourceData";
import type { Library, Source } from "./sourceData";

const originalTypes = {
  note: "Note or prompt", text: "Text file", document: "Document", link: "Link",
  image: "Image", audio: "Audio", video: "Video", file: "File",
} satisfies Record<Source["kind"] | "note", string>;
const documentTypes = {
  spec: "Product spec", Product: "Product document", Outcome: "Outcome document",
  Task: "Task document", Feature: "Feature document", Release: "Release document",
};
const proposalType = "Proposal";
const types = {
  Originals: Object.values(originalTypes),
  "Documents and specs": [...Object.values(documentTypes), "Product summary"],
  Proposals: [proposalType],
};

export function sourceType(row: Source) {
  if (row.origin === "note" || (!row.origin && row.name === "Note.txt")) return originalTypes.note;
  return Object.hasOwn(originalTypes, row.kind) ? originalTypes[row.kind] : row.kind;
}

interface Row {
  category: keyof typeof types;
  name: string;
  href: string;
  type: string;
  status: string;
  date: number;
  size?: number;
  links: { name: string; href: string; thing: string }[];
  search: string;
  detail?: string;
  source?: Source;
}

interface TableProps {
  address: string;
  zone: string;
  library?: Library;
  selected: Source[];
  toggle: (source: Source) => void;
  locked: boolean;
  view: string;
  state?: CollectionState;
}

function rowsOf(library: Library, address: string, active?: Map<string, string>): Row[] {
  const originals: Row[] = library.sources.map(source => ({
    category: "Originals", name: sourceTitle(source), href: sourceHref(address, source.id), type: sourceType(source),
    status: active?.get(source.id) ?? (source.status === "proposed" ? "For review" : source.status === "linked" ? "Linked" : "Saved"),
    date: source.created_ms, size: source.size, links: source.links, source,
    search: [source.id, source.name, source.url, source.origin, source.preview].join(" "),
  }));
  const proposals: Row[] = library.plans.map(plan => ({
    category: plan.created_product ? "Documents and specs" : "Proposals", name: plan.name, href: sourceHref(address, plan.id),
    type: plan.created_product ? "Product summary" : proposalType,
    status: plan.created_product ? "Created" : plan.status === "proposed" ? "For review" : plan.status === "applied" ? "Applied" : "Dismissed",
    date: plan.created_ms, links: plan.links,
    detail: [plan.ids.length + (plan.ids.length === 1 ? " source" : " sources"),
      plan.items.length + (plan.items.length === 1 ? " item" : " items"), plan.summary].join(" · "),
    search: [plan.id, ...plan.ids, ...plan.questions, ...plan.items.flatMap(item => [item.name, item.target])].join(" "),
  }));
  return [...originals, ...proposals];
}

export function SourceTable({ library, zone, address, selected, toggle, locked, view, state, documents = [] }: TableProps & { documents?: Row[] }) {
  const active = useContext(UploadContext)?.activeIds;
  const rail = useContext(InDetailsRail);
  const [choosing, setChoosing] = useState(false);
  const picking = rail && !locked && choosing;
  const rows = [...(library ? rowsOf(library, address, active) : []), ...documents];
  const initialFilter = view === "docs" ? "Documents and specs" : view === "plans" ? "Proposals" : "";
  return <>
    <Collection name="Sources" empty="No saved Sources yet." rows={picking ? rows.filter(r => r.source) : rows}
      href={r => r.href} initial={4} newest tableClass="sourceTable" state={state}
      railRow={row => {
        const source = row.source;
        const note = row.type + " · " + row.status;
        if (picking && source) return <label class="sourceChoice">
          <input type="checkbox" aria-label={"Select " + row.name} checked={selected.some(s => s.id === source.id)}
            disabled={active?.has(source.id)} onChange={() => toggle(source)} />
          <span>{row.name}<small>{note}</small></span>
        </label>;
        return <DetailRow href={row.href} label={row.name} note={note} attention={!!source?.warning} />;
      }}
      columns={[
      {
        title: "Source", preview: "title", filter: "search", filterLabel: "Sources", standalone: true,
        value: r => [r.name, r.search, r.detail, r.type, r.category, r.status, ...r.links.flatMap(l => [l.thing, l.name])].join(" "),
        sortValue: r => r.name,
        display: r => {
          const source = r.source;
          return <div class="srcIdentity">
            {source && !locked && <input type="checkbox" aria-label={"Select " + r.name}
              disabled={active?.has(source.id)} checked={selected.some(s => s.id === source.id)} onChange={() => toggle(source)} />}
            <a class="srcName" href={r.href}>
              {r.name}
              {r.detail && <span class="srcExcerpt">{r.detail}</span>}
              {source?.warning && <span class="srcWarning">{source.warning}</span>}
            </a>
          </div>;
        },
      },
      { title: "Category", filter: "select", filterOnly: true, filterLabel: "categories", filterOptions: Object.keys(types), initialFilter, value: r => r.category },
      { title: "Type", preview: "note", filter: "select", filterLabel: "types", filterOptions: types, value: r => r.type },
      { title: "Status", preview: "note", filter: "select", filterLabel: "statuses", value: r => r.status },
      {
        title: "Linked work", standalone: true,
        value: r => new Set(r.links.map(l => l.href)).size,
        display: r => {
          const links = Array.from(new Map(r.links.map(l => [l.href, l])).values());
          if (!links.length) return <span class="srcMuted">—</span>;
          return <>
            <a href={links[0]!.href}>{links[0]!.name}</a>
            {links.length > 1 && <a class="srcMuted" href={r.href}>+{links.length - 1} more</a>}
          </>;
        },
      },
      { title: "Updated", value: r => r.date, display: r => stampOf(r.date, zone) },
      { title: "Size", value: r => r.size ?? -1, display: r => r.size === undefined ? "—" : bytes(r.size) },
    ]} />
    {rail && !locked && <>
      {(!picking || selected.length > 0) && <div class="detailGroup">
        <DetailRow href={sourceHref(address, "add")} label={selected.length ? "Use selected Sources" : "Add Sources"}
          value={selected.length || undefined} icon={selected.length ? "sources" : "add"} />
      </div>}
      {(picking || !!library?.sources.length) && <div class="detailActions">
        <button type="button" class="btn sm" aria-pressed={picking} onClick={() => setChoosing(!picking)}>
          {picking ? "Done selecting" : "Select Sources"}
        </button>
      </div>}
    </>}
  </>;
}

/** List working documents by metadata only. Load their text in the shared editor on demand. */
export function ProductSources({ data, line, document, ...table }: TableProps & {
  data: PlaceAt<"product">; line: number | null; document: string | null;
}) {
  const rail = useContext(InDetailsRail);
  const { page, frame } = data;
  const product = page.thing.id;
  const docs = useDocs({ product, line, zone: frame.zone, can: !table.locked, stamp: frame.change });
  const records = new Map([...page.outcomes, ...page.releases, ...page.features].map(r => [r.id, r]));
  const label = (path: string) => records.get(docName(path))?.name ?? docName(path);
  const loading = docs.failed
    ? <p class="err" role="alert">Could not load documents. {docs.failed} <button class="btn sm" onClick={docs.wrote}>Try again</button></p>
    : !docs.read && <p class="fine">Reading…</p>;
  if (document) {
    const doc = docs.rows.find(r => r.name === document);
    if (loading) return loading;
    if (!doc) return <p role="alert">This document is no longer listed.</p>;
    const parent = rail && documentRow(doc).links[0];
    return <>
      <DocSection key={document} page="product" name="document" title={label(document)} product={product}
        line={line} zone={frame.zone} doc={doc} edit={!table.locked} again={docs.wrote} />
      {parent && <div class="detailGroup"><DetailRow href={parent.href} label={"Open " + parent.name} /></div>}
    </>;
  }
  function documentRow(doc: DocRef): Row {
    const record = records.get(docName(doc.name));
    const scope = doc.name.startsWith("outcomes/") ? "Outcome" : doc.name.startsWith("features/") ? "Feature"
      : doc.name.startsWith("tasks/") ? "Task" : doc.name.startsWith("releases/") ? "Release" : "Product";
    const parent = record ?? (scope === "Product" ? frame.banner?.product : null);
    return {
      category: "Documents and specs", name: label(doc.name), type: documentTypes[doc.name === "spec.md" ? "spec" : scope],
      href: sourceHref(table.address, "docs") + "&doc=" + encodeURIComponent(doc.name),
      status: "Current", date: doc.changed_ms, size: doc.bytes, detail: doc.name + " · Revision " + doc.revision,
      links: parent ? [{ name: parent.id === product ? parent.name : parent.id, thing: parent.id, href: withLine(parent.href, { v: line }) }] : [],
      search: scope,
    };
  }
  const hasRows = docs.rows.length || table.library?.sources.length || table.library?.plans.length;
  return <>
    {loading}
    {(hasRows || (table.library && !loading)) ? <SourceTable {...table} documents={docs.rows.map(documentRow)} /> : null}
  </>;
}
