// Each settings screen or record editor has a direct address. The Product owns the tabs.

import type { ComponentChildren } from "preact";
import { useContext, useEffect, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { ChangeBody, Configure, FeatureRow, Id, ReleaseRow, StandingBody, StandingRow } from "../api";
import { useTellOpenRow } from "../frame/about";
import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { railHref } from "../frame/detailLinks";
import { ProfileEditor, useSourceDropHold } from "../frame/Drafts";
import { ProfilePicker } from "../parts/ProfilePicker";
import { go, isRecordTab, pageUnder, productTab, replace, withLine } from "../router";
import type { PageDef, PageProps } from "../frame/page";
import { lineOf, variationInView } from "../frame/page";
import { approx, money, stampOf } from "../format";
import { askThingPreview, deleteThing, deleteThingWords, thingPreviewWords, type ThingDeletePreview } from "../parts/Delete";
import { docName, documentHref, OtherDocs, useDocs } from "../parts/Docs";
import { NewThing, useNew } from "../parts/NewThing";
import { oneLine } from "../parts/question";
import { BUDGET, GivenOwn, releaseBudgetEdit } from "../parts/Budget";
import { Collection } from "../parts/Collection";
import "./configureBudget.css";
import { openTalk, Tell } from "../parts/tell";
import { Section, Settled, useAskedFor } from "../parts/Section";
import "../parts/making.css";
import "./sections-c.css";
import "./recordEditor.css";
import { tilded } from "../parts/Approx";

const PAGE = "configure";

type TabKey = "budget" | "outcomes" | "releases" | "features" | "tasks" | "stands" | "documents" | "agent";

/** The router resolves old list URLs before drawing this page. */
export function tabOf(address: string): TabKey {
  const asked = new URLSearchParams(address.split("?")[1]?.split("#")[0]).get("tab");
  return isRecordTab(asked) || asked === "stands" || asked === "documents" || asked === "agent" ? asked : "budget";
}

type Ended = "done" | "stale" | "refused";

interface Acts {
  busy: boolean;
  /** What the kernel said of the last change it did not take; null when it took it. */
  said: string | null;
  say(words: string | null): void;
  /** Send one change of his (or a few, in order), then read the page again. */
  run(what: () => Promise<unknown>): Promise<Ended>;
}

/**
 * One change at a time. Taken, the page is read again. Refused, the kernel's words are shown and the row stays open.
 * A stale refusal means the row moved since this page read it: nothing was changed, and the page is read again.
 */
function useActs(again: () => void): Acts {
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState<string | null>(null);

  async function run(what: () => Promise<unknown>): Promise<Ended> {
    if (busy) return "refused";
    setBusy(true);
    setSaid(null);
    try {
      await what();
      again();
      return "done";
    } catch (failure) {
      if (failure instanceof ApiError && failure.code === "stale") {
        setSaid("That row moved since this page read it, so nothing was changed. It is read again here: look, then change it. (" + failure.message + ")");
        again();
        return "stale";
      }
      setSaid(failure instanceof ApiError ? "Provost did not take it: " + failure.message : String(failure));
      return "refused";
    } finally {
      setBusy(false);
    }
  }

  return { busy, said, say: setSaid, run };
}

function Said(props: { acts: Acts }) {
  if (props.acts.said === null) return null;
  return (
    <p class="err" role="alert">
      {props.acts.said}
    </p>
  );
}

/** A quiet act in a row: Change, Save, Cancel, Set aside, Lift. */
function Lnk(props: { press: () => void; disabled?: boolean; children: ComponentChildren }) {
  return (
    <button class="btn sm lnk" type="button" disabled={props.disabled} onClick={props.press}>
      {props.children}
    </button>
  );
}

const UNSET = <span class="unset">not set</span>;

interface TabProps {
  line: number | null;
  data: Configure;
  acts: Acts;
  /** False where the Product can only be read here: nothing opens. */
  can: boolean;
  again: () => void;
  locked?: ComponentChildren;
}

function configureHref(props: TabProps, tab: TabKey) {
  const { product, frame } = props.data;
  const base = withLine(frame.banner?.product.href ?? "/p/" + encodeURIComponent(product.id), { v: props.line });
  return productTab(pageUnder(base, "configure"), tab);
}

// ---- budget and dates ----

type Release = Configure["releases"][number];

/** The figure in a Release's SPENT column: beside a cap, what counts against that cap, as the Product's page
 *  draws it; with no cap, what was spent in its own dates. */
export function releaseSpent(row: ReleaseRow): string {
  if (row.cap_cents !== null && row.spent_whole_cents !== null) return money(row.spent_whole_cents);
  return row.spent_cents !== null ? money(row.spent_cents) : "";
}

/** The amount a cap applies to can differ from the amount spent during the Release. */
export function releaseNote(row: ReleaseRow): string {
  if (row.cap_cents !== null && row.spent_whole_cents !== null) {
    const during = row.spent_cents !== null && row.spent_cents !== row.spent_whole_cents ? " · " + money(row.spent_cents) + " during this Release" : "";
    return (row.state === "met" ? "Total when met" : "Total against budget") + during;
  }
  return row.spent_cents !== null ? "Spent during this Release" : "";
}

function releaseState(row: ReleaseRow) {
  if (row.state === "met") return "Met";
  if (row.state === "dropped") return "Dropped";
  return row.current ? "Current" : "Open";
}

/** Keep the edits and the Agent focused on this Release, including on a variation. */
function ReleaseBoxes(props: { product: string; line: number | null; row: Release; acts: Acts; close: () => void }) {
  const row = props.row;
  useTellOpenRow({ id: row.id, name: row.name });
  const capWas = row.cap_cents !== null ? (row.cap_cents / 100).toFixed(2) : "";
  const [starts, setStarts] = useState(row.starts ?? "");
  const [due, setDue] = useState(row.due ?? "");
  const [cap, setCap] = useState(capWas);
  useSourceDropHold(starts !== (row.starts ?? "") || due !== (row.due ?? "") || cap !== capWas);

  async function save(): Promise<void> {
    const edit = releaseBudgetEdit(props.product, props.line, row, { starts, due, cap });
    if (!edit) return props.close();
    if ("error" in edit) return props.acts.say(edit.error);
    const ended = await props.acts.run(edit.send);
    if (ended !== "refused") props.close();
  }

  return (
    <tr class="ed">
      <td colSpan={7}>
        <form class="releaseEdit" aria-label={"Budget and dates for " + row.id} onSubmit={(event) => { event.preventDefault(); void save(); }}>
          <b>{row.id} · {row.name}</b>
          <label>
            Start
            <input type="date" aria-label={"Start of " + row.id} value={starts} onInput={(e) => setStarts(e.currentTarget.value)} />
          </label>
          <label>
            Due
            <input type="date" aria-label={"Due date of " + row.id} value={due} onInput={(e) => setDue(e.currentTarget.value)} />
          </label>
          <label>
            Budget ($)
            <input aria-label={"Budget of " + row.id + ", in dollars"} value={cap} onInput={(e) => setCap(e.currentTarget.value)} inputMode="decimal" autocomplete="off" />
          </label>
          <span class="tools">
            <button class="btn sm" type="submit" disabled={props.acts.busy}>Save</button>
            <button class="btn sm" type="button" onClick={props.close} disabled={props.acts.busy}>Cancel</button>
          </span>
          <small>Clear a field to remove its value.</small>
        </form>
      </td>
    </tr>
  );
}

/** The Section consumes #budget once and opens the same editor as the button. */
function ProductBudget(props: TabProps & { editing: boolean; edit?: () => void; close: () => void }) {
  const { product, budget, frame } = props.data;
  useAskedFor(() => {
    if (props.can) props.edit?.();
  });
  const spent = budget.spent;
  const own = frame.banner?.product_cap ?? null;
  const near = own?.nearest ? { ...own, release: "Product" } : spent.nearest_cap;
  const dates = budget.starts && budget.due ? budget.starts + " to " + budget.due : budget.starts ? "From " + budget.starts : budget.due ? "Due " + budget.due : "Not set";
  return (
    <>
      {props.locked}
      <dl class="budgetOverview">
        <div>
          <dt>Product budget</dt>
          <dd>{own ? money(own.cap_cents) : "Not set"}</dd>
          {budget.cap_cents !== null && <dd>{budget.capped.join(", ") || "Release"} budget · {money(budget.cap_cents)}</dd>}
        </div>
        <div>
          <dt>Spent</dt>
          <dd>{tilded(approx(money(spent.total_cents), spent.approx))}</dd>
          {spent.figure_as_of_ms !== null && spent.figure_cents !== null && <dd>{money(spent.figure_cents)} reported {stampOf(spent.figure_as_of_ms, frame.zone)}</dd>}
        </div>
        <div>
          <dt>Release dates</dt>
          <dd>{dates}</dd>
        </div>
      </dl>
      {near && (
        <p class={near.room_cents > 0 ? "budgetRoom" : "budgetRoom loud"}>
          {near.room_cents > 0 ? money(near.room_cents) + " left before work pauses" : "Budget reached"} · {near.release} · {money(near.cap_cents)}
        </p>
      )}
      {props.can && props.editing && (
        <GivenOwn product={product.id} line={props.line} cap={own} again={props.again} close={props.close} />
      )}
    </>
  );
}

function Budget(props: TabProps & { setting: string | null }) {
  const rail = useContext(InDetailsRail);
  const { product, releases, frame } = props.data;
  const [open, setOpen] = useState<Id | null>(null);
  const { line } = props;
  const add = useNew({ product: product.id, productName: product.name, kind: "release", line, locked: !props.can, again: props.again });
  const base = withLine(frame.banner?.product.href ?? "/p/" + encodeURIComponent(product.id), { v: line });
  const releaseHref = (row: Release) => withLine(row.href, { v: line });
  const here = configureHref(props, "budget");
  function edit(id: Id) {
    props.acts.say(null);
    setOpen(id);
  }

  if (rail && props.setting === "release") return props.can
    ? <NewThing kind="release" product={product.id} productName={product.name} line={line}
      close={() => replace(here)} made={() => { props.again(); replace(here); }} />
    : <>{props.locked}</>;
  if (rail && props.setting === "product") return (
    <Section page={PAGE} name="product" id={BUDGET} title="Product">
      <ProductBudget {...props} editing close={() => replace(here)} />
    </Section>
  );
  return (
    <>
      <Section page={PAGE} name="product" id={BUDGET} title="Product" right={!rail && props.can ? (
        <>
          <a class="btn sm" href={pageUnder(base, "cost")}>Update spending</a>
          {open !== "product" && (
            <button class="btn sm" type="button" disabled={props.acts.busy} onClick={() => edit("product")}>
              {frame.banner?.product_cap ? "Change budget" : "Set budget"}
            </button>
          )}
        </>
      ) : null}>
        <ProductBudget {...props} editing={open === "product"}
          edit={() => rail ? replace(here + "&setting=product") : edit("product")}
          close={() => setOpen((current) => current === "product" ? null : current)} />
      </Section>
      {rail && props.can && <div class="detailGroup">
        <DetailRow label={frame.banner?.product_cap ? "Change Product budget" : "Set Product budget"} href={here + "&setting=product"} />
        <DetailRow label="Update spending" href={pageUnder(base, "cost")} />
        <DetailRow label="Add Release" href={here + "&setting=release"} />
      </div>}
      <Section page={PAGE} name="by-release" title="Releases" bare right={!rail && add.button}>
        {!rail && props.can && add.form}
        <Said acts={props.acts} />
        {releases.length === 0 ? <p class="fine">No Releases yet.</p> : (
          <Collection<Release>
            name="Release budgets and dates"
            tableClass="budgetGrid"
            rows={releases}
            href={releaseHref}
            railRow={row => <DetailRow label={row.name} href={railHref(releaseHref(row), "budget")}
              note={[row.id, releaseState(row), row.cap_cents !== null && money(row.cap_cents) + " budget",
                releaseSpent(row) && releaseSpent(row) + " spent", row.starts && "Starts " + row.starts,
                row.due && "Due " + row.due].filter(Boolean).join(" · ")} />}
            columns={[
              { title: "Key", value: (r) => r.id },
              { title: "Release", value: (r) => r.name },
              { title: "Start", value: (r) => r.starts ?? "" },
              { title: "Due", value: (r) => r.due ?? "" },
              { title: "Budget", value: (r) => r.cap_cents ?? -1 },
              { title: "Spent", value: (r) => r.spent_whole_cents ?? r.spent_cents ?? -1 },
              { title: "State", value: releaseState },
            ]}
            renderRow={(row) => {
              const editable = props.can && row.state !== "dropped";
              if (editable && open === row.id) return <ReleaseBoxes key={row.id} product={product.id} line={line} row={row} acts={props.acts} close={() => setOpen(null)} />;
              return (
                <tr class="lk" key={row.id}>
                  <td data-name="Key" class="id"><a href={releaseHref(row)}>{row.id}</a></td>
                  <td data-name="Release">{row.name}</td>
                  <td data-name="Start">{row.starts ?? "—"}</td>
                  <td data-name="Due">{row.due ?? "—"}</td>
                  <td data-name="Budget">{row.cap_cents !== null ? money(row.cap_cents) : "—"}</td>
                  <td data-name="Spent" title={releaseNote(row)}>{releaseSpent(row) || "—"}</td>
                  <td data-name="State">
                    <span class="budgetState">
                      <span class="badge" data-value={row.state}>{releaseState(row)}</span>
                      {editable && (
                        <button class="btn sm" type="button" aria-label={"Change budget and dates for " + row.id} disabled={props.acts.busy} onClick={() => edit(row.id)}>
                          Change
                        </button>
                      )}
                    </span>
                  </td>
                </tr>
              );
            }}
          />
        )}
      </Section>
    </>
  );
}

// ---- Outcomes, Releases, Features, Tasks ----

interface EditableRecord {
  id: Id;
  name: string;
  href: string;
  rev: number;
  gone: boolean;
  fixed: boolean;
  feature: FeatureRow | null;
}

/** Only a record of the requested kind can be changed here. The lists live on the Product. */
function recordOf(data: Configure, tab: TabKey, id: Id | null): EditableRecord | undefined {
  if (tab === "outcomes") {
    const row = data.outcomes.find(row => row.id === id);
    return row && { ...row, gone: false, fixed: row.achieved, feature: null };
  }
  if (tab === "releases") {
    const row = data.releases.find(row => row.id === id);
    return row && { ...row, gone: row.state === "dropped", fixed: row.state === "met", feature: null };
  }
  if (tab === "features") {
    const row = data.features.find(row => row.id === id);
    return row && { ...row, gone: row.status === "dropped", fixed: row.status === "done", feature: row };
  }
  if (tab === "tasks") {
    const row = data.tasks.find(row => row.id === id);
    return row && { ...row, gone: row.state === "dropped", fixed: row.state === "finished", feature: null };
  }
}

function DeletionReview({ product, row, line, detail, list, acts }: {
  product: string; row: EditableRecord; line: number | null; detail: string; list: string; acts: Acts;
}) {
  const rail = useContext(InDetailsRail);
  const [preview, setPreview] = useState<string | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    const input = { product, thing: row.id, preview: true, ...(line !== null ? { line } : {}) };
    void change<ThingDeletePreview>("delete", input).then(result => {
      if (!current) return;
      if (!result.preview || result.id !== row.id || !result.removes.thing) throw new Error("Could not verify the record.");
      setPreview(thingPreviewWords(result));
    }).catch(err => { if (current) setError(String(err)); });
    return () => { current = false; };
  }, [product, row.id, line]);
  async function confirm() {
    if (preview === null || acts.busy) return;
    if (await acts.run(() => deleteThing(product, row.id, line)) === "done") replace(list);
  }
  return (
    <div class="card recordEditor">
      <h1>Delete {row.id} · {row.name}</h1>
      <p>{deleteThingWords(row.id)}</p>
      {preview && <p>{preview}</p>}
      {error && <p role="alert">{error}</p>}
      <Said acts={acts} />
      <div class={rail ? "detailActions" : "editorButtons"}>
        <button type="button" class="btn" disabled={acts.busy} onClick={() => replace(detail)}>Cancel</button>
        <button type="button" class="btn delete" disabled={acts.busy || preview === null} onClick={() => void confirm()}>Yes, delete {row.id}</button>
      </div>
    </div>
  );
}

