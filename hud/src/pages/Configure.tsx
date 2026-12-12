// Each settings screen or record editor has a direct address. The Product owns the tabs.

import type { ComponentChildren } from "preact";
import { useEffect, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { AgentChoice, AgentConfigured, ChangeBody, Configure, FeatureRow, Id, ReleaseRow, StandingBody, StandingRow } from "../api";
import { useTellOpenRow } from "../frame/about";
import { isRecordTab, pageUnder, productTab, replace, withLine } from "../router";
import type { PageDef, PageProps } from "../frame/page";
import { lineOf, variationInView } from "../frame/page";
import { approx, money, stampOf } from "../format";
import { askThingPreview, deleteThing, deleteThingWords } from "../parts/Delete";
import { documentHref, OtherDocs } from "../parts/Docs";
import { useNew } from "../parts/NewThing";
import { BUDGET, centsOf, GivenOwn } from "../parts/Budget";
import { Collection } from "../parts/Collection";
import "./configureBudget.css";
import { Tell } from "../parts/tell";
import { Section, useAskedFor } from "../parts/Section";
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

  async function save(): Promise<void> {
    const dates: { starts?: string; due?: string; clear?: string[] } = {};
    const clear: string[] = [];
    if (starts !== (row.starts ?? "")) {
      if (starts === "") clear.push("starts");
      else dates.starts = starts;
    }
    if (due !== (row.due ?? "")) {
      if (due === "") clear.push("due");
      else dates.due = due;
    }
    if (clear.length > 0) dates.clear = clear;
    const capMoved = cap.trim() !== capWas;
    const cents = cap.trim() === "" ? null : centsOf(cap);
    if (capMoved && cap.trim() !== "" && cents === null) return props.acts.say("The budget is an amount in dollars, such as 1,000 or 1000.50.");
    const dated = Object.keys(dates).length > 0;
    if (!dated && !capMoved) return props.close();
    const ended = await props.acts.run(async () => {
      // The cap goes first: it carries the revision this page read, and is refused if the row has moved on.
      const target = { product: props.product, line: props.line ?? undefined };
      // Only change accepts a variation. Send its dates and cap together to avoid editing the main Release.
      if (props.line !== null) {
        if (capMoved && cents === null) clear.push("cap_cents");
        return change("change", { ...target, thing: row.id, rev: row.rev, ...dates,
          ...(clear.length ? { clear } : {}), ...(capMoved && cents !== null ? { cap_cents: cents } : {}) });
      }
      if (capMoved) await change("change", { ...target, thing: row.id, rev: row.rev, ...(cents === null ? { clear: ["cap_cents"] } : { cap_cents: cents }) });
      if (dated) await change("give", { ...target, what: "date", release: row.id, ...dates });
    });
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
function ProductBudget(props: TabProps & { editing: boolean; edit: () => void; close: () => void }) {
  const { product, budget, frame } = props.data;
  useAskedFor(() => {
    if (props.can) props.edit();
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

function Budget(props: TabProps) {
  const { product, releases, frame } = props.data;
  const [open, setOpen] = useState<Id | null>(null);
  const { line } = props;
  const add = useNew({ product: product.id, productName: product.name, kind: "release", line, locked: !props.can, again: props.again });
  const base = withLine(frame.banner?.product.href ?? "/p/" + encodeURIComponent(product.id), { v: line });
  const releaseHref = (row: Release) => withLine(row.href, { v: line });
  function edit(id: Id) {
    props.acts.say(null);
    setOpen(id);
  }

  return (
    <>
      <Section page={PAGE} name="product" id={BUDGET} title="Product" right={props.can ? (
        <>
          <a class="btn sm" href={pageUnder(base, "cost")}>Update spending</a>
          {open !== "product" && (
            <button class="btn sm" type="button" disabled={props.acts.busy} onClick={() => edit("product")}>
              {frame.banner?.product_cap ? "Change budget" : "Set budget"}
            </button>
          )}
        </>
      ) : null}>
        <ProductBudget {...props} editing={open === "product"} edit={() => edit("product")} close={() => setOpen((current) => current === "product" ? null : current)} />
      </Section>
      <Section page={PAGE} name="by-release" title="Releases" bare right={add.button}>
        {props.can && add.form}
        <Said acts={props.acts} />
        {releases.length === 0 ? <p class="fine">No Releases yet.</p> : (
          <Collection<Release>
            name="Release budgets and dates"
            tableClass="budgetGrid"
            rows={releases}
            href={releaseHref}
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

function EditRecord(props: TabProps & { tab: TabKey; record: string | null }) {
  const row = recordOf(props.data, props.tab, props.record);
  useTellOpenRow(row ? { id: row.id, name: row.name } : null);
  const { line } = props;
  const list = productTab(withLine("/p/" + encodeURIComponent(props.data.product.id), { v: line }), props.tab);
  const detail = row ? withLine(row.href, { v: line }) : list;
  if (!row || row.gone || !props.can) {
    return (
      <>
        <div class="overviewHead">
          <h1>{row ? row.id + " · " + row.name : "Record unavailable"}</h1>
          <div class="tools"><a class="btn sm" href={detail}>Back to {row?.id ?? props.tab}</a></div>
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
          <div class="editorButtons">
            <button class="btn sm" type="submit">Save</button>
            <button class="btn sm" type="button" onClick={() => replace(detail)}>Cancel</button>
          </div>
        </fieldset>
      </form>
      {!stale && <Said acts={acts} />}
      <div class="editorButtons recordOther">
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
        {props.can && !lifted && mode === "read" && (
          <span class="r">
            <Lnk
              press={() => {
                props.acts.say(null);
                setText(row.text);
                setMode("change");
              }}
            >
              Change
            </Lnk>
            <Lnk
              press={() => {
                props.acts.say(null);
                setMode("lift");
              }}
            >
              Lift
            </Lnk>
          </span>
        )}
      </div>
      {mode === "change" ? (
        <>
          <textarea class="ta" rows={2} aria-label={"Words of " + row.id} value={text} onInput={(e) => setText(e.currentTarget.value)} />
          <p class="acts">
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
        <p class="acts">
          Lift {row.id}? No agent is told it any more. It stays in history.
          <Lnk press={() => void send({ product: props.product, id: row.id, lift: true })} disabled={props.acts.busy}>
            Yes, lift it
          </Lnk>
          <Lnk press={() => setMode("read")}>No</Lnk>
        </p>
      )}
      {row.words !== null && (
        <p class="from">
          You said, {stampOf(row.words.said_ms, props.zone)}: <q>{row.words.text}</q>
        </p>
      )}
      <p class="from">
        {whereOf(row)}
        {row.changed_ms !== null && !lifted && " Changed " + stampOf(row.changed_ms, props.zone) + "."}
      </p>
    </li>
  );
}

/** His standard for a loop: the minutes Pace holds every loop against. */
function Standard(props: TabProps) {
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

  return (
    <div class="cfrow standard">
      <b>Your standard for a {props.data.frame.banner?.pace.label ?? "loop"}</b>
      {open ? (
        <>
          <input class="in" aria-label="Minutes a loop is meant to take" value={typed} onInput={(e) => setTyped(e.currentTarget.value)} inputMode="numeric" autocomplete="off" /> minutes
          <Lnk press={() => void save()} disabled={props.acts.busy}>
            Save
          </Lnk>
          <Lnk press={() => setOpen(false)}>Cancel</Lnk>
        </>
      ) : (
        <>
          <span class="v">{was} minutes</span>
          {props.can && (
            <Lnk
              press={() => {
                props.acts.say(null);
                setTyped(String(was));
                setOpen(true);
              }}
            >
              Change
            </Lnk>
          )}
        </>
      )}
      <span class="nt">Pace holds every one against it.</span>
    </div>
  );
}

/** Where the Product's DEV is: the address the kernel asks which commit it serves, and the window opens over. */
function DevAddress(props: TabProps) {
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

  return (
    <div class="cfrow dev">
      <b>Its DEV address</b>
      {open ? (
        <>
          <input class="in wide" aria-label="The address of its DEV" placeholder="https://dev.example.test" value={typed} onInput={(e) => setTyped(e.currentTarget.value)} autocomplete="off" spellcheck={false} />
          <Lnk press={() => void save()} disabled={props.acts.busy}>
            Save
          </Lnk>
          <Lnk press={() => setOpen(false)}>Cancel</Lnk>
          <span class="nt">Left empty, it has none.</span>
        </>
      ) : (
        <>
          <span class="v">{dev.address ?? UNSET}</span>
          {props.can && (
            <Lnk
              press={() => {
                props.acts.say(null);
                setTyped(dev.address ?? "");
                setOpen(true);
              }}
            >
              {dev.address !== null ? "Change" : "Set it"}
            </Lnk>
          )}
          <span class="nt">{dev.address !== null ? "It is asked which commit it serves at " + (dev.commit_at ?? "/version") + "." : "With none, nothing can be said to be on DEV."}</span>
        </>
      )}
    </div>
  );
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

/** The Section's one short fact: the tool in use and the command it is started by, and that it is Provost's default where he set neither. */
export function agentFact(agent: AgentConfigured): string {
  return agent.shown + " \u00b7 " + agent.command + (agent.default && agent.command_default ? " (Provost's default)" : "");
}

/** A line of the kernel's with what it wrote between backticks drawn as code. */
function Coded(props: { line: string }) {
  return <>{props.line.split("`").map((part, i) => (i % 2 === 1 ? <code key={i}>{part}</code> : part))}</>;
}

/** The command of the tool in use, open in place: one program's name or its path. Emptied, it is the tool's own again. */
function AgentCommand(props: TabProps & { agent: AgentConfigured; own: string }) {
  const { product } = props.data;
  const agent = props.agent;
  const was = agent.command_default ? "" : agent.command;
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState(was);

  async function save(): Promise<void> {
    const command = typed.trim();
    if (command === was) return setOpen(false);
    const body: ChangeBody = command === "" ? { product: product.id, thing: product.id, clear: ["agent_command"], rev: product.rev } : { product: product.id, thing: product.id, agent_command: command, rev: product.rev };
    const ended = await props.acts.run(() => change("change", body));
    if (ended !== "refused") setOpen(false);
  }

  return (
    <p class="agcmd">
      <span class="k">Its command</span>
      {open ? (
        <>
          <input class="in wide" aria-label={"The command " + agent.shown + " is started by"} placeholder={props.own}
            value={typed}
            onInput={(e) => setTyped(e.currentTarget.value)}
            onKeyDown={(e) => {
              // The keyboard does what the two links do: Enter saves, Escape leaves it as it was.
              if (e.key === "Enter") void save();
              else if (e.key === "Escape") setOpen(false);
            }}
            autocomplete="off"
            spellcheck={false}
          />
          <Lnk press={() => void save()} disabled={props.acts.busy}>
            Save
          </Lnk>
          <Lnk press={() => setOpen(false)}>Cancel</Lnk>
          <span class="nt">One program&rsquo;s name or its path. Left empty, it is {agent.shown}&rsquo;s own.</span>
        </>
      ) : (
        <>
          <code>{agent.command}</code>
          {props.can && (
            <Lnk
              press={() => {
                props.acts.say(null);
                setTyped(was);
                setOpen(true);
              }}
            >
              Change
            </Lnk>
          )}
          <span class="nt">{agent.command_default ? "The command " + agent.shown + " comes with." : "Set by you."}</span>
        </>
      )}
    </p>
  );
}

/** One coding agent he may choose: its name, its command and what differs with it, all readable before he picks it. */
function Choice(props: TabProps & { choice: AgentChoice; agent: AgentConfigured; first: boolean }) {
  const { product } = props.data;
  const { choice, agent } = props;
  const used = choice.name === agent.name;
  return (
    <li class={used ? "agc on" : "agc"} data-agent={choice.name}>
      <div class="sh">
        <span class="pick" aria-hidden="true"></span>
        <b>{choice.shown}</b>
        {!used && <code>{choice.command}</code>}
        {props.first && <span class="tag q">Provost&rsquo;s default</span>}
        {used ? (
          <span class="tag used">in use</span>
        ) : (
          props.can && (
            <span class="r">
              <button class="btn sm" type="button" disabled={props.acts.busy} onClick={() => void props.acts.run(() => change("change", { product: product.id, thing: product.id, agent: choice.name, rev: product.rev }))}>
                Use {choice.shown}
              </button>
            </span>
          )
        )}
      </div>
      {used && <AgentCommand {...props} agent={agent} own={choice.command} />}
      {choice.differs.length === 0 ? (
        // The first is what the others are compared with: it has no difference to list, and says nothing.
        !props.first && <p class="from">Nothing differs with it.</p>
      ) : (
        <>
          <p class="from">What differs with it:</p>
          <ul class="dif">
            {choice.differs.map((line, i) => (
              <li key={i}>
                <Coded line={line} />
              </li>
            ))}
          </ul>
        </>
      )}
    </li>
  );
}

function AgentModel(props: TabProps) {
  const { product } = props.data;
  const was = product.agent_model ?? "";
  const [typed, setTyped] = useState(was);
  const model = typed.trim();
  async function save() {
    if (props.acts.busy || model === was) return;
    const body = { product: product.id, thing: product.id, rev: product.rev };
    await props.acts.run(() => change("change", model ? { ...body, agent_model: model } : { ...body, clear: ["agent_model"] }));
  }
  return (
    <form class="agcmd" onSubmit={(e) => { e.preventDefault(); void save(); }}>
      <label class="k" for="agent-model">Model</label>
      <input id="agent-model" class="in wide" value={typed} placeholder="Agent default" autocomplete="off" spellcheck={false}
        disabled={!props.can || props.acts.busy} onInput={(e) => setTyped(e.currentTarget.value)} />
      {props.can && model !== was && <button type="submit" class="btn sm" disabled={props.acts.busy}>Save model</button>}
      <span class="nt">Leave blank for the agent’s default. Switching agents clears this choice.</span>
    </form>
  );
}

/** The coding agent the Product's sessions run on: each he may choose, the command, and back to Provost's default. */
function Agent(props: TabProps) {
  const { product, agent, agents } = props.data;
  if (agent === undefined) return <p class="fine">This version of Provost doesn’t support choosing a coding agent.</p>;
  const choices = agents ?? [];
  const own = !!product.agent_model || !(agent.default && agent.command_default);
  return (
    <Section page={PAGE} name="agent" title="Current agent" fact={agentFact(agent) + (product.agent_model ? " · " + product.agent_model : "")}>
      {props.locked}
      <div class="card cf agents">
        <p class="fine first">Changes apply to new sessions.</p>
        {product.billing && (
          <div class="agcmd">
            <label class="k" for="agent-billing">Payment</label>
            <select class="in" id="agent-billing" value={product.billing} disabled={!props.can || props.acts.busy}
              onChange={(event) => {
                const billing = event.currentTarget.value === "subscription" ? "subscription" : "metered";
                void props.acts.run(() => change("change", { product: product.id, thing: product.id, rev: product.rev, billing }));
              }}>
              <option value="subscription">Subscription</option>
              <option value="metered">Pay as you go</option>
            </select>
            <span class="nt">{product.billing === "subscription" ? "Sign in with your plan. Provost waits and retries when usage resets." : "Provost tracks reported or estimated usage costs."}</span>
          </div>
        )}
        {product.agent_model !== undefined && (
          <AgentModel key={agent.name + "/" + product.agent_model} {...props} />
        )}
        <ul class="agl">
          {choices.map((choice, i) => (
            <Choice key={choice.name} {...props} choice={choice} agent={agent} first={i === 0} />
          ))}
        </ul>
        {/* A tool set by another hand that this list does not hold is still said, with its command. */}
        {!choices.some((choice) => choice.name === agent.name) && <AgentCommand {...props} agent={agent} own="" />}
        <Said acts={props.acts} />
        {props.can && own && (
          <p class="acts">
            <Lnk press={() => void props.acts.run(() => change("change", { product: product.id, thing: product.id, clear: ["agent"], rev: product.rev }))} disabled={props.acts.busy}>
              Back to Provost&rsquo;s default
            </Lnk>
          </p>
        )}
      </div>
    </Section>
  );
}

// ---- the page ----

function View(props: PageProps<Configure>) {
  const data = props.data;
  const tab = tabOf(props.route.address);
  const query = new URLSearchParams(props.route.address.split("?")[1]);
  const record = query.get("record");
  const acts = useActs(props.again);
  const line = lineOf(props.route) ?? variationInView(data.frame)?.n ?? null;
  // A refusal said on one tab is not carried to the next.
  useEffect(() => acts.say(null), [tab, record, line]);
  const locked = data.frame.banner?.record.read_only ?? false;
  const lockedSaid = locked ? <p class="fine locked">This Product can only be read here, so nothing on this page can be changed.</p> : null;
  const share: TabProps = { data, acts, line, can: !locked, again: props.again, locked: lockedSaid };
  const base = withLine(data.frame.banner?.product.href ?? "/p/" + encodeURIComponent(data.product.id), { v: line ?? undefined });
  const titles: Partial<Record<TabKey, string>> = {
    budget: "Budget and dates",
    stands: "Standing instructions",
    agent: "Coding agent",
    documents: "Documents",
  };
  return (
    <div class="configure">
      {titles[tab] && (
        <div class="overviewHead">
          <h1>{titles[tab]}</h1>
          <div class="tools">
            {tab === "documents" && query.get("doc") ? (
              <a class="btn sm" href={documentHref(data.product.id, line)}>All documents</a>
            ) : (
              <a class="btn sm" href={productTab(base, "settings")}>Back to Settings</a>
            )}
          </div>
        </div>
      )}
      {tab === "budget" ? (
        <Budget key={data.product.id + "/" + line} {...share} />
      ) : tab === "stands" ? (
        <Stands key="stands" {...share} />
      ) : tab === "agent" ? (
        <Agent key="agent" {...share} />
      ) : tab === "documents" ? (
        <OtherDocs key="documents" page={PAGE} name="documents" title="Files" product={data.product.id} line={line} zone={data.frame.zone} can={!locked} selected={query.get("doc")} none="No documents yet." stamp={data.frame.change} />
      ) : (
        <EditRecord key={tab + record} record={record} {...share} tab={tab} />
      )}
    </div>
  );
}

export const page: PageDef<Configure> = {
  read: (route) => read<Configure>("configure", { product: route.product, line: lineOf(route) }),
  frame: (data) => data.frame,
  View,
};
