// A document list loads metadata only. Each document has an address of its own.
import { useEffect, useState } from "preact/hooks";
import { read } from "../api";
import type { DocRef, SpecList } from "../api";
import { stampOf } from "../format";
import { withLine } from "../router";
import { DocSection } from "./Doc";
import { Section } from "./Section";
import "./parts.css";
import "./docs.css";

/** A document by a plain title: the ones Provost writes by name, any other by its file's own words. */
export function docName(name: string): string {
  const known: Record<string, string> = { "study.md": "The study", "spec.md": "Specification" };
  if (known[name] !== undefined) return known[name];
  if (name === "way/working.md") return "The way of working";
  if (name.endsWith("/spec.md")) return name.split("/").at(-2)!;
  const last = (name.split("/").pop() ?? name).replace(/\.md$/, "");
  if (/^[A-Z]+-[0-9]+$/.test(last)) return last;
  const words = last.replace(/[-_]+/g, " ").trim();
  return words === "" ? name : words.charAt(0).toUpperCase() + words.slice(1);
}

/** What kind of document a name is, by the folder the record keeps it in. */
export function docKind(name: string): string {
  if (name.startsWith("way/")) return "the way of working";
  if (name.startsWith("tasks/")) return "a Task's";
  if (name.startsWith("outcomes/")) return "an Outcome's";
  if (name.startsWith("releases/")) return "a Release's";
  if (name.startsWith("features/")) return "a Feature's";
  return "the Product's";
}

/** A thing's own document is shown on that thing's page; the specification under the Product. The rest have no other place. */
export function hasNoOtherPlace(name: string): boolean {
  return name !== "spec.md" && !/^(outcomes|releases|features|tasks)\//.test(name);
}

/** What a list of documents is given. */
interface ListProps {
  product: string;
  line: number | null;
  zone: string;
  /** Whether he may edit here. */
  can: boolean;
  /** Which documents are listed; all of them when left out. */
  only?: (name: string) => boolean;
  /** Said when there is none; with nothing to say, nothing is drawn. */
  none?: string;
  /** A change number or the like: the list is read again when it differs. */
  stamp?: number | string | null;
}

/** The kernel's list of a line's documents, read again when `stamp` differs or he wrote one. */
export function useDocs(props: ListProps): { rows: DocRef[]; read: boolean; failed: string | null; wrote: () => void } {
  const [docs, setDocs] = useState<DocRef[] | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [wrote, setWrote] = useState(0);

  useEffect(() => {
    let current = true;
    read<SpecList>("spec/read", { product: props.product, line: props.line }).then(
      (answer) => {
        if (!current) return;
        setDocs(answer.docs);
        setFailed(null);
      },
      (error: unknown) => {
        if (current) setFailed(error instanceof Error ? error.message : String(error));
      },
    );
    return () => {
      current = false;
    };
  }, [props.product, props.line, props.stamp, wrote]);

  return { rows: (docs ?? []).filter((doc) => props.only?.(doc.name) ?? true), read: docs !== null, failed, wrote: () => setWrote((n) => n + 1) };
}

/** Keep the selected line in both the list and individual document links. */
export function documentHref(product: string, line: number | null, name?: string): string {
  const base = "/p/" + encodeURIComponent(product) + "/configure?tab=documents";
  const href = name ? base + "&doc=" + encodeURIComponent(name) : base;
  return line === null ? href : withLine(href, { v: line });
}

function Row(props: { doc: DocRef; product: string; line: number | null; zone: string }) {
  const doc = props.doc;
  return (
    <div class="vd" data-doc={doc.name}>
      <a class="vdw" href={documentHref(props.product, props.line, doc.name)}>
        <b>{docName(doc.name)}</b>
        <span class="file">
          {doc.name}
          {docName(doc.name).toLowerCase() !== docKind(doc.name) && <> &middot; {docKind(doc.name)}</>} &middot; changed {stampOf(doc.changed_ms, props.zone).slice(0, 5)}
        </span>
      </a>
    </div>
  );
}

/** More documents than this and the Section's fact is how many; up to it, their names. */
const NAMED_MOST = 3;

/** The one short fact of a list of documents: their names where they are few, else how many; "none" for none. */
export function docsFact(rows: DocRef[]): string {
  if (rows.length === 0) return "none";
  return rows.length <= NAMED_MOST ? rows.map((doc) => docName(doc.name)).join(", ") : String(rows.length);
}

/** A selected file is read only if it belongs to the visible list. */
export function OtherDocs(props: ListProps & { page: string; name?: string; title?: string; selected?: string | null }) {
  const list = useDocs(props);
  const error = list.failed && <p class="err" role="alert">The documents could not be listed: {list.failed}</p>;
  const loading = !list.read && !list.failed && <p class="fine">Reading&hellip;</p>;
  if (props.selected) {
    const doc = list.rows.find((row) => row.name === props.selected);
    return (
      <>
        {error}
        {loading}
        {doc ? (
          <DocSection key={doc.name} page={props.page} name="document" title={docName(doc.name)} product={props.product} line={props.line} zone={props.zone} doc={doc} edit={props.can} again={list.wrote} />
        ) : list.read && <p class="fine">This document is no longer listed.</p>}
      </>
    );
  }
  return (
    <Section page={props.page} name={props.name ?? "other-documents"} title={props.title ?? "Other documents"} fact={list.read ? docsFact(list.rows) : null}>
      <div class="docs" id="documents">
        {error}
        {loading}
        {list.read && list.rows.length === 0 && <p class="fine">{props.none ?? "There is none."}</p>}
        {list.rows.map((doc) => <Row key={doc.name} doc={doc} product={props.product} line={props.line} zone={props.zone} />)}
      </div>
    </Section>
  );
}
