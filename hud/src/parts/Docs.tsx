// The documents of a line, as rows that open and close in place: the vision, the way of working (way/), his spec, the
// study, and each thing's own. The list is the kernel's (`spec read` with no name); a row opened is the Doc part,
// which reads the text and, where he may write here, lets him edit it plainly.

import { useEffect, useState } from "preact/hooks";
import { read } from "../api";
import type { DocRef, SpecList } from "../api";
import { stampOf } from "../format";
import { Doc } from "./Doc";
import { Section } from "./Section";
import "./parts.css";
import "./docs.css";

/** A document by a plain title: the ones Provost writes by name, any other by its file's own words. */
export function docName(name: string): string {
  const known: Record<string, string> = { "study.md": "The study", "vision.md": "Vision", "spec.md": "Your spec" };
  if (known[name] !== undefined) return known[name];
  if (name === "way/working.md") return "The way of working";
  const last = (name.split("/").pop() ?? name).replace(/\.md$/, "");
  if (/^[A-Z]+-[0-9]+$/.test(last)) return last;
  const words = last.replace(/[-_]+/g, " ").trim();
  return words === "" ? name : words.charAt(0).toUpperCase() + words.slice(1);
}

/** What kind of document a name is, by the folder the record keeps it in. */
export function docKind(name: string): string {
  if (name.startsWith("way/")) return "the way of working";
  if (name.startsWith("outcomes/")) return "an Outcome's";
  if (name.startsWith("releases/")) return "a Release's";
  if (name.startsWith("features/")) return "a Feature's";
  return "the Product's";
}

/** A thing's own document is shown on that thing's page; the vision under the Product. The rest have no other place. */
export function hasNoOtherPlace(name: string): boolean {
  return name !== "vision.md" && !/^(outcomes|releases|features)\//.test(name);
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
function useDocs(props: ListProps): { rows: DocRef[]; read: boolean; failed: string | null; wrote: () => void } {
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

/**
 * One row: a document by its name, what it is and when it changed. The row itself is the control: choosing it opens
 * the document, drawn whole directly under it with no box or heading of its own; choosing it again closes it.
 * "Edit" stands at the row's right while it is open. Closed while he is editing, his text is kept (hidden) and the
 * row says "not saved".
 */
function Row(props: ListProps & { doc: DocRef; wrote: () => void }) {
  const doc = props.doc;
  // An address that names it (`&doc=way/bars.md`) arrives with it open: a link to one document shows that document.
  const [open, setOpen] = useState(() => typeof window !== "undefined" && new URLSearchParams(window.location.search).get("doc") === doc.name);
  const [editing, setEditing] = useState(false);
  const [asked, setAsked] = useState(0);
  const kept = !open && editing;
  return (
    <div class={open ? "vd open" : "vd"} data-doc={doc.name}>
      <div class="vdh">
        <button type="button" class="vdw" aria-expanded={open} title={open ? "Close it" : "Open it"} onClick={() => setOpen(!open)}>
          <span class="chev" aria-hidden="true">
            {open ? "▾" : "▸"}
          </span>
          <b>{docName(doc.name)}</b>
          <span class="file">
            {doc.name}
            {docName(doc.name).toLowerCase() !== docKind(doc.name) && <> &middot; {docKind(doc.name)}</>} &middot; changed {stampOf(doc.changed_ms, props.zone).slice(0, 5)}
          </span>
          {kept && <span class="unsaved">not saved</span>}
        </button>
        {open && props.can && !editing && (
          <button class="lnk docedit" type="button" onClick={() => setAsked((n) => n + 1)}>
            Edit
          </button>
        )}
      </div>
      {(open || kept) && (
        <div class="in" hidden={!open}>
          <Doc product={props.product} doc={doc} line={props.line} zone={props.zone} edit={props.can} again={props.wrote} bare askEdit={asked} onEditing={setEditing} />
        </div>
      )}
    </div>
  );
}

/** The list inside the Section: read only once the Section is open; `listed` is told what it lists. */
function Listed(props: ListProps & { listed: (rows: DocRef[]) => void }) {
  const list = useDocs(props);
  const names = list.read ? list.rows.map((doc) => doc.name).join("\n") : null;
  useEffect(() => {
    if (list.read) props.listed(list.rows);
  }, [names]);
  return (
    <div class="docs" id="documents">
      {list.failed !== null && (
        <p class="err" role="alert">
          The documents could not be listed: {list.failed}
        </p>
      )}
      {list.failed === null && !list.read && <p class="fine">Reading&hellip;</p>}
      {list.failed === null && list.read && list.rows.length === 0 && <p class="fine">{props.none ?? "There is none."}</p>}
      {list.rows.map((doc) => (
        <Row key={doc.name} {...props} doc={doc} wrote={list.wrote} />
      ))}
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

/** What the Section says of itself until its list is read: true of any Product, and no promise of how many. */
const NOTE = "those with no page of their own";

/**
 * "Other documents", a plain Section (item 262): the documents that have no other place (the way of working, his
 * spec, the study), listed by name with what each is and when it changed. Choosing one opens it, drawn; choosing it
 * again closes it; closing the Section closes the list. Nothing is read until the Section is open: until then its
 * fact says what kind of thing is in it (`note`), and from then on what is in it: the documents by name where they
 * are few, else how many.
 */
export function OtherDocs(props: ListProps & { page: string; first?: boolean; name?: string; title?: string; note?: string }) {
  const [rows, setRows] = useState<DocRef[] | null>(null);
  const fact = rows !== null ? docsFact(rows) : (props.note ?? NOTE);
  return (
    <Section page={props.page} name={props.name ?? "other-documents"} title={props.title ?? "Other documents"} fact={fact} first={props.first}>
      {() => <Listed {...props} listed={setRows} />}
    </Section>
  );
}
