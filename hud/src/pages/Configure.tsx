// Configure a Product in progress: its budget and dates, its Outcomes, Releases, Features and Tasks, what stands,
// and the coding agent its sessions run on (items 254 to 256).
// Rows read plainly; one row opens in place. What is changed here are the same rows Provost changes at his word
// in "Provost Agent". Every figure and every row is the kernel's; a change is sent and the page is read again.

import type { ComponentChildren } from "preact";
import { useEffect, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { AgentChoice, AgentConfigured, ChangeBody, Configure, FeatureRow, Id, ReleaseRow, StandingBody, StandingRow } from "../api";
import { useTellOpenRow } from "../frame/about";
import type { NavDef, PageDef, PageProps } from "../frame/page";
import { lineOf } from "../frame/page";
import { approx, dayOf, money, stampOf } from "../format";
import { DeleteProduct, askThingPreview, deleteThing, deleteThingWords } from "../parts/Delete";
import { OtherDocs } from "../parts/Docs";
import { AddButton, NewThing } from "../parts/NewThing";
import type { NewKind } from "../parts/NewThing";
import { ofWords, taskState } from "../parts/rows";
import { centsOf } from "../parts/Budget";
import { Tell } from "../parts/tell";
import { Section, useAskedFor } from "../parts/Section";
import "../parts/making.css";
import "./sections-c.css";
import { tilded } from "../parts/Approx";

/** The route's name: what its Sections are remembered by. */
const PAGE = "configure";

type TabKey = "budget" | "outcomes" | "releases" | "features" | "tasks" | "stands" | "documents" | "agent";
const THINGS: TabKey[] = ["outcomes", "releases", "features", "tasks"];

/** The tab an address asks for; anything else is the first. */
export function tabOf(address: string): TabKey {
  const asked = new URLSearchParams(address.split("?")[1] ?? "").get("tab");
  return asked !== null && (THINGS.includes(asked as TabKey) || asked === "stands" || asked === "documents" || asked === "agent") ? (asked as TabKey) : "budget";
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
    <button class="lnk" type="button" disabled={props.disabled} onClick={props.press}>
      {props.children}
    </button>
  );
}

const UNSET = <span class="unset">not set</span>;

interface TabProps {
  data: Configure;
  acts: Acts;
  /** False where the Product can only be read here: nothing opens. */
  can: boolean;
  again: () => void;
  /** What is said at the head of the tab's first Section: that nothing can be changed, and how a row is changed. */
  lead?: ComponentChildren;
  /** That nothing can be changed, alone: for a tab whose rows are not changed "by row". */
  locked?: ComponentChildren;
}

/** The head of a card with its "+ New" and, once pressed, the form under it. */
function useAdd(props: TabProps, kind: NewKind) {
  const [open, setOpen] = useState(false);
  const product = props.data.product;
  return {
    button: props.can ? <AddButton kind={kind} open={open} press={() => setOpen(true)} /> : null,
    form: open ? (
      <NewThing
        product={product.id}
        productName={product.name}
        kind={kind}
        features={kind === "task" ? props.data.features.filter((row) => row.status !== "dropped").map((row) => ({ id: row.id, name: row.name })) : undefined}
        close={() => setOpen(false)}
        made={() => {
          setOpen(false);
          props.again();
        }}
      />
    ) : null,
  };
}

// ---- budget and dates ----

type Release = Configure["releases"][number];

/** The figure in a Release's SPENT column: beside a cap, what counts against that cap, as the Product's page
 *  draws it; with no cap, what was spent in its own dates. */
export function releaseSpent(row: ReleaseRow): string {
  if (row.cap_cents !== null && row.spent_whole_cents !== null) return money(row.spent_whole_cents);
  return row.spent_cents !== null ? money(row.spent_cents) : "";
}

/** What is said beside a Release's figures. */
export function releaseNote(row: ReleaseRow): string {
  if (row.state === "met") return "met; its figures are as they stood then";
  if (row.state === "dropped") return "set aside";
  const said: string[] = [];
  if (row.current) said.push("current");
  if (row.starts === null && row.due === null) said.push("outside every figure until it has dates");
  else if (row.starts === null) said.push("outside every figure until it has a start date too");
  else if (row.due === null) said.push("outside every figure until it has a due date too");
  // Two figures are never left to be read as one: which is in the column is said.
  if (row.cap_cents !== null && row.spent_whole_cents !== null) {
    said.push("spent is what counts against its budget" + (row.spent_cents !== null && row.spent_cents !== row.spent_whole_cents ? "; " + money(row.spent_cents) + " in its own dates" : ""));
  } else if (row.spent_cents !== null) {
    said.push("spent in its own dates");
  }
  return said.join("; ");
}

