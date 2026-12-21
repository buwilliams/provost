// The kernel supplies one comparison column per line. Each becomes a row in the
// shared collection, with the figures and actions available at this level.
import { lineHref, variationName } from "../frame/crumbs";
import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { oneLine } from "../parts/question";
import { Collection } from "../parts/Collection";
import type { Column } from "../parts/Collection";
import type { ComponentChildren } from "preact";
import { useContext, useState } from "preact/hooks";
import { change, read } from "../api";
import type { BringBackVariation, BroughtBackVariation, Compare, CompareColumn, Compared, DeleteVariation, DeletedVariation, LineRow } from "../api";
import { Tilde } from "../frame/Banner";
import { lineName, lineOf } from "../frame/page";
import type { NavDef, PageDef, PageProps } from "../frame/page";
import { estimateWords, minutes, standardWords, standingWords, velocityFigure } from "../format";
import { Choose, ChosenState, DevSlot, NewVariation, PutNotHere, SaidLine, Undo, actsOf, choosingWords, devWords, lineActivity, triesWords } from "../parts/lines";
import type { LineActs, Said } from "../parts/lines";
import { capital, ofWords } from "../parts/rows";
import { Section } from "../parts/Section";

const PAGE = "variations";

const NONE = <span class="none">no figures yet</span>;
const DASH = <span class="none">&ndash;</span>;

type Level = Compare["level"];

/** Progress measures for each level, in display order. */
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
  const rail = useContext(InDetailsRail);
  const differs = props.column.differs;
  if (differs === null) return DASH;
  const commits = differs.commits === null ? "Commits of its own: not known yet" : differs.commits === 0 ? null : differs.commits === 1 ? "1 commit of its own" : differs.commits + " commits of its own";
  if (commits === null && differs.documents.length === 0 && differs.things.length === 0) return <span class="none">Nothing yet.</span>;
  if (rail) return <>
    {commits && <p>{commits}</p>}
    {differs.documents.map(path => <p key={path}>{path}</p>)}
    {differs.things.length > 0 && <div class="detailGroup">
      {differs.things.map(thing => <DetailRow key={thing.href} href={thing.href} label={thing.name} note={thing.id} />)}
    </div>}
  </>;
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

function Intent({ words }: { words: string | null }) {
  const [expanded, setExpanded] = useState(false);
  if (!words) return <span class="none">The line as it stands.</span>;
  const text = triesWords(words);
  if (text.length <= 150) return <span>{text}</span>;
  return <div>
    {expanded ? text : text.slice(0, 147).trimEnd() + "…"}{" "}
    <button class="vact" type="button" aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>
      {expanded ? "Show less" : "Read more"}
    </button>
  </div>;
}

function status({ line }: CompareColumn): string {
  if (line.state === "set_aside") return "Set aside";
  if (line.state === "landed") return "Landed";
  return line.chosen ? "Chosen" : "Live";
}

