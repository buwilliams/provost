// The variations of one thing, side by side: a column for each line, and the same rows in the same order
// for every column (what it tries; that level's own figures; what differs; on DEV; choose). One read, `place` with
// `compare`: every figure and every word of his here is the kernel's. The acts on a line are the same parts the
// thing's own page draws (parts/lines.tsx).

import "./detailPages.css";
import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { change, read } from "../api";
import type { BringBackVariation, BroughtBackVariation, Compare, CompareColumn, Compared, DeleteVariation, DeletedVariation, LineRow } from "../api";
import { Tilde } from "../frame/Banner";
import { lineName, lineOf } from "../frame/page";
import type { NavDef, PageDef, PageProps } from "../frame/page";
import { estimateWords, minutes, standardWords, standingWords, velocityFigure } from "../format";
import { Choose, ChosenState, DevSlot, NewVariation, PutNotHere, SaidLine, Undo, actsOf, choosingWords, triesWords } from "../parts/lines";
import type { LineActs, Said } from "../parts/lines";
import { capital, ofWords } from "../parts/rows";
import { Section } from "../parts/Section";
import "./sections-c.css";

const PAGE = "variations";

const NONE = <span class="none">no figures yet</span>;
const DASH = <span class="none">&ndash;</span>;

type Level = Compare["level"];

/** The rows of the level's own figures, in the order every column draws them. */
export const FIGURE_ROWS: Record<Level, string[]> = {
  product: ["Velocity", "Pace", "Estimate for completion"],
  outcome: ["Features done", "Acceptance check"],
  feature: ["Tasks", "State"],
};

const CHECK: Record<"passed" | "failed" | "none", string> = { passed: "Passed", failed: "Failed", none: "None yet" };

function Figure(props: { figure: ComponentChildren; words?: string }) {
  return (
    <>
      <b>{props.figure}</b>
      {props.words !== undefined && props.words !== "" && <small>{props.words}</small>}
    </>
  );
}

/** One figure of a column, by its row: the same formatters the banner uses, "no figures yet" where there is none. */
function figureCell(column: CompareColumn, row: number): ComponentChildren {
  const s = column.standing;
  if (s.level === "product") {
    if (row === 0) {
      const figure = velocityFigure(s.velocity.value, s.velocity.standing);
      if (figure === null) return NONE;
      return (
        <Figure
          figure={
            <>
              {figure}
              {s.velocity.approx && <Tilde />}
            </>
          }
          words={standingWords(s.velocity.standing)}
        />
      );
    }
    if (row === 1) return s.pace.last === null ? NONE : <Figure figure={minutes(s.pace.last.minutes)} words={standardWords(s.pace.standard_minutes)} />;
    const words = estimateWords(s.estimate);
    if (words.figure === null) return <span class="none">{words.words}</span>;
    return (
      <Figure
        figure={
          <>
            {words.figure}
            {words.approx && <Tilde />}
          </>
        }
        words={words.words}
      />
    );
  }
  if (s.level === "outcome") {
    if (row === 0) return <Figure figure={s.features_total ? ofWords(s.features_done, s.features_total) : "—"} words={s.achieved ? "achieved" : ""} />;
    return <Figure figure={CHECK[s.test]} />;
  }
  if (row === 0) return <Figure figure={ofWords(s.tasks_done, s.tasks_total)} words={column.differs !== null ? s.tasks_own + " of its own" : ""} />;
  if (s.status === null) return <span class="none">Not in this line</span>;
  const more = [s.check !== "none" ? "check " + s.check : "", s.tasks_open > 0 ? s.tasks_open + (s.tasks_open === 1 ? " Task open" : " Tasks open") : ""].filter((part) => part !== "");
  return <Figure figure={capital(s.status)} words={more.join(" · ")} />;
}

