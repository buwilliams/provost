import type { PlaceAt } from "../api";
import { stampOf } from "../format";
import { Collection } from "./Collection";
import { DocSection } from "./Doc";
import { docName, useDocs } from "./Docs";
import { bytes, sourceHref, sourceTitle } from "./sourceData";
import type { Proposal, Source } from "./sourceData";

export function sourceType(row: Source) {
  if (row.origin === "note" || (!row.origin && row.name === "Note.txt")) return "Note or prompt";
  return { text: "Text file", document: "Document", video: "Video", image: "Image", audio: "Audio", link: "Link", file: "File" }[row.kind];
}

export function Originals({ rows, address, zone, selected, toggle, locked }: {
  rows: Source[]; address: string; zone: string; selected: Source[]; toggle: (source: Source) => void; locked: boolean;
}) {
  const href = (row: Source) => sourceHref(address, row.id);
  if (!rows.length) return <p class="srcMuted">No saved Sources yet.</p>;
  return (
    <Collection name="Sources" rows={rows} href={href} initial={4} newest tableClass="sourceTable" columns={[
      {
        title: "Source", filter: "search", filterLabel: "Sources", standalone: true,
        value: r => [r.id, r.name, r.url, r.preview, ...r.links.map(l => l.thing + " " + l.name)].join(" "),
        sortValue: sourceTitle,
        display: r => <div class="srcIdentity">
          {!locked && <input type="checkbox" aria-label={"Select " + sourceTitle(r)}
            checked={selected.some(s => s.id === r.id)} onChange={() => toggle(r)} />}
          <a class="srcName" href={href(r)}>
            {sourceTitle(r)}
            {r.warning && <span class="srcWarning">{r.warning}</span>}
          </a>
        </div>,
      },
      { title: "Type", filter: true, value: sourceType },
      { title: "Status", filter: true, filterLabel: "statuses", value: r => r.status === "proposed" ? "For review" : r.status === "linked" ? "Linked" : "Saved" },
      {
        title: "Linked work", standalone: true,
        value: r => new Set(r.links.map(l => l.href)).size,
        display: r => {
          const links = Array.from(new Map(r.links.map(l => [l.href, l])).values());
          if (!links.length) return <span class="srcMuted">—</span>;
          return <>
            <a href={links[0]!.href}>{links[0]!.name}</a>
            {links.length > 1 && <a class="srcMuted" href={href(r)}>+{links.length - 1} more</a>}
          </>;
        },
      },
      { title: "Added", value: r => r.created_ms, display: r => stampOf(r.created_ms, zone) },
      { title: "Size", value: r => r.size, display: r => bytes(r.size) },
    ]} />
  );
}

export function Proposals({ rows, address, zone }: { rows: Proposal[]; address: string; zone: string }) {
  if (!rows.length) return <p class="srcMuted">When the Agent organizes material for this Product, its proposals will appear here.</p>;
  return <Collection name="Proposals" rows={rows} href={r => sourceHref(address, r.id)} initial={4} newest tableClass="sourceTable" columns={[
    {
      title: "Proposal", filter: "search", filterLabel: "proposals",
      value: r => [r.name, r.summary, r.id, ...r.questions].join(" "), sortValue: r => r.name,
      display: r => <>{r.name}<span class="srcExcerpt">{r.summary}</span></>,
    },
    { title: "Status", filter: true, filterLabel: "statuses", value: r => r.status === "proposed" ? "For review" : r.status === "applied" ? "Applied" : "Dismissed" },
    { title: "Sources", value: r => r.ids.length },
    { title: "Items", value: r => r.items.length },
    { title: "Created", value: r => r.created_ms, display: r => stampOf(r.created_ms, zone) },
  ]} />;
}

/** Working documents stay versioned in the Product record. Open the same editor used in Settings. */
export function SourceDocuments({ data, line, address, selected }: {
  data: PlaceAt<"product">; line: number | null; address: string; selected: string | null;
}) {
  const { page, frame } = data;
  const product = page.thing.id;
  const can = !frame.banner?.record.read_only;
  const docs = useDocs({ product, line, zone: frame.zone, can, stamp: frame.change });
  const rows = [...page.outcomes, ...page.releases, ...page.features];
  const names = new Map(rows.map(r => [r.id, r.name]));
  const label = (path: string) => names.get(docName(path)) ?? docName(path);
  if (docs.failed) return <p class="err" role="alert">{docs.failed}</p>;
  if (!docs.read) return <p class="fine">Reading…</p>;
  if (selected) {
    const doc = docs.rows.find(r => r.name === selected);
    return <>
      <a class="go" href={sourceHref(address, "docs")}>← Documents and specs</a>
      {doc ? <DocSection key={selected} page="product" name="document" title={label(selected)} product={product}
        line={line} zone={frame.zone} doc={doc} edit={can} again={docs.wrote} />
        : <p role="alert">This document is no longer listed.</p>}
    </>;
  }
  if (!docs.rows.length) return <p class="srcMuted">No working documents yet. Add a draft or a spec as a Source to get started.</p>;
  return <Collection name="Documents and specs" rows={docs.rows} tableClass="sourceTable"
    href={r => sourceHref(address, "docs") + "&doc=" + encodeURIComponent(r.name)} initial={3} newest columns={[
      {
        title: "Document", filter: "search", filterLabel: "documents", value: r => label(r.name) + " " + r.name,
        sortValue: r => label(r.name), display: r => <>{label(r.name)}<span class="srcExcerpt">{r.name}</span></>,
      },
      { title: "Scope", filter: true, filterLabel: "levels", value: r => r.name.startsWith("outcomes/") ? "Outcome"
        : r.name.startsWith("features/") ? "Feature" : r.name.startsWith("releases/") ? "Release" : "Product" },
      { title: "Revision", value: r => r.revision },
      { title: "Changed", value: r => r.changed_ms, display: r => stampOf(r.changed_ms, frame.zone) },
      { title: "Size", value: r => r.bytes, display: r => bytes(r.bytes) },
    ]} />;
}