function progress({ standing }: CompareColumn): number {
  if (standing.level === "product") return standing.velocity.value ?? -Infinity;
  if (standing.level === "outcome") return standing.features_done / (standing.features_total || 1);
  return standing.tasks_done / (standing.tasks_total || 1);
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

function Actions(props: { column: CompareColumn; acts: LineActs }) {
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

  if (acts.locked) return DASH;
  return (
    <div class="lineActions">
      {column.can_choose && !line.chosen && <Choose line={line} acts={acts} />}
      {column.can_undo && <Undo line={line} acts={acts} />}
      {column.can_bring_back && (
        <button class="btn sm bringback" type="button" disabled={busy} onClick={() => void bringBack()}>
          Bring it back
        </button>
      )}
      {column.can_delete && line.letter !== null && (
        deleting ? <Delete line={line} acts={acts} close={() => setDeleting(false)} /> :
          <button class="btn sm q delete" type="button" onClick={() => setDeleting(true)}>Delete&hellip;</button>
      )}
      {refusal !== null && <span class="err" role="alert">{refusal}</span>}
    </div>
  );
}

type At = Compared;

function VariationDetail({ column, scope, acts, base }: {
  column: CompareColumn; scope: string | null; acts: LineActs; base: boolean;
}) {
  const { line, standing } = column;
  const intent = column.tries ?? line.words;
  const canAct = !acts.locked && !(scope && base) && (column.can_choose || column.can_undo || column.can_bring_back || column.can_delete);
  return <article class="variations variationDetail">
    <h1>{variationName(line, scope)}</h1>
    <div class="fine">{line.chosen ? <ChosenState line={line} acts={acts} /> : status(column)}
      {line.in_view && " · in view"}
      {line.main && line.letter && " · was variation " + line.letter}</div>
    {lineActivity(line, acts.zone).map(message => <p key={message} class="fine">{message}</p>)}
    {intent && <p>{triesWords(intent)}</p>}
    <div class="detailGroup">
      <DetailRow label={"Open " + (scope ?? acts.product.name)} note="View this line" href={lineHref(line, scope)} />
    </div>
    <dl class="figures">
      {FIGURE_ROWS[standing.level].map((label, i) => <div key={label}>
        <dt>{label}</dt>
        <dd>{figureCell(column, i)}</dd>
      </div>)}
    </dl>
    {column.differs && <><h2>What differs</h2><Differs column={column} /></>}
    <h2>DEV</h2>
    <DevSlot line={line} acts={acts} />
    {canAct && <div class="detailActions">
      {column.can_choose && <p class="fine">{choosingWords(standing.level)}</p>}
      <Actions column={column} acts={acts} />
    </div>}
  </article>;
}

function View(props: PageProps<At>) {
  const { frame, compare } = props.data;
  const rail = useContext(InDetailsRail);
  const [path, search] = props.route.address.split("?");
  const selected = rail ? props.route.put?.toString() ?? new URLSearchParams(search).get("variation") : null;
  const [receipt, setReceipt] = useState<{ selection: string | null; message: Said | null }>();
  const said = receipt?.selection === selected ? receipt.message : null;
  const [adding, setAdding] = useState(false);
  const acts = actsOf(frame, props.route.put, message => setReceipt({ selection: selected, message }), props.again);
  const product = frame.banner?.product ?? null;
  if (acts === null || product === null) return null;

  const of = compare.of;
  const name = of.kind === "product" ? of.name : of.id;
  const columns = compare.columns;
  const base = columns[0]?.line ?? null;
  const scope = of.kind === "product" ? null : of.id;
  // A new line starts from the Product line in view. A Feature or Outcome
  // variation always uses its parent Product line as the starting point.
  const start = scope ? base : columns.find(row => row.line.state === "live" && row.line.in_view)?.line ?? base;
  const href = ({ line }: CompareColumn) => lineHref(line, scope);
  const nameOf = ({ line }: CompareColumn) => variationName(line, scope);
  if (selected !== null) {
    const column = columns.find(row => String(row.line.n) === selected);
    if (acts.put !== null) return <article class="variations variationDetail">
      <PutNotHere lines={columns.map(row => row.line)} put={acts.put} />
      {column && <DevSlot line={column.line} acts={acts} />}
    </article>;
    return <>
      <SaidLine said={said} acts={acts} />
      {column ? <VariationDetail key={selected} column={column} scope={scope} acts={acts} base={column.line.n === base?.n} />
        : said?.act !== "deleted" && <p role="status">This variation is no longer available.</p>}
    </>;
  }
  function variationHref(n: number) {
    const params = new URLSearchParams(search);
    params.set("variation", String(n));
    return path + "?" + params;
  }
  const fields: Column<CompareColumn>[] = [
    {
      title: "Variation", preview: "title", filter: "search", filterLabel: "variations", standalone: true,
      value: row => nameOf(row) + " " + (row.tries ?? row.line.words ?? ""),
      sortValue: row => row.line.n === base?.n ? 0 : row.line.n,
      display: row => <>
        <a class="op" data-line={row.line.n} href={href(row)} title={"Open " + name + " on this line"}>{nameOf(row)}</a>
        {row.line.in_view && <span class="tag">in view</span>}
        {row.line.main && row.line.letter && <small class="was">was variation {row.line.letter}, chosen by you</small>}
      </>,
    },
    {
      title: "What it tries", value: row => row.tries ?? row.line.words ?? "", standalone: true,
      display: row => <Intent words={row.tries ?? row.line.words} />,
    },
    {
      title: "Status", filter: "select", filterLabel: "statuses", value: status, standalone: true,
      display: row => <div>
        {row.line.chosen ? <ChosenState line={row.line} acts={acts} /> : <span class="badge" data-value={status(row)}>{status(row)}</span>}
        {lineActivity(row.line, acts.zone).map(message => <small key={message}>{message}</small>)}
      </div>,
    },
    {
      title: "Progress", value: progress, standalone: true,
      display: row => <div class="figures">{FIGURE_ROWS[compare.level].map((label, i) => (
        <div key={label} data-figure={label}>{label} {figureCell(row, i)}</div>
      ))}</div>,
    },
    {
      title: "What differs", value: row => row.differs?.commits ?? -1, standalone: true,
      display: row => <Differs column={row} />,
    },
    {
      title: "On DEV", filter: "select", filterLabel: "DEV states", value: row => devWords(row.line, acts.zone),
      standalone: true, display: row => <DevSlot line={row.line} acts={acts} />,
    },
    {
      title: "Actions", standalone: true,
      value: row => row.can_undo ? "Undo" : row.can_choose ? "Choose" : row.can_bring_back ? "Bring it back" : row.can_delete ? "Delete" : "",
      display: row => scope && row.line.n === base?.n ? DASH : <Actions column={row} acts={acts} />,
    },
  ];

  const add = !acts.locked && <button class="btn sm newvar" type="button" aria-expanded={adding} onClick={() => setAdding(!adding)}>
    + New variation
  </button>;
  const form = adding && !acts.locked && <NewVariation product={product.id} productName={product.name} of={scope}
    called={name} base={start} banner={frame.banner} close={() => setAdding(false)} />;
  return (
    <>
      <div class="overviewHead">
        <h1>Variations</h1>
        {!rail && add && <div class="tools">{add}</div>}
      </div>
      {scope && <p class="variationScope">{scope} · {of.name}</p>}
      {!rail && form}
      {!rail && <SaidLine said={said} acts={acts} />}
      <PutNotHere lines={columns.map(row => row.line)} put={acts.put} />
      {columns.length < 2 && <p class="fine what">{name} has one line, and no variation yet.</p>}
      <Collection
        name="Variations" tableClass="variations" rows={columns} columns={fields}
        href={href} rowKey={row => String(row.line.n)} initialKey={String(acts.put ?? frame.line)}
        railRow={row => <DetailRow href={variationHref(row.line.n)} label={nameOf(row)}
          note={[status(row), row.line.in_view && "in view", oneLine(row.tries ?? row.line.words ?? "", 82)].filter(Boolean).join(" · ")} />}
      />
      {!rail && columns.some(row => row.can_choose) && !acts.locked && <p class="fine what">{choosingWords(compare.level)}</p>}
      {compare.below.length > 0 && (rail ? <>
        <h2>{scope ? "Feature variations" : "Outcome and Feature variations"}</h2>
        <div class="detailGroup">
          {compare.below.map(low => <DetailRow key={low.href} label={low.thing.name} href={low.href}
            note={low.thing.id + " · " + low.variations + (low.variations === 1 ? " variation" : " variations") + " · " + low.on_dev + " on DEV"} />)}
        </div>
      </> : (
        <Section page={PAGE} name="below" title={scope ? "Feature variations" : "Outcome and Feature variations"} fact={String(compare.below.length)}>
          <div class="below">
            {compare.below.map(low => (
              <a key={low.href} class="go" href={low.href}>
                {low.thing.id} · {low.thing.name} · {low.variations} {low.variations === 1 ? "variation" : "variations"}, {low.on_dev} on DEV
              </a>
            ))}
          </div>
          <p class="fine">If you set this line aside, Provost keeps these variations with it and takes them off DEV.</p>
        </Section>
      ))}
      {rail && add && <div class="detailActions">{form || add}</div>}
    </>
  );
}

const nav = ({ page, compare }: At): NavDef => ({
  tabs: [{ key: "variations", label: "Variations" }],
  lines: { lines: page.lines, of: compare.level === "product" ? null : compare.of.id },
});

export const page: PageDef<At> = {
  read: (route) => read<At>("place", { product: route.product, thing: route.thing, line: lineOf(route), compare: "true" }),
  frame: (data) => data.frame,
  nav,
  View,
};