/** What differs from the base line: commits of its own, the documents named, the things linked. */
function Differs(props: { column: CompareColumn }) {
  const differs = props.column.differs;
  if (differs === null) return DASH;
  const commits = differs.commits === null ? "Commits of its own: not known yet" : differs.commits === 0 ? null : differs.commits === 1 ? "1 commit of its own" : differs.commits + " commits of its own";
  if (commits === null && differs.documents.length === 0 && differs.things.length === 0) return <span class="none">Nothing yet.</span>;
  return (
    <ul class="dif">
      {commits !== null && <li>{commits}</li>}
      {differs.documents.length > 0 && <li>Documents: {differs.documents.join(", ")}</li>}
      {differs.things.length > 0 && (
        <li>
          {differs.things.map((thing, i) => (
            <>
              {i > 0 && ", "}
              <a class="vact" href={thing.href} title={thing.name}>
                {thing.id}
              </a>
            </>
          ))}
        </li>
      )}
    </ul>
  );
}

/** A column's head, as the switch names its segments: "Main line", or the letter. */
function columnName(line: LineRow): string {
  return line.main ? "Main line" : (line.letter ?? "Earlier main line");
}

/** Where a line stands in one line of words, for a row of what is kept. */
function standingLine(column: CompareColumn): string {
  const s = column.standing;
  if (s.level === "product") {
    const figure = velocityFigure(s.velocity.value, s.velocity.standing);
    return figure === null ? "No figures yet" : "Velocity " + figure + (s.pace.last !== null ? " · Pace " + minutes(s.pace.last.minutes) : "");
  }
  if (s.level === "outcome") return (s.features_total ? ofWords(s.features_done, s.features_total) + " Features done · acceptance check: " : "Acceptance check: ") + CHECK[s.test].toLowerCase();
  return (s.status !== null ? capital(s.status) + " · " : "") + ofWords(s.tasks_done, s.tasks_total) + " Tasks";
}

/** "Delete…": the one act that cannot be taken back. It says what goes and what stays, and asks for the letter typed. */
function Delete(props: { line: LineRow; acts: LineActs; close: () => void }) {
  const { line, acts } = props;
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const letter = line.letter ?? "";

  async function submit(event: Event): Promise<void> {
    event.preventDefault();
    if (busy) return;
    if (typed.trim() !== letter) {
      setRefusal("Type its letter, " + letter + ", to delete it. Nothing is deleted.");
      return;
    }
    setBusy(true);
    setRefusal(null);
    try {
      const body: DeleteVariation = { product: acts.product.id, variation: line.n, name: typed.trim() };
      const answer = await change<DeletedVariation>("delete", body);
      acts.said({ act: "deleted", letter, answer });
      acts.again();
    } catch (error) {
      setRefusal(error instanceof Error ? error.message : String(error));
      setBusy(false);
    }
  }

  return (
    <form class="del" onSubmit={submit}>
      <p>
        <b>Delete {lineName(line)} for good.</b> Its branch, its working copy and its own documents go, and no page shows it again. What it cost stays counted, and the entry that it was deleted stays in the history. This is the one act that cannot be taken back.
      </p>
      <p>
        <label>
          Type its letter, {letter}, to delete it: <input type="text" value={typed} aria-label={"The letter of the variation to delete: " + letter} onInput={(e) => setTyped(e.currentTarget.value)} />
        </label>{" "}
        <button class="btn sm dodelete" type="submit" disabled={busy}>
          Delete it
        </button>{" "}
        <button class="btn sm" type="button" onClick={props.close}>
          Keep it
        </button>
      </p>
      {refusal !== null && (
        <p class="err" role="alert">
          {refusal}
        </p>
      )}
    </form>
  );
}