function EditRecord(props: TabProps & { tab: TabKey; record: string | null; deleting: boolean }) {
  const rail = useContext(InDetailsRail);
  const row = recordOf(props.data, props.tab, props.record);
  useTellOpenRow(row ? { id: row.id, name: row.name } : null);
  const { line } = props;
  const list = productTab(withLine("/p/" + encodeURIComponent(props.data.product.id), { v: line }), props.tab);
  const detail = row ? withLine(row.href, { v: line }) : list;
  if (row && props.can && props.deleting) {
    return <DeletionReview key={[props.data.product.id, line, row.id, row.rev].join("/")} product={props.data.product.id}
      row={row} line={line} detail={detail} list={list} acts={props.acts} />;
  }
  if (!row || row.gone || !props.can) {
    return (
      <>
        <div class="overviewHead">
          <h1>{row ? row.id + " · " + row.name : "Record unavailable"}</h1>
          {!rail && <div class="tools"><a class="btn sm" href={detail}>Back to {row?.id ?? props.tab}</a></div>}
        </div>
        {!row ? <p>This record is no longer available here.</p> : row.gone ? <p>This record was set aside.</p> : props.locked}
      </>
    );
  }
  return (
    <>
      <div class="overviewHead"><h1>Change {row.id}</h1></div>
      <RecordEditor key={line + "/" + row.id} data={props.data} acts={props.acts} line={line} row={row} detail={detail} list={list} />
    </>
  );
}