/** A Release's start, due date and cap, open in place. Only what he changed is sent. */
function ReleaseBoxes(props: { product: string; row: Release; acts: Acts; close: () => void }) {
  const row = props.row;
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
      if (capMoved) await change("change", cents === null ? { product: props.product, thing: row.id, clear: ["cap_cents"], rev: row.rev } : { product: props.product, thing: row.id, cap_cents: cents, rev: row.rev });
      if (dated) await change("give", { product: props.product, what: "date", release: row.id, ...dates });
    });
    if (ended !== "refused") props.close();
  }

  return (
    <tr class="ed">
      <td class="id">{row.id}</td>
      <td>
        <input class="in" type="date" aria-label={"Start of " + row.id} value={starts} onInput={(e) => setStarts(e.currentTarget.value)} />
      </td>
      <td>
        <input class="in" type="date" aria-label={"Due date of " + row.id} value={due} onInput={(e) => setDue(e.currentTarget.value)} />
      </td>
      <td class="amt">
        <input class="in amt" aria-label={"Budget of " + row.id + ", in dollars"} placeholder="budget" value={cap} onInput={(e) => setCap(e.currentTarget.value)} inputMode="decimal" autocomplete="off" />
      </td>
      <td class="amt">{releaseSpent(row)}</td>
      <td class="nt">Leave one empty and it has none.</td>
      <td class="act">
        <Lnk press={() => void save()} disabled={props.acts.busy}>
          Save
        </Lnk>
        <Lnk press={props.close}>Cancel</Lnk>
      </td>
    </tr>
  );
}