/** A line that is not in the columns: set aside and kept, or landed. Quiet, with the way back and the explicit delete. */
function KeptRow(props: { column: CompareColumn; acts: LineActs }) {
  const { column, acts } = props;
  const line = column.line;
  const [deleting, setDeleting] = useState(false);
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);

  async function bringBack(): Promise<void> {
    if (busy) return;
    setBusy(true);
    setRefusal(null);
    try {
      const body: BringBackVariation = { product: acts.product.id, variation: line.n, state: "live" };
      const answer = await change<BroughtBackVariation>("change", body);
      acts.said({ act: "brought_back", line: answer.line });
      acts.again();
    } catch (error) {
      setRefusal(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div class={"vrow " + line.state} data-line={line.n}>
      <span class="nm">
        <b>{capital(lineName(line))}</b>
      </span>
      <span class="w">{column.tries !== null ? "“" + triesWords(column.tries) + "”" : "The line as it stood."}</span>
      <span class="s">
        {line.state === "landed" || line.chosen !== null ? <ChosenState line={line} acts={acts} /> : "Set aside"}
        {" · "}
        {standingLine(column)}
      </span>
      <span class="a">
        {column.can_undo && !acts.locked && <Undo line={line} acts={acts} />}
        {column.can_bring_back && !acts.locked && (
          <button class="btn sm vact bringback" type="button" disabled={busy} title="It stands beside the line it was made from again, and can be chosen" onClick={() => void bringBack()}>
            Bring it back
          </button>
        )}
        {column.can_delete && line.letter !== null && !acts.locked && !deleting && (
          <button class="btn sm q delete" type="button" onClick={() => setDeleting(true)}>
            Delete&hellip;
          </button>
        )}
      </span>
      {deleting && <Delete line={line} acts={acts} close={() => setDeleting(false)} />}
      {refusal !== null && (
        <span class="err" role="alert">
          {refusal}
        </span>
      )}
    </div>
  );
}

/** The "Choose" cell of a column: the base line named, a choice already made with its undo, or the way to choose. */
function ChooseCell(props: { column: CompareColumn; base: boolean; acts: LineActs }) {
  const { column, acts } = props;
  const line = column.line;
  const undo = column.can_undo && !acts.locked ? <Undo line={line} acts={acts} /> : null;
  if (props.base) {
    return (
      <>
        <span class="is">{line.main ? "The main line" : capital(lineName(line))}</span>
        {line.main && line.letter !== null && (
          <span class="was">
            was variation {line.letter}
            {line.words !== null ? ": “" + triesWords(line.words) + "”" : ""}
            {line.made_from !== null ? ", chosen by you" : ""}
          </span>
        )}
        {undo}
      </>
    );
  }
  if (line.chosen !== null) {
    return (
      <>
        <ChosenState line={line} acts={acts} />
        {undo}
      </>
    );
  }
  if (column.can_choose && !acts.locked) return <Choose line={line} acts={acts} />;
  return DASH;
}

type At = Compared;

function View(props: PageProps<At>) {
  const { frame, compare } = props.data;
  const [said, setSaid] = useState<Said | null>(null);
  const [adding, setAdding] = useState(false);
  const acts = actsOf(frame, props.route.put, setSaid, props.again);
  const product = frame.banner?.product ?? null;
  if (acts === null || product === null) return null;

  const of = compare.of;
  const name = of.kind === "product" ? of.name : of.id;
  const columns = compare.columns;
  const live = columns.filter((column, i) => i === 0 || column.line.state === "live");
  const kept = columns.filter((column, i) => i > 0 && column.line.state !== "live");
  const variations = live.length - 1;
  const base = columns[0]?.line ?? null;
  const offDev = live.some((column, i) => i > 0 && column.line.dev.state === "not_on_dev");
  const figures = FIGURE_ROWS[compare.level];

  function row(label: string, cell: (column: CompareColumn, i: number) => ComponentChildren) {
    return (
      <tr data-row={label}>
        <td class="rh">{label}</td>
        {live.map((column, i) => (
          <td key={column.line.n} data-line={columnName(column.line)} class={column.line.in_view ? "iv" : undefined}>
            {cell(column, i)}
          </td>
        ))}
      </tr>
    );
  }

  return (
    <>
      <div class="overviewHead"><h1>Compare variations</h1></div>
      <Section
        page={PAGE}
        name="side-by-side"
        title="Side by side"
        fact={name + (of.kind === "product" ? "" : " " + of.name) + " \u00b7 " + (variations === 0 ? "one line, no variation" + (kept.length > 0 ? " now" : " yet") : "the main line and " + variations + (variations === 1 ? " variation" : " variations"))}
        right={
          !acts.locked && (
            <button class="add newvar" type="button" aria-expanded={adding} onClick={() => setAdding(true)}>
              + New variation
            </button>
          )
        }
      >
      <p class="fine what">{variations > 0 ? choosingWords(compare.level) : kept.length > 0 ? "One line now. What was set aside is kept, below." : name + " has one line, and no variation yet."}</p>
      {adding && <NewVariation product={product.id} productName={product.name} of={of.kind === "product" ? null : of.id} called={name} base={base} banner={frame.banner} close={() => setAdding(false)} />}
      <SaidLine said={said} acts={acts} />
      <PutNotHere lines={compare.columns.map((column) => column.line)} put={acts.put} />
      {variations === 0 && kept.length === 0 ? (
        <div class="card">
          <p class="q1">
            A variation is another line for {name}, beside the main line. It has all its own data. It goes on DEV only when you put it there.
          </p>
          <p class="sub2 how">
            Start one from your words, here or in the Provost Agent. Once there is one, the lines are set side by side on this page: what each tries, where it stands, what differs, and whether it is on DEV.
          </p>
        </div>
      ) : (
        <div class="card cmpw">
          <table class={"cmp n" + Math.min(live.length, 8)}>
            <colgroup>
              <col class="lb" />
              {live.map((column) => (
                <col key={column.line.n} />
              ))}
            </colgroup>
            <thead>
              <tr>
                <th></th>
                {live.map((column) => (
                  <th key={column.line.n} class={column.line.in_view ? "iv" : undefined}>
                    <span class="tl">
                      <b>{columnName(column.line)}</b>
                      {column.line.in_view && <span class="tag">in view</span>}
                    </span>
                    <a class="btn sm vact op" href={column.line.href} title={"Open " + name + " with this line in view"}>
                      Open {name}
                      {column.line.main ? "" : column.line.letter !== null ? " in " + column.line.letter : " in the earlier main line"} &rsaquo;
                    </a>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {row("What it tries", (column) => (column.tries !== null ? <span class="wt4" title={column.tries}>&ldquo;{triesWords(column.tries)}&rdquo;</span> : <span class="none">The line as it stands.</span>))}
              {figures.map((label, n) => row(label, (column) => figureCell(column, n)))}
              {row("What differs in the product", (column) => (
                <Differs column={column} />
              ))}
              {row("On DEV", (column) => (
                <DevSlot line={column.line} acts={acts} />
              ))}
              {row("Choose", (column, i) => (
                <ChooseCell column={column} base={i === 0} acts={acts} />
              ))}
            </tbody>
          </table>
        </div>
      )}
      {offDev && <p class="fine offdev">A variation that is not on DEV can be checked by where it stands; it cannot be looked at.</p>}
      </Section>
      {kept.length > 0 && (
        <Section page={PAGE} name="kept" title="Set aside or landed, and kept" fact={kept.length + " \u00b7 nothing in them runs; all of each is kept"}>
          <div class="card vp">
            {kept.map((column) => (
              <KeptRow key={column.line.n} column={column} acts={acts} />
            ))}
          </div>
        </Section>
      )}
      {compare.below.length > 0 && (
        <Section page={PAGE} name="below" title={"Lower down in " + name} fact={compare.below.length + " also with variations"}>
        <p class="fine below">
          Lower down in {name}, also with variations:{" "}
          {compare.below.map((low, i) => (
            <>
              {i > 0 && "   "}
              <a class="go" href={low.href} title={low.thing.name}>
                {low.thing.id} &middot; {low.variations}, {low.on_dev === 0 ? "none on DEV" : low.on_dev + " on DEV"}
              </a>
            </>
          ))}
          . They belong to the line they were made from: choose another, and they are set aside with it, off DEV.
        </p>
        </Section>
      )}
    </>
  );
}

/** The bar names the page: one view, so one tab. */
const nav = (): NavDef => ({ tabs: [{ key: "variations", label: "Variations" }] });

export const page: PageDef<At> = {
  read: (route) => read<At>("place", { product: route.product, thing: route.thing, line: lineOf(route), compare: "true" }),
  frame: (data) => data.frame,
  nav,
  View,
};