const NONE = "";

/** A Feature's place as he picked it against where it is: what `move` is to change, or null when nothing moved. */
function moveOf(feature: FeatureRow, outcome: string, release: string): { outcome?: Id; release?: Id; clear?: string[] } | null {
  const body: { outcome?: Id; release?: Id; clear?: string[] } = {};
  const clear: string[] = [];
  if (outcome !== (feature.outcome ?? NONE)) {
    if (outcome === NONE) clear.push("outcome");
    else body.outcome = outcome;
  }
  if (release !== (feature.release ?? NONE)) {
    if (release === NONE) clear.push("release");
    else body.release = release;
  }
  if (clear.length > 0) body.clear = clear;
  return Object.keys(body).length > 0 ? body : null;
}

function focusRecordControl(control: HTMLElement | null) {
  control?.focus();
}

function RecordEditor({ data, acts, line, row, detail, list }: {
  data: Configure;
  acts: Acts;
  line: number | null;
  row: EditableRecord;
  detail: string;
  list: string;
}) {
  const rail = useContext(InDetailsRail);
  const product = data.product.id;
  const target = { product, thing: row.id, ...(line !== null ? { line } : {}) };
  const [revision, setRevision] = useState(row.rev);
  const [name, setName] = useState(row.name);
  const [words, setWords] = useState("");
  const [outcome, setOutcome] = useState(row.feature?.outcome ?? NONE);
  const [release, setRelease] = useState(row.feature?.release ?? NONE);
  const [confirm, setConfirm] = useState<"drop" | "delete" | null>(null);
  const [preview, setPreview] = useState<string | null>(null);
  // A live update must neither erase a draft nor let it overwrite a newer record.
  const stale = row.rev !== revision;
  useSourceDropHold(name !== row.name || !!words || !!(row.feature && moveOf(row.feature, outcome, release)));

  function reload() {
    acts.say(null);
    setConfirm(null);
    setName(row.name);
    setWords("");
    setOutcome(row.feature?.outcome ?? NONE);
    setRelease(row.feature?.release ?? NONE);
    setRevision(row.rev);
  }

  async function save(): Promise<void> {
    if (name.trim() === "") return acts.say("It needs a name.");
    const named: ChangeBody = { ...target, rev: row.rev };
    if (name.trim() !== row.name) named.name = name.trim();
    if (words.trim() !== "") named.text = words;
    const changed = named.name !== undefined || named.text !== undefined;
    const moved = row.feature && !row.fixed ? moveOf(row.feature, outcome, release) : null;
    if (!changed && !moved) return replace(detail);
    const ended = await acts.run(async () => {
      if (changed) await change("change", named);
      // The rename already checked the revision and advanced it.
      if (moved) await change("move", { ...target, ...moved, ...(changed ? {} : { rev: row.rev }) });
    });
    if (ended === "done") replace(detail);
  }

  async function resume(): Promise<void> {
    const ended = await acts.run(() => change("change", { ...target, state: "building", rev: row.rev }));
    if (ended === "done") replace(detail);
  }

  async function askDelete(): Promise<void> {
    setConfirm("delete");
    setPreview(null);
    setPreview(await askThingPreview(product, row.id, line));
  }

  async function remove(): Promise<void> {
    if (!confirm) return;
    const ended = await acts.run(() => confirm === "delete" ? deleteThing(product, row.id, line) : change("drop", target));
    if (ended === "done") replace(list);
  }

  return (
    <div class="card recordEditor">
      <form onSubmit={event => {
        event.preventDefault();
        if (!confirm && !stale && !acts.busy) void save();
      }}>
        <fieldset disabled={acts.busy || !!confirm || stale}>
          <label>
            Name
            <input class="in" aria-label={"Name of " + row.id} value={name} onInput={event => setName(event.currentTarget.value)} autocomplete="off" ref={confirm || stale ? undefined : focusRecordControl} />
          </label>
          <label>
            New description (optional)
            <textarea class="ta" rows={4} aria-label={"New description of " + row.id} placeholder="Leave blank to keep the current description." value={words} onInput={event => setWords(event.currentTarget.value)} />
          </label>
          {row.feature && !row.fixed && (
            <div class="recordPlacement">
              <label>
                Outcome
                <select class="in" id={"cf-o-" + row.id} value={outcome} onChange={event => setOutcome(event.currentTarget.value)}>
                  <option value={NONE}>No Outcome</option>
                  {data.outcomes.map(item => <option key={item.id} value={item.id}>{item.id} · {item.name}</option>)}
                </select>
              </label>
              <label>
                Release
                <select class="in" id={"cf-r-" + row.id} value={release} onChange={event => setRelease(event.currentTarget.value)}>
                  <option value={NONE}>No Release</option>
                  {data.releases.filter(item => item.state === "open" || item.id === row.feature?.release).map(item => (
                    <option key={item.id} value={item.id}>{item.id} · {item.name}</option>
                  ))}
                </select>
              </label>
            </div>
          )}
          <div class={rail ? "detailActions" : "editorButtons"}>
            <button class="btn sm" type="submit">Save</button>
            <button class="btn sm" type="button" onClick={() => replace(detail)}>Cancel</button>
          </div>
        </fieldset>
      </form>
      {!stale && <Said acts={acts} />}
      <div class={rail ? "detailActions recordOther" : "editorButtons recordOther"}>
        {stale ? (
          <>
            <p role="alert">{row.id} changed while you were editing. Reloading replaces your draft with the latest version.</p>
            <button class="btn sm" type="button" onClick={reload} disabled={acts.busy}>Reload record</button>
            <button class="btn sm" type="button" onClick={() => replace(detail)} disabled={acts.busy}>Back to {row.id}</button>
          </>
        ) : confirm ? (
          <>
            {confirm === "delete" ? (
              <p class="deleting" role="status">{deleteThingWords(row.id)}{preview && <span class="more"> {preview}</span>}</p>
            ) : (
              <p role="status">Set {row.id} aside? It will stop counting toward progress. Open requests about it will close.</p>
            )}
            <button class="btn sm" type="button" onClick={() => void remove()} disabled={acts.busy || (confirm === "delete" && preview === null)}>
              {confirm === "delete" ? "Yes, delete it" : "Yes, set it aside"}
            </button>
            <button class="btn sm" type="button" onClick={() => setConfirm(null)} disabled={acts.busy} ref={focusRecordControl}>No</button>
          </>
        ) : (
          <>
            {row.feature?.status === "parked" && <button class="btn sm" type="button" onClick={() => void resume()} disabled={acts.busy}>Resume Feature</button>}
            {!row.fixed && <button class="btn sm" type="button" onClick={() => setConfirm("drop")} disabled={acts.busy}>Set aside</button>}
            <button class="btn sm" type="button" onClick={() => void askDelete()} disabled={acts.busy}>Delete…</button>
          </>
        )}
      </div>
    </div>
  );
}

