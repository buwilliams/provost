import { Collection, type CollectionState } from "../parts/Collection";
// History: every change to the record of a Product, or of one thing in it, newest first.
// As Sections (item 262): the record itself first and loud while its branch on the remote stands moved by another
// hand, then the history, then what Provost did or found about the record unasked.

import { oneLine } from "../parts/question";
import { useContext, useEffect, useMemo, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { Frame, History, HistoryRow, Place, RecordEnd, RecordRuled, RecordSaid } from "../api";
import { lineOf, lineWords } from "../frame/page";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import type { PageDef, PageProps } from "../frame/page";
import { stampOf, workNote } from "../format";

import { Section } from "../parts/Section";
import "../parts/parts.css";
import "./sectioned.css";
import { pageUnder, withLine } from "../router";
import type { Route } from "../router";

/**
 * The record's own names for his confirming, as he reads them. The record keeps its names (`vetted`, `to_vet`); only
 * what is drawn here says "confirmed". Any other field or value is drawn as the record has it.
 */
const SHOWN: Record<string, string> = { halt: "stop", halted: "stopped", vetted: "confirmed", to_vet: "to confirm", vetted_ms: "confirmed at" };

function shownWord(word: string): string {
  return SHOWN[word] ?? workNote(word);
}

function whoWords(who: HistoryRow["who"]): string {
  switch (who.kind) {
    case "owner":
      return "you";
    case "agent":
      return who.name ?? "an agent";
    case "provost":
      return "Provost";
    case "kernel":
      return "Provost";
  }
}

const NOTHING = "nothing";

/** A command's own name is the machine's; what it did is said plainly, and the name is kept in the cell's title. */
const DID: Record<string, string> = {
  seen: "marked as seen",
  vetted: "confirmation changed",
  hold: "this Provost holds the record",
  load: "brought in",
  "spec write": "document written",
  give: "you gave a figure or a date",
  "feature status": "Feature's status moved",
  "loop start": "loop launched",
  "loop land": "loop landed",
  "task finish": "Task finished",
  "task park": "Task paused",
  "finding open": "finding opened",
  "finding close": "finding closed",
  "check record": "check recorded",
  "deploy record": "deploy seen",
  ask: "Question raised",
  "ask raise": "question raised",
  make: "made",
  change: "changed",
  move: "moved",
  drop: "dropped",
  delete: "deleted",
  halt: "work stopped",
  pause: "paused",
  resume: "pause lifted",
  standard: "standard set",
  limit: "limit set",
};

function didWords(command: string): string {
  return DID[command] ?? command;
}

/** Group related commands without discarding the original command on the row. */
function activityType(command: string): string {
  const [verb] = command.split(" ");
  switch (verb) {
    case "seen":
    case "vetted":
      return "Review";
    case "ask":
      return "Decision";
    case "check":
      return "Check";
    case "loop":
    case "task":
    case "feature":
      return "Work";
    case "finding":
      return "Finding";
    case "deploy":
      return "Deployment";
    case "spec":
      return "Document";
    case "make":
    case "change":
    case "move":
    case "drop":
    case "give":
      return "Plan";
    case "halt":
    case "pause":
    case "resume":
    case "limit":
      return "Control";
    default:
      return didWords(command);
  }
}

/** The cause as written, but for the machine's own note on a load's documents. */
function causeWords(cause: string): string {
  return cause === 'brought in by "load"' ? "brought in" : shownWord(cause);
}

function changeHref(address: string, n: number): string {
  const [path, search] = address.split("?");
  const query = new URLSearchParams(search);
  query.set("change", String(n));
  return path + "?" + query;
}

function activitySummary(row: HistoryRow): string {
  const [change] = row.changed;
  if (!change) return oneLine(didWords(row.command), 85);
  if (row.changed.length > 1) return oneLine(didWords(row.command) + " · " + row.changed.length + " changes", 85);
  return oneLine(shownWord(change.field) + ": " + (change.from === null ? NOTHING : shownWord(change.from)) + " → " + (change.to === null ? NOTHING : shownWord(change.to)), 85);
}

export function openedAt(route: Route): number | null {
  const at = route.address.indexOf("?");
  const n = at < 0 ? null : new URLSearchParams(route.address.slice(at)).get("change");
  return n !== null && /^\d+$/.test(n) ? Number(n) : null;
}

function Entry({ row, frame }: { row: HistoryRow; frame: Frame }) {
  const things = row.things.filter(thing => thing.kind !== "holder");
  const line = lineWords(row.line, frame);
  return <>
    <h1>Change {row.n}</h1>
    <p>{didWords(row.command)} · {whoWords(row.who)}</p>
    <p class="fine">{stampOf(row.at_ms, frame.zone)}{line && " · " + line}
      {row.happened_ms !== null && " · said to be " + stampOf(row.happened_ms, frame.zone)}</p>
    {row.cause && <p>{causeWords(row.cause)}</p>}
    {row.changed.map((change, i) => <p key={i}>
      <b>{row.things.length > 1 && change.id + " "}{shownWord(change.field)}</b><br />
      {change.from === null ? NOTHING : shownWord(change.from)} → {change.to === null ? NOTHING : shownWord(change.to)}
    </p>)}
    {things.map(thing => !thing.href && <p class="fine" key={thing.id}>{thing.id} {thing.name}</p>)}
    {things.some(thing => thing.href) && <div class="detailGroup">
      {things.map(thing => thing.href && <DetailRow key={thing.id} label={thing.name || thing.id}
        note={thing.name && thing.id} href={thing.href} />)}
    </div>}
  </>;
}

function Row(props: { row: HistoryRow; zone: string; frame: Frame; href: string; at: boolean }) {
  const row = props.row;
  // The record's own mark of which Provost holds it is not a thing of his.
  const things = row.things.filter((thing) => thing.kind !== "holder");
  return (
    <tr class={props.at ? "at" : "lk"} aria-current={props.at ? "true" : undefined}>
      <td data-name="When" class="q">
        {stampOf(row.at_ms, props.zone)}
        {row.happened_ms !== null && <span class="mk">said to be {stampOf(row.happened_ms, props.zone)}</span>}
        <small class="id">{row.n}</small>
      </td>
      <td data-name="Activity" class={props.at ? "g" : "g id"}>
        {props.at ? (
          <>
            {row.changed.map((change, i) => (
              <span key={i} class="chg">
                {row.things.length > 1 && change.id + " "}
                {shownWord(change.field)}: {change.from !== null ? shownWord(change.from) : NOTHING} &rarr; {change.to !== null ? shownWord(change.to) : NOTHING}
              </span>
            ))}
            {row.cause ? <span class="cause">{causeWords(row.cause)}</span> : row.changed.length === 0 && didWords(row.command)}
          </>
        ) : (
          <a href={props.href}>{activitySummary(row)}{" "}
            {row.cause && <small class="cause">{oneLine(causeWords(row.cause), 120)}</small>}
          </a>
        )}
      </td>
      <td data-name="Who" class="q">
        {whoWords(row.who)}
      </td>
      <td data-name="Type" class="c" title={row.command === "halt" ? "Stop" : row.command}>
        {activityType(row.command)}
      </td>
      <td data-name="Related to" class="t">
        {(props.at ? things : things.slice(0, 2)).map((thing, i) => (
          <>
            {i > 0 && ", "}
            {thing.href !== null ? (
              <a key={thing.id} href={thing.href} title={thing.name ?? undefined}>
                {thing.id}
              </a>
            ) : (
              <span key={thing.id} title={thing.name ?? undefined}>
                {thing.id}
              </span>
            )}
          </>
        ))}
        {!props.at && things.length > 2 && <span> +{things.length - 2}</span>}
        {lineWords(row.line, props.frame) !== null && <span class="mk">{lineWords(row.line, props.frame)}</span>}
      </td>
    </tr>
  );
}

function endWords(end: RecordEnd, zone: string): string {
  if (end.commit === null) return "could not be read";
  return (end.change !== null ? "change " + end.change + ", " : "") + "commit " + end.commit + (end.at_ms !== null ? ", " + stampOf(end.at_ms, zone) : "");
}

/**
 * The record itself: what Provost did or found about it without being asked, and, while its branch on the remote
 * stands moved by another hand, the two ends with his ruling of which stands. His alone; each is confirmed once.
 * Two Sections: "The record" (drawn only while it is moved, or he has just ruled) and "What Provost noticed" (only
 * when there is any). `part` draws one of the two; with none, both.
 */
export function RecordCard(props: { record: RecordSaid; product: string; name: string; zone: string; again: () => void; part?: "record" | "noticed" }) {
  const rail = useContext(InDetailsRail);
  const { said, said_before, moved } = props.record;
  const [asking, setAsking] = useState<"ours" | "theirs" | null>(null);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [ruled, setRuled] = useState<RecordRuled | null>(null);

  async function rule(which: "ours" | "theirs"): Promise<void> {
    if (busy) return;
    setBusy(true);
    setFailure(null);
    try {
      setRuled(await change<RecordRuled>("change", { product: props.product, thing: props.product, record: which }));
      setAsking(null);
      props.again();
    } catch (error) {
      if (error instanceof ApiError && error.code === "not_signed_in") return;
      setFailure("Nothing was changed: " + (error instanceof Error ? error.message : String(error)));
    } finally {
      setBusy(false);
    }
  }

  const record = props.part !== "noticed" && (moved !== null || ruled !== null || failure !== null);
  const noticed = props.part !== "record" && said.length > 0;
  if (!record && !noticed) return null;
  return (
    <>
      {record && (
        <Section
          page="history"
          name="record"
          title="The record"
          fact={moved !== null ? "moved by another hand" : ruled !== null ? (ruled.ruled === "ours" ? "this machine's stands" : "the remote's stands") : "nothing was changed"}
          loud={moved !== null}
          id="record"
        >
          <div class={moved !== null ? "recsaid moved" : "recsaid"}>
            {moved !== null && (
              <div class="ends" role="alert">
                <div class="fh">
                  <b>Provost's branch on the remote was moved by another hand</b>
                  <span>nothing is written to {props.name}'s record until you rule which stands</span>
                </div>
                <dl class="form">
                  <dt>This machine's</dt>
                  <dd class="ours">
                    {endWords(moved.ours, props.zone)}. {moved.ours_only === 1 ? "1 change is" : moved.ours_only + " changes are"} here and not on the remote.
                  </dd>
                  <dt>The remote's</dt>
                  <dd class="theirs">
                    {endWords(moved.theirs, props.zone)}.{" "}
                    {moved.theirs_only === null
                      ? "How many changes it holds that this machine does not is not known."
                      : (moved.theirs_only === 1 ? "1 change is" : moved.theirs_only + " changes are") + " there and not here."}
                  </dd>
                </dl>
                {asking === null ? (
                  <p class={rail ? "detailActions" : "btns"}>
                    <button class="btn sm ours" type="button" onClick={() => setAsking("ours")}>
                      Keep this machine's&hellip;
                    </button>{" "}
                    <button class="btn sm theirs" type="button" onClick={() => setAsking("theirs")}>
                      Keep the remote's&hellip;
                    </button>
                  </p>
                ) : (
                  <p class="delask">
                    {asking === "ours"
                      ? "This machine's record is pushed over what is on the remote" +
                        (moved.theirs_only !== null && moved.theirs_only > 0
                          ? ", and the " +
                            (moved.theirs_only === 1 ? "1 change" : moved.theirs_only + " changes") +
                            " there only " +
                            (moved.theirs_only === 1 ? "is" : "are") +
                            " gone from the branch"
                          : "") +
                        ". The Product's code is not touched."
                      : "This machine's record is replaced by the remote's" +
                        (moved.ours_only > 0
                          ? ", and the " +
                            (moved.ours_only === 1 ? "1 change" : moved.ours_only + " changes") +
                            " written here only " +
                            (moved.ours_only === 1 ? "is" : "are") +
                            " gone"
                          : "") +
                        ". Runs at work for it are ended first."}{" "}
                    <span class={rail ? "detailActions" : undefined}>
                      <button class="btn sm lnk yes" type="button" disabled={busy} onClick={() => void rule(asking)}>
                        {asking === "ours" ? "Yes, this machine's stands" : "Yes, the remote's stands"}
                      </button>{" "}
                      <button class="btn sm lnk" type="button" disabled={busy} onClick={() => setAsking(null)}>
                        No
                      </button>
                    </span>
                  </p>
                )}
              </div>
            )}
            {ruled !== null && (
              <p class="fine ruled" role="status">
                {ruled.ruled === "ours"
                  ? "This machine's record stands, and is on the remote."
                  : "The remote's record stands here now" +
                    (ruled.dropped > 0
                      ? "; " + (ruled.dropped === 1 ? "1 change" : ruled.dropped + " changes") + " written here only " + (ruled.dropped === 1 ? "was" : "were") + " dropped."
                      : ".")}
              </p>
            )}
            {failure !== null && (
              <p class="err" role="alert">
                {failure}
              </p>
            )}
          </div>
        </Section>
      )}
      {noticed && (
        <Section page="history" name="noticed" title="What Provost noticed" fact={said.length}>
          <div class="recsaid">
            <p class="fine">
              What Provost did or found about this record, unasked, since it last started; newest first{said_before > 0 ? "; " + said_before + " earlier not shown" : ""}.
            </p>
            <ul class="noticed">
              {[...said].reverse().map((row, i) => (
                <li key={i}>
                  <b>{stampOf(row.at_ms, props.zone)}</b> {row.text}
                </li>
              ))}
            </ul>
          </div>
        </Section>
      )}
    </>
  );
}

function View(props: PageProps<History>) {
  const { frame, entries, more } = props.data;
  const { product, thing, address } = props.route;
  const rail = useContext(InDetailsRail);
  const filters = useMemo<CollectionState>(() => ({}), [product, thing, props.route.line]);
  // What "Older" has read on, below the newest rows; entries are never rewritten, so it holds while the head is read again.
  const [older, setOlder] = useState<{ rows: HistoryRow[]; more: boolean } | null>(null);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  useEffect(() => {
    setOlder(null);
    setFailure(null);
  }, [filters, rail ? null : address]);

  const head = new Set(entries.map((row) => row.n));
  const rows = older === null ? entries : [...entries, ...older.rows.filter((row) => !head.has(row.n))];
  const last = rows[rows.length - 1];
  const hasMore = older === null ? more : older.more;

  async function readOn(): Promise<void> {
    if (last === undefined) return;
    setBusy(true);
    setFailure(null);
    try {
      const next = await read<History>("history", { product, thing, before: last.n });
      setOlder((held) => ({ rows: [...(held?.rows ?? []), ...next.entries], more: next.more }));
    } catch (error) {
      setFailure(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  }

  const all = frame.banner !== null ? pageUnder(frame.banner.product.href, "history") : null;
  const at = openedAt(props.route);
  // The record's own trouble and what Provost noticed are the whole Product's: not drawn in one thing's history.
  const record = thing === null ? props.data.record : undefined;
  const product_at = frame.banner?.product ?? null;
  if (rail && at !== null) {
    const entry = entries.find(row => row.n === at);
    return entry ? <Entry row={entry} frame={frame} /> : <p class="fine">Change {at} is unavailable.</p>;
  }
  const base = product_at && withLine(product_at.href, { v: props.route.line });
  return (
    <>
      <div class="overviewHead">
        <h1>Activity{thing ? " · " + thing : ""}</h1>
        {!rail && <div class="tools">
          {product_at && thing === null && (
            <>
              <a class="btn sm" href={pageUnder(product_at.href, "outside")}>
                Attach evidence
              </a>
              <a class="btn sm" href={pageUnder(product_at.href, "changed")}>
                Change details
              </a>
            </>
          )}
          {thing && all && (
            <a class="btn" href={all}>
              All activity
            </a>
          )}
        </div>}
      </div>
      {record !== undefined && product_at !== null && (
        <RecordCard part="record" record={record} product={product_at.id} name={product_at.name} zone={frame.zone} again={props.again} />
      )}
      {rail && base && <div class="detailGroup">
        {thing ? <DetailRow label="All activity" href={pageUnder(base, "history")} /> : <>
          <DetailRow label="Change details" href={pageUnder(base, "changed")} />
          <DetailRow label="Attach evidence" href={pageUnder(base, "outside")} />
        </>}
      </div>}
      <div class="histcard">
        {at !== null && all !== null && (
          <p class="fine from">
            From change {at}, as it took effect, and what came before it.{" "}
            <a class="btn sm go" href={all}>
              The newest changes
            </a>
          </p>
        )}
        {rows.length === 0 ? (
          <p class="fine">Nothing has been recorded{thing !== null ? " about " + thing : ""} yet.</p>
        ) : (
          <Collection
            name="Activity"
            initial={-1}
            tableClass="hist"
            state={rail ? filters : undefined}
            initialKey={at === null ? undefined : changeHref(address, at)}
            rows={rows}
            href={(r) => changeHref(address, r.n)}
            railRow={row => <DetailRow label={activitySummary(row)} href={changeHref(address, row.n)}
              note={[stampOf(row.at_ms, frame.zone), whoWords(row.who), activityType(row.command)].join(" · ")} />}
            columns={[
              { title: "When", value: (r) => r.at_ms },
              { title: "Activity", preview: "title", filter: "search", filterLabel: "changes and reasons", sortValue: activitySummary, display: activitySummary,
                value: (r) => [activitySummary(r), r.cause, didWords(r.command), ...r.things.flatMap(t => [t.id, t.name]), ...r.changed.flatMap(c => [c.field, c.from, c.to])].join(" ") },
              { title: "Who", preview: "note", filter: true, filterLabel: "actors", value: (r) => whoWords(r.who) },
              { title: "Type", preview: "note", filter: true, filterLabel: "types", value: (r) => activityType(r.command) },
              {
                title: "Related to",
                filter: true,
                filterLabel: "records",
                value: (r) =>
                  r.things
                    .filter((t) => t.kind !== "holder")
                    .map((t) => t.id)
                    .join(", "),
              },
            ]}
            renderRow={(row) => <Row key={row.n} row={row} zone={frame.zone} frame={frame} href={changeHref(address, row.n)} at={row.n === at} />}
          />
        )}
        {failure !== null && (
          <p class="err" role="alert">
            The older rows could not be read: {failure}
          </p>
        )}
        {hasMore && (
          <p class="older">
            <button class="btn sm" type="button" disabled={busy} onClick={() => void readOn()}>
              {busy ? "Reading…" : "Older"}
            </button>
          </p>
        )}
      </div>
      {record !== undefined && product_at !== null && (
        <RecordCard part="noticed" record={record} product={product_at.id} name={product_at.name} zone={frame.zone} again={props.again} />
      )}
    </>
  );
}

/**
 * The history's read, and beside it, for one thing's history, where that thing stands: the kernel's path for a
 * history stops at the Product, so the thing's own path (its Outcome and Release above it) is read from its place.
 * The breadcrumb then reads the same however he came. A thing whose place cannot be read keeps the history's path.
 */
async function readHistory(route: Route): Promise<History> {
  const at = openedAt(route);
  const asked = read<History>("history", { product: route.product, thing: route.thing, before: at !== null ? at + 1 : null });
  if (route.thing === null || !/^(OUT|REL|FEA|TSK)-\d+$/.test(route.thing)) return asked;
  const [history, place] = await Promise.all([asked, read<Place>("place", { product: route.product, thing: route.thing, line: lineOf(route) }).catch(() => null)]);
  const path = place?.frame.path ?? null;
  return path !== null && path.length > history.frame.path.length ? { ...history, frame: { ...history.frame, path } } : history;
}

export const page: PageDef<History> = {
  // Opened at a change, the read begins there: `before` is the first change left out.
  read: readHistory,
  frame: (data) => data.frame,
  nav: () => ({ tabs: [{ key: "history", label: "History" }] }),
  View,
};
