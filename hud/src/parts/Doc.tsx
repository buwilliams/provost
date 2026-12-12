// A document of the Product: read from the kernel and shown. A Markdown document (a name ending ".md") is drawn as
// what it says, headings and lists and tables, by Markdown.tsx; any other is the text it is, in a pre-wrapped
// block. Neither is ever given to the page as HTML. His edit is of the source. Where `edit` is given he may change it plainly: his text is
// written at once, whole, with the revision this page showed. If the document moved meanwhile the
// kernel refuses; both texts are shown and he saves again, and then his stands.

import { useEffect, useRef, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { DocRef, SpecRead } from "../api";
import { stampOf } from "../format";
import { Markdown, isMarkdown } from "./Markdown";
import { Section, useHold } from "./Section";
import "./parts.css";
import "./docs.css";

type Text = { state: "reading" } | { state: "read"; doc: DocRef; text: string } | { state: "failed"; why: string };

/** His edit, open: his text, and the kernel's when the document moved under him. */
interface Editing {
  text: string;
  /** The revision his save replaces. */
  revision: number;
  /** The document as it stands now, when a save was refused as stale. */
  theirs: { revision: number; text: string } | null;
}

/** A Markdown document drawn: a very long one to its beginning, and whole when he asks. Another text starts from its beginning again. */
function Drawn(props: { text: string }) {
  const [whole, setWhole] = useState<string | null>(null);
  return (
    <Markdown
      text={props.text}
      whole={whole === props.text}
      more={
        <button class="go" type="button" onClick={() => setWhole(props.text)}>
          Show the whole document
        </button>
      }
    />
  );
}

/** The one short fact of a document's Section: its file and the day it changed ("vision.md · changed 03-19"). */
export function docFact(doc: DocRef, zone: string): string {
  return doc.name + " \u00b7 changed " + stampOf(doc.changed_ms, zone).slice(0, 5);
}

/**
 * A document as a Section (item 262): the header line names it and says its file and when it changed; open, the
 * document is shown whole, at the page's width, with no scrolling box around it. "Edit" stands at the header's
 * right while it is open. Closed, nothing is read. A thing with no document has the Section too, saying "none
 * written yet": its screen is never left blank, and where a document would be is where he looks for it.
 * `page` and `name` are what the Section remembers by; `title` is "Vision" on a Product and "Its document" elsewhere.
 */
export function DocSection(props: { page: string; name: string; title: string; first?: boolean; product: string; doc: DocRef | null; line: number | null; zone: string; edit?: boolean; again?: () => void }) {
  const [asked, setAsked] = useState(0);
  const [editing, setEditing] = useState(false);
  const doc = props.doc;
  if (doc === null) {
    return (
      <Section page={props.page} name={props.name} title={props.title} first={props.first} fact="none written yet">
        <p class="fine nodoc">No document is written for it yet.</p>
      </Section>
    );
  }
  return (
    <Section
      page={props.page}
      name={props.name}
      title={props.title}
      first={props.first}
      initiallyOpen={props.page==="feature"?true:undefined}
      fact={<span title={"revision " + doc.revision + ", changed " + stampOf(doc.changed_ms, props.zone)}>{docFact(doc, props.zone)}</span>}
      right={
        props.edit === true && !editing ? (
          <button class="lnk docedit" type="button" onClick={() => setAsked((n) => n + 1)}>
            Edit
          </button>
        ) : undefined
      }
    >
      {() => <Doc product={props.product} doc={doc} line={props.line} zone={props.zone} edit={props.edit} again={props.again} bare askEdit={asked} onEditing={setEditing} />}
    </Section>
  );
}

/**
 * The document, read and shown. As it stands alone (a row of a list of documents, opened) it carries its own small
 * head: its file, its revision, when it changed, and "Edit". `bare`: the body only, for a Section whose header says
 * those; then `askEdit` (a count that goes up at each press of the Section's "Edit") opens the edit, and
 * `onEditing` is told while it is open.
 */
export function Doc(props: { product: string; doc: DocRef | null; line: number | null; zone: string; edit?: boolean; again?: () => void; bare?: boolean; askEdit?: number; onEditing?: (editing: boolean) => void }) {
  const doc = props.doc;
  const name = doc?.name ?? null;
  const revision = doc?.revision ?? null;
  const [text, setText] = useState<Text>({ state: "reading" });
  const [saved, setSaved] = useState(0);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);

  // Read again when the document is another one, has a new revision, or he saved it; an answer that comes late is dropped.
  useEffect(() => {
    if (name === null) return;
    let current = true;
    if (saved === 0) setText({ state: "reading" });
    read<SpecRead>("spec/read", { product: props.product, name, line: props.line }).then(
      (answer) => {
        if (current) setText({ state: "read", doc: answer.doc, text: answer.text });
      },
      (error: unknown) => {
        if (current) setText({ state: "failed", why: error instanceof Error ? error.message : String(error) });
      },
    );
    return () => {
      current = false;
    };
  }, [props.product, props.line, name, revision, saved]);

  // The Section's "Edit" was pressed since this was drawn: the edit opens once the text is read.
  const askEdit = props.askEdit ?? 0;
  const answered = useRef(askEdit);
  useEffect(() => {
    if (askEdit === answered.current || text.state !== "read" || doc === null) return;
    answered.current = askEdit;
    if (props.edit === true && editing === null) setEditing({ text: text.text, revision: Math.max(text.doc.revision, doc.revision), theirs: null });
  }, [askEdit, text]);
  const isEditing = editing !== null;
  // His text, not saved: a Section around this keeps it when he closes the Section.
  useHold(isEditing);
  useEffect(() => {
    props.onEditing?.(isEditing);
  }, [isEditing]);

  if (doc === null || name === null) return null;
  // What was read with the text is the newest this page knows; the page's own row may be a revision behind just after his save.
  const shown = text.state === "read" && text.doc.name === doc.name && text.doc.revision >= doc.revision ? text.doc : doc;

  async function save(): Promise<void> {
    if (editing === null || busy) return;
    setBusy(true);
    setRefused(null);
    try {
      await change("spec/write", { product: props.product, name, text: editing.text, revision: editing.revision, ...(props.line !== null ? { line: props.line } : {}) });
      setEditing(null);
      setSaved((n) => n + 1);
      props.again?.();
    } catch (error) {
      if (error instanceof ApiError && error.code === "not_signed_in") return;
      if (error instanceof ApiError && error.code === "stale") {
        // The document moved while he wrote. Nothing of his is lost: his text stays in the box, beside the text as it stands.
        try {
          const now = await read<SpecRead>("spec/read", { product: props.product, name, line: props.line });
          setEditing({ text: editing.text, revision: now.doc.revision, theirs: { revision: now.doc.revision, text: now.text } });
        } catch (failure) {
          setRefused("The document changed while you were editing it, and it could not be read again: " + (failure instanceof Error ? failure.message : String(failure)));
        }
      } else {
        setRefused("It was not written: " + (error instanceof Error ? error.message : String(error)));
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <div class={props.bare === true ? "docblock bare" : "card docblock"}>
      {props.bare !== true && (
        <div class="fh">
          <b>Its document</b>
          <span class="nm">{shown.name}</span>
          <span class="n">
            revision {shown.revision} &middot; changed {stampOf(shown.changed_ms, props.zone)}
          </span>
          {props.edit === true && editing === null && text.state === "read" && (
            <button class="lnk docedit" type="button" onClick={() => setEditing({ text: text.text, revision: shown.revision, theirs: null })}>
              Edit
            </button>
          )}
        </div>
      )}
      {text.state === "reading" && <p class="fine">Reading&hellip;</p>}
      {text.state === "failed" && (
        <p class="err" role="alert">
          The document could not be read: {text.why}
        </p>
      )}
      {text.state === "read" && editing === null && (isMarkdown(name) ? <Drawn text={text.text} /> : <pre class="doc">{text.text}</pre>)}
      {editing !== null && (
        <form
          class="docform"
          onSubmit={(event) => {
            event.preventDefault();
            void save();
          }}
        >
          {editing.theirs !== null && (
            <p class="err" role="alert">
              This document was changed while you were editing it; it is at revision {editing.theirs.revision} now. Nothing of yours is lost. Both texts are here: yours first, then the text as it stands. Save again and yours stands.
            </p>
          )}
          <textarea class="ta doc" aria-label={"Text of " + name} rows={14} value={editing.text} onInput={(e) => setEditing({ ...editing, text: e.currentTarget.value })} />
          {editing.theirs !== null && (
            <>
              <div class="fh theirs">
                <b>As it stands</b>
                <span class="n">revision {editing.theirs.revision}</span>
              </div>
              <pre class="doc theirs">{editing.theirs.text}</pre>
            </>
          )}
          <div class="btns">
            <button class="btn p sm" type="submit" disabled={busy}>
              {editing.theirs !== null ? "Save mine again" : "Save"}
            </button>
            <button
              class="btn sm"
              type="button"
              disabled={busy}
              onClick={() => {
                setEditing(null);
                setRefused(null);
              }}
            >
              Cancel
            </button>
            <span class="fine">Written at once, as yours, as revision {editing.revision + 1}.</span>
          </div>
          {refused !== null && (
            <p class="err" role="alert">
              {refused}
            </p>
          )}
        </form>
      )}
    </div>
  );
}