// ---- what stands ----

const STANDS_AS: Record<StandingRow["kind"], string> = { how: "how the work is done", product: "about the product", answer: "an answer, for every time" };

function whereOf(row: StandingRow) {
  return (
    <>
      Stands at <a href={row.thing.href}>{row.thing.kind === "product" ? row.thing.name : row.thing.id}</a>
      {row.thing.kind !== "product" && row.thing.name !== "" && " " + row.thing.name}, and below it.
    </>
  );
}

/** One thing that stands: its words, the words of his that made it and when, where it stands, and Change and Lift. */
function Stand(props: { product: string; row: StandingRow; zone: string; acts: Acts; can: boolean }) {
  const rail = useContext(InDetailsRail);
  const row = props.row;
  const [mode, setMode] = useState<"read" | "change" | "lift">("read");
  const [text, setText] = useState(row.text);

  async function send(body: StandingBody): Promise<void> {
    const ended = await props.acts.run(() => change("standing", body));
    if (ended !== "refused") setMode("read");
  }

  function save(): void {
    if (text.trim() === "") return props.acts.say("It needs its words. To take it away, lift it.");
    if (text.trim() === row.text) return setMode("read");
    void send({ product: props.product, id: row.id, text: text.trim() });
  }

  const lifted = row.state === "lifted";
  const buttons = props.can && !lifted && mode === "read" && <>
    <Lnk press={() => { props.acts.say(null); setText(row.text); setMode("change"); }}>Change</Lnk>
    <Lnk press={() => { props.acts.say(null); setMode("lift"); }}>Lift</Lnk>
  </>;
  const origin = row.words !== null && (
    <p class="from">
      You said, {stampOf(row.words.said_ms, props.zone)}: <q>{row.words.text}</q>
    </p>
  );
  return (
    <li class={lifted ? "std lifted" : "std"}>
      <div class="sh">
        <b>{row.id}</b>
        <span class="tag q">{row.kind === "answer" && row.ask_kind !== null ? "an answer, for every ask about " + row.ask_kind : STANDS_AS[row.kind]}</span>
        {row.state === "in_spec" && row.doc !== null && (
          <span class="tag q">
            now in {row.doc.name}, revision {row.doc.revision}
          </span>
        )}
        {lifted && <span class="tag q">lifted{row.changed_ms !== null && " " + stampOf(row.changed_ms, props.zone)}</span>}
        {!rail && buttons && <span class="r">{buttons}</span>}
      </div>
      {rail && <>
        {origin}
        {row.changed_ms !== null && !lifted && <p class="from">Changed {stampOf(row.changed_ms, props.zone)}</p>}
      </>}
      {mode === "change" ? (
        <>
          <textarea class="ta" rows={2} aria-label={"Words of " + row.id} value={text} onInput={(e) => setText(e.currentTarget.value)} />
          <p class={rail ? "detailActions" : "acts"}>
            <Lnk press={save} disabled={props.acts.busy}>
              Save
            </Lnk>
            <Lnk press={() => setMode("read")}>Cancel</Lnk>
            <span class="nt">Its earlier words stay in history.</span>
          </p>
        </>
      ) : (
        <p class="said">{row.text}</p>
      )}
      {mode === "lift" && (
        <p class={rail ? "detailActions" : "acts"}>
          Lift {row.id}? No agent is told it any more. It stays in history.
          <Lnk press={() => void send({ product: props.product, id: row.id, lift: true })} disabled={props.acts.busy}>
            Yes, lift it
          </Lnk>
          <Lnk press={() => setMode("read")}>No</Lnk>
        </p>
      )}
      {rail && mode === "read" && <>
        <div class="detailGroup">
          <DetailRow label={row.thing.name || row.thing.id} href={row.thing.href} note="Applies here and below" />
        </div>
        {buttons && <div class="detailActions">{buttons}</div>}
      </>}
      {!rail && origin}
      {!rail && <p class="from">
        {whereOf(row)}
        {row.changed_ms !== null && !lifted && " Changed " + stampOf(row.changed_ms, props.zone) + "."}
      </p>}
    </li>
  );
}