function Budget(props: TabProps) {
  const { product, budget, releases, frame } = props.data;
  const [open, setOpen] = useState<Id | null>(null);
  const openRelease = releases.find((row) => row.id === open) ?? null;
  useTellOpenRow(openRelease !== null ? { id: openRelease.id, name: openRelease.name } : null);
  const add = useAdd(props, "release");
  const live = releases.filter((row) => row.state !== "dropped");
  // A Release is dated when it has both its dates: with one, it is still outside every figure.
  const undated = live.filter((row) => row.starts === null || row.due === null).length;
  const spent = budget.spent;
  // The cap shown is the one Velocity uses; where another Release's cap is nearer, the work stops there first.
  const nearRelease = spent.nearest_cap !== null && (spent.nearest_cap.cap_cents !== budget.cap_cents || !budget.capped.includes(spent.nearest_cap.release)) ? spent.nearest_cap : null;
  // The Product's own budget, above its Releases': where it is the nearer, it is the one the work stops at first.
  const own = frame.banner?.product_cap ?? null;
  // With a budget of the Product's own, that is the figure under "The Product", and the nearest Release's is always said beside it.
  const near = own !== null && own.nearest ? { cap_cents: own.cap_cents, room_cents: own.room_cents, release: product.name + "'s own" } : own !== null ? spent.nearest_cap : nearRelease;
  return (
    <>
      <Section page={PAGE} name="product" title="The Product" fact={<>{tilded(approx(money(spent.total_cents), spent.approx))} spent</>} first>
      {props.lead}
      <p class="fine cfh">
        <span>
          {live.length - undated} of its Releases have both dates.
          {undated > 0 && " " + undated + " without are outside every figure until they have them."}
        </span>
      </p>
      <div class="facts cf">
        <div class="cap">
          <b>{own !== null ? money(own.cap_cents) : budget.cap_cents !== null ? money(budget.cap_cents) : "no budget"}</b>
          {own !== null
            ? "Budget: " + product.name + "'s own. " + (budget.cap_cents === null ? "No Release has one." : (budget.capped.length > 0 ? "That of " + budget.capped.join(", ") : "A Release's") + " is " + money(budget.cap_cents) + ".")
            : budget.cap_cents === null
              ? "No Release has a budget."
              : "Budget" + (budget.capped.length > 0 ? ": that of " + budget.capped.join(", ") : "") + "."}{" "}
          A Release's budget is changed in its row below; the Product's own, on the Product's page under Budget.
          {near !== null && (
            <span class="nearest">
              {" "}
              The work is paused first at the nearest budget, {money(near.cap_cents)} ({near.release}); {near.room_cents > 0 ? money(near.room_cents) + " is left." : "nothing is left under it."}
            </span>
          )}
        </div>
        <div class="spent">
          <b>{tilded(approx(money(spent.total_cents), spent.approx))}</b>
          Spent so far
          {spent.figure_as_of_ms !== null && spent.figure_cents !== null
            ? ", by your figure of " + stampOf(spent.figure_as_of_ms, frame.zone) + " (" + money(spent.figure_cents) + ") and what is estimated since."
            : ": you have given no figure yet, so all of it is estimated."}
          <br />
          <a class="lnk" href={"/p/" + encodeURIComponent(product.id) + "/cost"}>
            Give a new figure
          </a>
        </div>
        <div class="dates">
          <b>{budget.starts !== null && budget.due !== null ? budget.starts + " to " + budget.due : budget.due !== null ? "due " + dayOf(budget.due) : "no dates"}</b>
          Its dates: those of its dated Releases.
        </div>
      </div>
      </Section>
      <Section page={PAGE} name="by-release" title="By Release" fact={live.filter((row) => row.state === "open").length + " open \u00b7 its start, its due date and its budget"} right={add.button}>
      <div class="card cf">
        {add.form}
        <table class="bt">
          <thead>
            <tr>
              <th>Release</th>
              <th>Start</th>
              <th>Due</th>
              <th class="amt">Budget</th>
              <th class="amt">Spent</th>
              <th></th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {releases.map((row) =>
              open === row.id ? (
                <ReleaseBoxes key={row.id} product={product.id} row={row} acts={props.acts} close={() => setOpen(null)} />
              ) : (
                <tr key={row.id} class={row.state === "dropped" ? "gone" : undefined}>
                  <td class="id">
                    <a href={row.href}>{row.id}</a>
                  </td>
                  <td class="nw">{row.starts ?? UNSET}</td>
                  <td class="nw">{row.due ?? UNSET}</td>
                  <td class="amt">{row.cap_cents !== null ? money(row.cap_cents) : UNSET}</td>
                  <td class="amt">{releaseSpent(row)}</td>
                  <td class="nt">{releaseNote(row)}</td>
                  <td class="act">
                    {props.can && row.state !== "dropped" && (
                      <Lnk
                        press={() => {
                          props.acts.say(null);
                          setOpen(row.id);
                        }}
                      >
                        {row.starts !== null || row.due !== null || row.cap_cents !== null ? "Change" : "Set them"}
                      </Lnk>
                    )}
                  </td>
                </tr>
              ),
            )}
          </tbody>
        </table>
        {releases.length === 0 && <p class="fine">This Product has no Release yet.</p>}
        <Said acts={props.acts} />
        <p class="fine">Or say it to the Provost Agent: it changes these same rows. Every change shows in what changed, for you to confirm.</p>
      </div>
      </Section>
    </>
  );
}

// ---- Outcomes, Releases, Features, Tasks ----