/** His standard for a loop: the minutes Pace holds every loop against. */
function Standard(props: TabProps) {
  const rail = useContext(InDetailsRail);
  const was = props.data.standard.loop_minutes;
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState(String(was));

  async function save(): Promise<void> {
    const minutes = /^\d+$/.test(typed.trim()) ? Number(typed.trim()) : 0;
    if (minutes < 1) return props.acts.say("The standard is whole minutes, 1 or more.");
    if (minutes === was) return setOpen(false);
    const ended = await props.acts.run(() => change("standard", { product: props.data.product.id, loop_minutes: minutes }));
    if (ended !== "refused") setOpen(false);
  }

  const buttons = open ? <>
    <Lnk press={() => void save()} disabled={props.acts.busy}>Save</Lnk>
    <Lnk press={() => setOpen(false)}>Cancel</Lnk>
  </> : props.can && <Lnk press={() => {
    props.acts.say(null);
    setTyped(String(was));
    setOpen(true);
  }}>Change</Lnk>;
  return (
    <div class="cfrow standard">
      <b>Your standard for a {props.data.frame.banner?.pace.label ?? "loop"}</b>
      {open ? (
        <>
          <input class="in" aria-label="Minutes a loop is meant to take" value={typed} onInput={(e) => setTyped(e.currentTarget.value)} inputMode="numeric" autocomplete="off" /> minutes
        </>
      ) : (
        <>
          <span class="v">{was} minutes</span>
        </>
      )}
      {!rail && buttons}
      <span class="nt">Pace holds every one against it.</span>
      {rail && buttons && <div class="detailActions">{buttons}</div>}
    </div>
  );
}

function InstallOverlay({ can }: { can: boolean }) {
  const rail = useContext(InDetailsRail);
  const [copy, setCopy] = useState("Copy tag");
  const tag = `<script defer src="${window.location.origin}/dev/provost.js"></script>`;
  async function copyTag() {
    try {
      await navigator.clipboard.writeText(tag);
      setCopy("Copied ✓");
    } catch {
      setCopy("Select the tag to copy it manually");
    }
  }
  const button = can && <Lnk press={() => void copyTag()}>{copy}</Lnk>;
  return <>
    <p>Add this tag once to the shared layout on DEV. Open the app through Show on DEV to leave feedback or talk to the Agent.</p>
    <code>{tag}</code>
    {rail && button ? <div class="detailActions">{button}</div> : button}
  </>;
}

/** Where the Product's DEV is: the address the kernel asks which commit it serves, and the window opens over. */
function DevAddress(props: TabProps) {
  const rail = useContext(InDetailsRail);
  const { product, dev } = props.data;
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState(dev.address ?? "");
  // An address ending "#dev" (the Deploy tab's "Give its address") arrives with the box open.
  useAskedFor(() => {
    if (props.can) setOpen(true);
  });

  async function save(): Promise<void> {
    const address = typed.trim();
    if (address === (dev.address ?? "")) return setOpen(false);
    const body: ChangeBody = address === "" ? { product: product.id, thing: product.id, clear: ["dev_address"], rev: product.rev } : { product: product.id, thing: product.id, dev_address: address, rev: product.rev };
    const ended = await props.acts.run(() => change("change", body));
    if (ended !== "refused") setOpen(false);
  }

  const buttons = open ? <>
    <Lnk press={() => void save()} disabled={props.acts.busy}>Save</Lnk>
    <Lnk press={() => setOpen(false)}>Cancel</Lnk>
  </> : props.can && <Lnk press={() => {
    props.acts.say(null);
    setTyped(dev.address ?? "");
    setOpen(true);
  }}>{dev.address !== null ? "Change" : "Set it"}</Lnk>;
  return (
    <div class="cfrow dev">
      {!rail && <b>Its DEV address</b>}
      {open ? (
        <>
          <input class="in wide" aria-label="The address of its DEV" placeholder="https://dev.example.test" value={typed} onInput={(e) => setTyped(e.currentTarget.value)} autocomplete="off" spellcheck={false} />
          {!rail && buttons}
          <span class="nt">Left empty, it has none.</span>
        </>
      ) : (
        <>
          <span class="v">{dev.address ?? UNSET}</span>
          {!rail && buttons}
          <span class="nt">{dev.address !== null ? "It is asked which commit it serves at " + (dev.commit_at ?? "/version") + "." : "With none, nothing can be said to be on DEV."}</span>
        </>
      )}
      {rail && buttons && <div class="detailActions">{buttons}</div>}
      {!rail && <details class="overlay-setup">
        <summary>Install the Provost Overlay</summary>
        <InstallOverlay can={props.can} />
      </details>}
    </div>
  );
}

function FeedbackSettings({ data: { product }, can, acts }: TabProps) {
  const policy = product.feedback ?? "collect";
  if (!can) return <p class="fine">{policy === "collect" ? "Feedback saves to Sources only." : policy === "analyze" ? "Provost analyzes notes for review." : "Provost can implement clear requests."}</p>;
  const disabled = acts.busy;
  function set(feedback: NonNullable<ChangeBody["feedback"]>) {
    void acts.run(() => change("change", { product: product.id, thing: product.id, rev: product.rev, feedback }));
  }
  return <div class="cfrow feedback-settings">
    <b>After saving</b>
    <div>
      <label><input type="checkbox" checked={policy !== "collect"} disabled={disabled}
        onChange={e => set(e.currentTarget.checked ? "analyze" : "collect")} /> Analyze feedback automatically</label>
      <p class="fine">Group nearby notes, answer questions and propose changes. Uses agent credits. When off, notes only save to Sources.</p>
      <label><input type="checkbox" checked={policy === "build"} disabled={disabled || policy === "collect"}
        onChange={e => set(e.currentTarget.checked ? "build" : "analyze")} /> Implement clear requests automatically</label>
      <p class="fine">Start work on the current line under its work controls. Uses additional credits. Uncertain requests stay in review.</p>
    </div>
  </div>;
}