/** One row of a table of things, as the tab draws it. */
interface Line {
  id: Id;
  name: string;
  href: string;
  rev: number;
  /** The cells after the id, in the order of the heads. */
  cells: { text: string; quiet?: boolean; number?: boolean }[];
  /** Set aside already: drawn struck through, with nothing to press. */
  gone: boolean;
  /** Done work: it can be renamed, and is not moved or set aside. */
  fixed: boolean;
  /** A Feature, whose Outcome and Release he may change. */
  feature: FeatureRow | null;
  /** A Feature the agents parked: nothing works it until it is set building again, at one press on its row. */
  parked?: boolean;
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

/** A row open in place: its name, its words, where a Feature sits, and setting it aside. */
function OpenLine(props: { data: Configure; line: Line; span: number; acts: Acts; close: () => void }) {
  const line = props.line;
  const product = props.data.product.id;
  const [name, setName] = useState(line.name);
  const [words, setWords] = useState("");
  const [outcome, setOutcome] = useState(line.feature?.outcome ?? NONE);
  const [release, setRelease] = useState(line.feature?.release ?? NONE);
  const [aside, setAside] = useState(false);
  const [deleting, setDeleting] = useState(false);
  // What the kernel says goes with it (asks that lapse, what still names it, runs it does not end).
  const [goesWith, setGoesWith] = useState("");
  const onLine = props.data.frame.in_view !== null && !props.data.frame.in_view.main ? props.data.frame.in_view.n : null;

  async function askDelete(): Promise<void> {
    setDeleting(true);
    setGoesWith(await askThingPreview(product, line.id, onLine));
  }

  async function deleteIt(): Promise<void> {
    const ended = await props.acts.run(() => deleteThing(product, line.id, onLine));
    if (ended !== "refused") props.close();
  }

  async function save(): Promise<void> {
    if (name.trim() === "") return props.acts.say("It needs a name.");
    const named: ChangeBody = { product, thing: line.id, rev: line.rev };
    if (name.trim() !== line.name) named.name = name.trim();
    if (words.trim() !== "") named.text = words;
    const changed = named.name !== undefined || named.text !== undefined;
    const moved = line.feature !== null && !line.fixed ? moveOf(line.feature, outcome, release) : null;
    if (!changed && moved === null) return props.close();
    const ended = await props.acts.run(async () => {
      if (changed) await change("change", named);
      // The first change carries the revision this page read. A move that follows it at once is his same act, and carries none.
      if (moved !== null) await change("move", { product, thing: line.id, ...moved, ...(changed ? {} : { rev: line.rev }) });
    });
    if (ended !== "refused") props.close();
  }

  async function setItAside(): Promise<void> {
    const ended = await props.acts.run(() => change("drop", { product, thing: line.id }));
    if (ended !== "refused") props.close();
  }

  const releases = props.data.releases.filter((row) => row.state === "open" || row.id === line.feature?.release);
  return (
    <tr class="ed">
      <td class="id">{line.id}</td>
      <td colspan={props.span}>
        <div class="edr">
          <input class="in w fx" aria-label={"Name of " + line.id} value={name} onInput={(e) => setName(e.currentTarget.value)} autocomplete="off" />
          {line.feature !== null && !line.fixed && (
            <>
              <label for={"cf-o-" + line.id}>Outcome</label>
              <select id={"cf-o-" + line.id} value={outcome} onChange={(e) => setOutcome(e.currentTarget.value)}>
                <option value={NONE}>none</option>
                {props.data.outcomes.map((row) => (
                  <option key={row.id} value={row.id}>
                    {row.id}
                  </option>
                ))}
              </select>
              <label for={"cf-r-" + line.id}>Release</label>
              <select id={"cf-r-" + line.id} value={release} onChange={(e) => setRelease(e.currentTarget.value)}>
                <option value={NONE}>none</option>
                {releases.map((row) => (
                  <option key={row.id} value={row.id}>
                    {row.id}
                  </option>
                ))}
              </select>
            </>
          )}
          <Lnk press={() => void save()} disabled={props.acts.busy}>
            Save
          </Lnk>
          <Lnk press={props.close}>Cancel</Lnk>
          {line.fixed ? <span class="nt">Done work is not moved or set aside.</span> : !aside && <Lnk press={() => setAside(true)}>Set aside</Lnk>}
          {!deleting && <Lnk press={() => void askDelete()}>Delete&hellip;</Lnk>}
        </div>
        <textarea class="ta rowwords" rows={2} aria-label={"Words of " + line.id} placeholder="Its words, if they change. Left empty, they stay as they are." value={words} onInput={(e) => setWords(e.currentTarget.value)} />
        {aside && (
          <p class="aside">
            Set {line.id} aside? It is kept, as dropped, and counts in nothing.
            <Lnk press={() => void setItAside()} disabled={props.acts.busy}>
              Yes, set it aside
            </Lnk>
            <Lnk press={() => setAside(false)}>No</Lnk>
          </p>
        )}
        {deleting && (
          <p class="aside deleting">
            {deleteThingWords(line.id)}
            {goesWith !== "" && <span class="more"> {goesWith}</span>}
            <Lnk press={() => void deleteIt()} disabled={props.acts.busy}>
              Yes, delete it
            </Lnk>
            <Lnk press={() => setDeleting(false)}>No</Lnk>
          </p>
        )}
      </td>
    </tr>
  );
}

const TITLE: Record<string, { title: string; kind: NewKind; heads: { label: string; number?: boolean }[]; foot: string }> = {
  outcomes: { title: "Outcomes", kind: "outcome", heads: [{ label: "Outcome" }, { label: "Name" }, { label: "Features done", number: true }], foot: "" },
  releases: { title: "Releases", kind: "release", heads: [{ label: "Release" }, { label: "Name" }, { label: "Features done", number: true }], foot: "Their dates and budgets are under Budget and dates. " },
  features: { title: "Features", kind: "feature", heads: [{ label: "Feature" }, { label: "Name" }, { label: "Outcome" }, { label: "Release" }, { label: "State" }], foot: "" },
  tasks: { title: "Tasks", kind: "task", heads: [{ label: "Task" }, { label: "What" }, { label: "Feature" }, { label: "" }, { label: "State" }, { label: "How it closed" }], foot: "A Task is a note of something owed on a Feature; the Feature is done only when none is open. " },
};

function linesOf(data: Configure, tab: TabKey): Line[] {
  if (tab === "outcomes") {
    return data.outcomes.map((row) => ({ id: row.id, name: row.name, href: row.href, rev: row.rev, cells: [{ text: row.name }, { text: ofWords(row.features_done, row.features_total), number: true }], gone: false, fixed: row.achieved, feature: null }));
  }
  if (tab === "releases") {
    return data.releases.map((row) => ({ id: row.id, name: row.name, href: row.href, rev: row.rev, cells: [{ text: row.name }, { text: ofWords(row.features_done, row.features_total), number: true }], gone: row.state === "dropped", fixed: row.state === "met", feature: null }));
  }
  if (tab === "features") {
    return data.features.map((row) => ({
      id: row.id,
      name: row.name,
      href: row.href,
      rev: row.rev,
      cells: [{ text: row.name }, { text: row.outcome ?? "none", quiet: true }, { text: row.release ?? "none", quiet: true }, { text: row.status, quiet: true }],
      gone: row.status === "dropped",
      fixed: row.status === "done",
      feature: row,
      parked: row.status === "parked",
    }));
  }
  return data.tasks.map((row) => ({
    id: row.id,
    name: row.name,
    href: row.href,
    rev: row.rev,
    cells: [{ text: row.name }, { text: row.features.join(", ") || "none", quiet: true }, { text: row.loop ?? "", quiet: true }, { text: taskState(row), quiet: true }, { text: row.result ?? "", quiet: true }],
    gone: row.state === "dropped",
    fixed: row.state === "finished",
    feature: null,
  }));
}

function Things(props: TabProps & { tab: TabKey; record:string|null }) {
  const [open, setOpen] = useState<Id | null>(()=>props.can && linesOf(props.data,props.tab).some(line=>line.id===props.record&&!line.gone)?props.record:null);
  const shape = TITLE[props.tab]!;
  const add = useAdd(props, shape.kind);
  const lines = linesOf(props.data, props.tab);
  const openLine = lines.find((line) => line.id === open) ?? null;
  useTellOpenRow(openLine !== null ? { id: openLine.id, name: openLine.name } : null);
  const label = props.data.frame.banner?.pace.label ?? "loop";
  const history = "/p/" + encodeURIComponent(props.data.product.id) + "/history";
  return (
    <Section page={PAGE} name={props.tab} title={shape.title} fact={String(lines.length)} right={add.button} first>
    {props.lead}
    <div class="card cf">
      {add.form}
      {lines.length === 0 ? (
        <p class="fine">This Product has none yet.</p>
      ) : (
        <table>
          <thead>
            <tr>
              {shape.heads.map((head, i) => (
                <th key={i} class={head.number ? "n" : undefined}>
                  {props.tab === "tasks" && i === 3 ? "Made in " + label : head.label}
                </th>
              ))}
              <th></th>
            </tr>
          </thead>
          <tbody>
            {lines.map((line) =>
              open === line.id ? (
                <OpenLine key={line.id} data={props.data} line={line} span={line.cells.length + 1} acts={props.acts} close={() => setOpen(null)} />
              ) : (
                <tr key={line.id} class={line.gone ? "gone" : undefined}>
                  <td class="id">
                    <a href={line.href}>{line.id}</a>
                  </td>
                  {line.cells.map((cell, i) => (
                    <td key={i} class={cell.number ? "n" : cell.quiet ? "q" : undefined}>
                      {cell.text}
                    </td>
                  ))}
                  <td class="act">
                    {line.gone ? (
                      <span class="nt">set aside</span>
                    ) : (
                      props.can && (
                        <>
                          {line.parked === true && (
                            <>
                              <Lnk press={() => void props.acts.run(() => change("change", { product: props.data.product.id, thing: line.id, state: "building", rev: line.rev }))}>Set it building again</Lnk>{" "}
                            </>
                          )}
                          <Lnk
                            press={() => {
                              props.acts.say(null);
                              setOpen(line.id);
                            }}
                          >
                            Change
                          </Lnk>
                        </>
                      )
                    )}
                  </td>
                </tr>
              ),
            )}
          </tbody>
        </table>
      )}
      <Said acts={props.acts} />
      <p class="fine">
        {shape.foot}Open a row with Change: it can be renamed there, and what is not yet done can be moved or set aside. Earlier values are in <a href={history}>history</a>. Or say it to the Provost Agent.
      </p>
    </div>
    </Section>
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
      <Section page={PAGE} name="stands" title="Standing instructions" fact={String(stands.length)} first>
      {props.lead}
      <div class="card cf stands">
        <p class="fine first">What you said once, for every time. Each agent it bears on is told it.</p>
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
        <p class="fine">To add one, say it to the Provost Agent, as in &ldquo;From now on, &hellip;&rdquo;. It is listed here with the words that made it.</p>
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
  if (agent === undefined) return null;
  const choices = agents ?? [];
  const own = !!product.agent_model || !(agent.default && agent.command_default);
  return (
    <Section page={PAGE} name="agent" title="Coding agent" fact={agentFact(agent) + (product.agent_model ? " · " + product.agent_model : "")} first>
      {props.locked}
      <div class="card cf agents">
        <p class="fine first">It takes hold at the next session started.</p>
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
  const record=new URLSearchParams(props.route.address.split("?")[1]).get("record");
  const acts = useActs(props.again);
  const line = lineOf(props.route);
  // A refusal said on one tab is not carried to the next.
  useEffect(() => acts.say(null), [tab]);
  const locked = data.frame.banner?.record.read_only ?? false;
  // What stood above the tabs: said at the head of the first Section of the tab on view.
  const lockedSaid = locked ? <p class="fine locked">This Product can only be read here, so nothing on this page can be changed.</p> : null;
  const lead = (
    <>
      {lockedSaid}
      <p class="fine hint">
        Change a row here, or say it to the <Tell />: both change the same rows.
      </p>
    </>
  );
  const share: TabProps = { data, acts, can: !locked, again: props.again, lead, locked: lockedSaid };
  return (
    <div class="configure">
      {/* Each tab is its own part: a row left open on one is not open on the next. */}
      {tab === "budget" ? (
        <Budget key="budget" {...share} />
      ) : tab === "stands" ? (
        <Stands key="stands" {...share} />
      ) : tab === "agent" ? (
        <Agent key="agent" {...share} />
      ) : tab === "documents" ? (
        <OtherDocs key="documents" page={PAGE} name="documents" title="Documents" product={data.product.id} line={line} zone={data.frame.zone} can={!locked} note="the vision, the way of working, and each thing's own; a row opens in place" none="This Product has no document yet." stamp={data.frame.change} first />
      ) : (
        <Things key={tab+record} record={record} {...share} tab={tab} />
      )}
      {/* Deleting the Product is his alone and is done here: quiet, at the foot, with what goes said first. */}
      {tab === "budget" && !locked && line === null && (
        <Section page={PAGE} name="delete" title="Delete this Product" fact="cannot be taken back">
          <DeleteProduct product={data.product.id} name={data.product.name} remote={data.product.remote !== null} running={data.frame.banner?.product.running ?? 0} />
        </Section>
      )}
    </div>
  );
}

/** What the navigation bar holds: the tabs, each list with how many it holds. */
function nav(data: Configure): NavDef {
  return {
    tabs: [
      { key: "budget", label: "Budget and dates" },
      { key: "outcomes", label: "Outcomes", count: data.outcomes.length },
      { key: "releases", label: "Releases", count: data.releases.length },
      { key: "features", label: "Features", count: data.features.length },
      { key: "tasks", label: "Tasks", count: data.tasks.length },
      { key: "stands", label: "Standing instructions", count: data.stands.length },
      { key: "documents", label: "Documents" },
      // From a kernel that names the coding agent; an older one gives none, and there is no tab.
      ...(data.agent !== undefined ? [{ key: "agent", label: "Coding agent" }] : []),
    ],
  };
}

export const page: PageDef<Configure> = {
  read: (route) => read<Configure>("configure", { product: route.product, line: lineOf(route) }),
  frame: (data) => data.frame,
  nav,
  View,
};