function StandMenu(props: TabProps & { setting: string | null; instruction: string | null }) {
  const { product, stands, lifted, secrets, frame, standard, dev } = props.data;
  const here = configureHref(props, "stands");
  const feedback = product.feedback === "build" ? "Automatic implementation" : product.feedback === "analyze" ? "Automatic analysis" : "Save only";
  if (props.instruction) {
    const row = [...stands, ...lifted].find(row => row.id === props.instruction);
    if (!row) return <p class="fine">This instruction is unavailable.</p>;
    return <>
      {props.locked}
      <ul class="stds">
        <Stand key={row.id} product={product.id} row={row} zone={frame.zone} acts={props.acts} can={props.can} />
      </ul>
      <Said acts={props.acts} />
    </>;
  }
  if (props.setting && ["feedback", "dev", "standard", "overlay", "secrets"].includes(props.setting)) return <>
    {props.locked}
    {props.setting === "feedback" && <Section page={PAGE} name="feedback" id="feedback" title="Overlay feedback" fact={feedback}>
      <div class="card cf ones"><FeedbackSettings {...props} /></div>
    </Section>}
    {props.setting === "standard" && <div class="card cf ones"><Standard {...props} /></div>}
    {props.setting === "dev" && <Section page={PAGE} name="ones" id="dev" title="DEV address">
      <div class="card cf ones"><DevAddress {...props} /></div>
    </Section>}
    {props.setting === "overlay" && <div class="overlay-setup">
      <h2>Install the Provost Overlay</h2>
      <InstallOverlay can={props.can} />
    </div>}
    {props.setting === "secrets" && <>
      <h2>Secrets given</h2>
      <p class="fine">{secrets.length ? "Only names are shown. Secret values stay private." : "No secrets given."}</p>
      {secrets.map(item => <p key={item.name}>{item.name} · {stampOf(item.given_ms, frame.zone)}</p>)}
    </>}
    <Said acts={props.acts} />
  </>;
  function list(rows: StandingRow[]) {
    return <div class="detailGroup">
      {rows.map(row => <DetailRow key={row.id} label={oneLine(row.text, 90)} note={row.id + " · " + row.thing.name}
        href={here + "&instruction=" + encodeURIComponent(row.id)} />)}
    </div>;
  }
  return <>
    {props.locked}
    <div class="detailGroup">
      <DetailRow label="Overlay feedback" note={feedback} href={here + "&setting=feedback"} />
      <DetailRow label="DEV address" note={dev.address || "Not set"} href={here + "&setting=dev"} />
      <DetailRow label="Install the Provost Overlay" href={here + "&setting=overlay"} />
      <DetailRow label="Pace standard" value={standard.loop_minutes + " min"} href={here + "&setting=standard"} />
      <DetailRow label="Secrets given" value={secrets.length} href={here + "&setting=secrets"} />
    </div>
    <h2>Active</h2>
    {stands.length ? list(stands) : <p class="fine">No active instructions.</p>}
    {props.can && <div class="detailGroup">
      <DetailRow label="Add instruction with Agent" action={openTalk} note="Tell the Agent what to do from now on." />
    </div>}
    {lifted.length > 0 && <><h2>Lifted</h2>{list(lifted)}</>}
  </>;
}

function Stands(props: TabProps) {
  const { product, stands, lifted, secrets, frame } = props.data;
  return (
    <>
      <Section page={PAGE} name="stands" title="Active" fact={String(stands.length)}>
      {props.locked}
      <div class="card cf stands">
        {stands.length === 0 ? (
          <p class="fine">Nothing stands yet.</p>
        ) : (
          <ul class="stds">
            {stands.map((row) => (
              <Stand key={row.id} product={product.id} row={row} zone={frame.zone} acts={props.acts} can={props.can} />
            ))}
          </ul>
        )}
        <Said acts={props.acts} />
        <p class="fine">To add an instruction, tell the <Tell /> what to do from now on.</p>
      </div>
      </Section>
      {lifted.length > 0 && (
        <Section page={PAGE} name="lifted" title="Lifted" fact={String(lifted.length)}>
          <div class="card cf stands">
            <ul class="stds">
              {lifted.map((row) => (
                <Stand key={row.id} product={product.id} row={row} zone={frame.zone} acts={props.acts} can={false} />
              ))}
            </ul>
          </div>
        </Section>
      )}
      <Section page={PAGE} name="feedback" id="feedback" title="Overlay feedback" fact={product.feedback === "build" ? "automatic implementation" : product.feedback === "analyze" ? "automatic analysis" : "save only"}>
        <div class="card cf ones"><FeedbackSettings {...props} /></div>
      </Section>
      <Section page={PAGE} name="ones" id="dev" title="The standard, DEV and secrets" fact={secrets.length === 0 ? "no secret given" : secrets.length + (secrets.length === 1 ? " secret given" : " secrets given")}>
      <div class="card cf ones">
        <Standard {...props} />
        <DevAddress {...props} />
        <div class="cfrow secrets">
          <b>Secrets given</b>
          {secrets.length === 0 ? (
            <span class="v">none</span>
          ) : (
            <span class="v">
              {secrets.map((row, i) => (
                <span key={row.name}>
                  {i > 0 && "; "}
                  <span class="sname">{row.name}</span>, given {stampOf(row.given_ms, frame.zone)}
                </span>
              ))}
            </span>
          )}
          <span class="nt">Only the names. A value is locked away when you give it and is never shown.</span>
        </div>
      </div>
      </Section>
    </>
  );
}

// ---- the coding agent ----

function Agent(props: TabProps) {
  const rail = useContext(InDetailsRail);
  const { product, agent, profiles, agent_profile } = props.data;
  const editor = useContext(ProfileEditor);
  const [pending, setPending] = useState("");
  if (!agent) return <p class="fine">This version of Provost doesn’t support choosing a coding agent.</p>;

  const current = profiles?.find((item) => item.id === agent_profile);
  const next = profiles?.find((item) => item.id === pending && item.id !== agent_profile);
  const manage = withLine("/agents?for=" + encodeURIComponent(product.id), { v: props.line });
  const program = /\s/.test(agent.command) ? '"' + agent.command + '"' : agent.command;
  const command = current?.command ?? program + (product.agent_model ? " --model " + product.agent_model : "");
  const target = { product: product.id, thing: product.id, rev: product.rev };

  async function apply() {
    if (!props.can || !next || props.acts.busy) return;
    const ended = await props.acts.run(() => change("change", { ...target, agent_profile: next.id }));
    if (ended !== "refused") setPending("");
  }

  const saveProfile = profiles && !current && editor && !editor.draft && props.can && (
    <button class="btn sm" type="button" disabled={editor.busy || props.acts.busy} onClick={() => {
      editor.open({ name: "", command });
      go(manage);
    }}>Save as profile</button>
  );
  const applyProfile = props.can && next && (
    <button class="btn" type="button" disabled={props.acts.busy} onClick={() => void apply()}>Apply profile</button>
  );
  const selectProfile = (id: string) => { setPending(id); props.acts.say(null); };
  return (
    <>
    <Section page={PAGE} name="agent" title="Current agent" fact={agent.shown}>
      {props.locked}
      <div class="agentSettings">
        <div class="tools">
          <code>{command}</code>
          {!rail && saveProfile}
        </div>
        {profiles ? (
          <>
            <div class="tools">
              {rail ? (profiles.length ? <div class="agentField profilePicker">
                <label for="product-profile">Agent profile</label>
                <select class="in" id="product-profile" value={next?.id ?? current?.id ?? ""}
                  disabled={!props.can || props.acts.busy} onChange={event => selectProfile(event.currentTarget.value)}>
                  {!current && <option value="" disabled>Choose a profile</option>}
                  {profiles.map(profile => <option key={profile.id} value={profile.id}>{profile.name}</option>)}
                </select>
              </div> : <p class="fine">No saved profiles.</p>) : <ProfilePicker
                profiles={profiles}
                value={pending || current?.id || ""}
                manage={manage}
                disabled={!props.can || props.acts.busy}
                onChange={selectProfile}
              />}
              {props.can && next && (
                <>
                  <code>{next.command}</code>
                  {!rail && applyProfile}
                </>
              )}
            </div>
            {props.can && <p class="fine">Changes apply to new sessions for this Product. Resumed sessions keep their original agent.</p>}
          </>
        ) : (
          <p class="fine">Update Provost to choose an Agent profile for this Product.</p>
        )}
        {product.billing && (
          <>
            <div class="agentField payment">
              <label for="agent-billing">Payment</label>
              <select class="in" id="agent-billing" value={product.billing} disabled={!props.can || props.acts.busy}
                onChange={(event) => {
                  const billing = event.currentTarget.value === "subscription" ? "subscription" : "metered";
                  void props.acts.run(() => change("change", { ...target, billing }));
                }}>
                <option value="subscription">Subscription</option>
                <option value="metered">Pay as you go</option>
              </select>
            </div>
            <p class="fine">{product.billing === "subscription" ? "Provost waits and retries when your plan’s usage resets." : "Provost tracks reported or estimated usage costs."}</p>
          </>
        )}
        <Said acts={props.acts} />
      </div>
    </Section>
    {rail && profiles && <div class="detailGroup"><DetailRow label="Manage profiles" href={manage} /></div>}
    {rail && (applyProfile || saveProfile) && <div class="detailActions">{applyProfile}{saveProfile}</div>}
    </>
  );
}

function Documents({ data, line, can }: TabProps) {
  const { product, frame } = data;
  const list = useDocs({ product: product.id, line, zone: frame.zone, can, stamp: frame.change });
  if (list.failed) return <p class="err" role="alert">The documents could not be listed: {list.failed}</p>;
  if (!list.read) return <p class="fine">Reading…</p>;
  return <Collection name="Documents" rows={list.rows} empty="No documents yet." initial={-1}
    href={doc => documentHref(product.id, line, doc.name)}
    columns={[
      { title: "Document", preview: "title", filter: "search", filterLabel: "documents",
        value: doc => docName(doc.name) + " " + doc.name, display: doc => docName(doc.name) },
      { title: "File", preview: "note", value: doc => doc.name },
      { title: "Changed", preview: "note", value: doc => doc.changed_ms, display: doc => stampOf(doc.changed_ms, frame.zone) },
    ]} />;
}

// ---- the page ----

function View(props: PageProps<Configure>) {
  const rail = useContext(InDetailsRail);
  const settled = useContext(Settled);
  const data = props.data;
  const tab = tabOf(props.route.address);
  const query = new URLSearchParams(props.route.address.split("?")[1]);
  const record = query.get("record");
  const setting = query.get("setting");
  const instruction = query.get("instruction");
  const acts = useActs(props.again);
  const line = lineOf(props.route) ?? variationInView(data.frame)?.n ?? null;
  // A refusal said on one tab is not carried to the next.
  useEffect(() => acts.say(null), [tab, record, line, setting, instruction]);
  const locked = data.frame.banner?.record.read_only ?? false;
  const lockedSaid = locked ? <p class="fine locked">This Product can only be read here, so nothing on this page can be changed.</p> : null;
  const share: TabProps = { data, acts, line, can: !locked, again: props.again, locked: lockedSaid };
  const base = withLine(data.frame.banner?.product.href ?? "/p/" + encodeURIComponent(data.product.id), { v: line ?? undefined });
  // Existing links from Deployment and the feedback overlay open the same
  // setting as the menu and keep #dev's request to start editing.
  useEffect(() => {
    if (!rail || !settled || setting || instruction) return;
    const hash = window.location.hash;
    if (tab === "stands" && (hash === "#dev" || hash === "#feedback")) {
      replace(configureHref(share, tab) + "&setting=" + hash.slice(1) + hash);
    }
  });
  const titles: Partial<Record<TabKey, string>> = {
    budget: "Budget and dates",
    stands: "Standing instructions",
    agent: "Agent profiles",
    documents: "Documents",
  };
  return (
    <div class="configure">
      {titles[tab] && (
        <div class="overviewHead">
          <h1>{titles[tab]}</h1>
          {!rail && <div class="tools">
            {tab === "documents" && query.get("doc") ? (
              <a class="btn sm" href={documentHref(data.product.id, line)}>All documents</a>
            ) : (
              <a class="btn sm" href={productTab(base, "settings")}>Back to Settings</a>
            )}
          </div>}
        </div>
      )}
      {tab === "budget" ? (
        <Budget key={data.product.id + "/" + line} {...share} setting={setting} />
      ) : tab === "stands" ? (
        rail ? <StandMenu {...share} setting={setting} instruction={instruction} /> : <Stands key="stands" {...share} />
      ) : tab === "agent" ? (
        <Agent key={data.product.id + "/" + data.agent_profile} {...share} />
      ) : tab === "documents" ? (
        rail && !query.get("doc") ? <Documents {...share} /> :
          <OtherDocs key="documents" page={PAGE} name="documents" title="Files" product={data.product.id} line={line} zone={data.frame.zone} can={!locked} selected={query.get("doc")} none="No documents yet." stamp={data.frame.change} />
      ) : (
        <EditRecord key={tab + record} deleting={query.get("review") === "delete"} record={record} {...share} tab={tab} />
      )}
    </div>
  );
}

export const page: PageDef<Configure> = {
  read: (route) => read<Configure>("configure", { product: route.product, line: lineOf(route) }),
  frame: (data) => data.frame,
  View,
};
