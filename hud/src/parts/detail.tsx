// The technical detail, for when he must debug it himself: what the agent was told, what it ran, what it
// committed, what the checks said, what DEV serves. On a run's page each part is drawn whole.
// Everything here that an agent wrote (an agent package, a command, a result, a commit's subject, a diff) is drawn as text.

import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { read } from "../api";
import type { AgentPackage, CheckRow, CommitRow, DevServes, RunEvent, RunRead } from "../api";
import { secondOf, stampOf } from "../format";
import { CheckList } from "./rows";
import "./runs.css";

export type Part = "told" | "ran" | "committed" | "checks" | "dev";

function plural(n: number, one: string, many: string): string {
  return n + " " + (n === 1 ? one : many);
}

/** Where a commit is: on the Product's main branch, pushed to its line's branch, or on the machine it was made on only. */
export function commitWhere(row: CommitRow): string {
  if (row.on_main) return "on main";
  return row.pushed ? "pushed to " + row.branch : "not pushed yet";
}

/** One line on what DEV serves: the commit, since when, and whether it is what main holds. */
export function devWords(dev: DevServes, zone: string): string {
  const same = dev.same_as_main === null ? "" : dev.same_as_main ? ", the same as main" : ", not what main holds now";
  return dev.commit.slice(0, 9) + same + " · since " + stampOf(dev.at_ms, zone) + (dev.claimed ? " ~ claimed, not yet seen" : "");
}

/** One part of a run's page: a card with its heading, that an address ending in "#<part>" goes to. */
export function PartCard(props: { part: Part; title: string; note?: ComponentChildren; children: ComponentChildren }) {
  return (
    <div class="card part" id={props.part}>
      <div class="fh">
        <b>{props.title}</b>
        {props.note}
      </div>
      {props.children}
    </div>
  );
}

/** The heads an agent package is laid out under, as the kernel writes them, and what this page calls each to him. */
const PACKAGE_PARTS: { head: string; name: string }[] = [
  { head: "## Situational awareness", name: "Situational awareness" },
  { head: "## His intent", name: "Your intent" },
  { head: "## The current body of work", name: "The current body of work" },
  { head: "## The tools you answer with", name: "The tools it answers with" },
];

/**
 * An agent package cut into what it transfers: its title, then situational awareness, your intent and the current
 * body of work, then the tools. A part it does not have is not there. One kept before it was laid out so has none
 * of the heads, and is one piece with no name.
 */
export function packageParts(text: string): { name: string | null; text: string }[] {
  const lines = text.split("\n");
  let piece: { name: string | null; lines: string[] } = { name: null, lines: [] };
  const pieces = [piece];
  let next = 0;
  for (const line of lines) {
    const at = PACKAGE_PARTS.findIndex((part, n) => n >= next && part.head === line);
    const part = PACKAGE_PARTS[at];
    if (part !== undefined) {
      piece = { name: part.name, lines: [] };
      pieces.push(piece);
      next = at + 1;
    } else {
      piece.lines.push(line);
    }
  }
  return pieces.map((piece) => ({ name: piece.name, text: piece.lines.join("\n").trim() })).filter((piece) => piece.name !== null || piece.text !== "");
}

/** The agent package a run was handed: what it was made of, then the package itself, part by part, as the text it is. */
export function Told(props: { package: AgentPackage | null; started: boolean; zone: string }) {
  const told = props.package;
  if (told === null) {
    return <p class="fine">{props.started ? "No agent package was kept for it." : "It has not started, so it has been handed nothing yet."}</p>;
  }
  const of = told.made_of;
  return (
    <>
      <ul class="madeof">
        <li>
          Sent {stampOf(told.sent_ms, props.zone)} · {told.bytes} bytes · {of.task !== null ? "the Task " + of.task : "no Task"} ·{" "}
          {of.on_dev ? "with what DEV serves" : "nothing about DEV"}
        </li>
        {of.docs.map((doc) => (
          <li key={doc.name}>
            {doc.name} <span class="q">revision {doc.revision} · {doc.whole ? "whole" : "named only"} · {doc.bytes} bytes</span>
          </li>
        ))}
        {of.words.map((word) => (
          <li key={word.id}>
            <span class="q">Your words that stand, {word.id}:</span> {word.text}
          </li>
        ))}
      </ul>
      {packageParts(told.text).map((piece) => (
        <div class="pkpart" key={piece.name ?? "title"}>
          {piece.name !== null && <h4>{piece.name}</h4>}
          <pre class="told">{piece.text}</pre>
        </div>
      ))}
    </>
  );
}

const KIND: Record<RunEvent["kind"], string> = {
  start: "start",
  says: "says",
  command: "ran",
  result: "result",
  provost: "Provost",
  error: "error",
  end: "end",
  other: "",
};

const FOLD_AT = 240;

/** An event's text: short text as it is, long text folded behind its first line. */
function EventText(props: { event: RunEvent }) {
  const text = props.event.text;
  const cut = props.event.cut && <span class="cut"> (cut: it was longer)</span>;
  if (text.length <= FOLD_AT && !text.includes("\n")) {
    return (
      <pre class="evt">
        {text}
        {cut}
      </pre>
    );
  }
  return (
    <details>
      <summary>{text.split("\n", 1)[0]!.slice(0, FOLD_AT)}</summary>
      <pre class="evt">
        {text}
        {cut}
      </pre>
    </details>
  );
}

/** A command and its result as one row: the result's seconds and whether it passed stand on the command's line. */
interface RanRow {
  event: RunEvent;
  /** The result that followed the command, joined to it. */
  result: RunEvent | null;
}

/** The events as rows: a result that follows its command is joined to it, so a command takes one row. */
export function ranRows(events: RunEvent[]): RanRow[] {
  const rows: RanRow[] = [];
  for (const event of events) {
    const before = rows[rows.length - 1];
    if (event.kind === "result" && before !== undefined && before.event.kind === "command" && before.result === null) before.result = event;
    else rows.push({ event, result: null });
  }
  return rows;
}

/** How many rows are drawn at first, and how many more each press of "Show earlier" adds. */
export const RAN_SHOWN = 300;

/**
 * What it ran: the kept stream, oldest first, with times to the second. Provost's own commands are marked.
 * A long stream draws its newest rows; "Show earlier" draws more of what is held.
 */
export function Ran(props: { events: RunEvent[]; zone: string }) {
  const [shown, setShown] = useState(RAN_SHOWN);
  const rows = ranRows(props.events);
  const hidden = Math.max(0, rows.length - shown);
  return (
    <>
      {hidden > 0 && (
        <p class="earlier">
          <button class="go earlier" type="button" onClick={() => setShown(shown + RAN_SHOWN)}>
            Show earlier
          </button>{" "}
          {hidden} earlier {hidden === 1 ? "row is" : "rows are"} not drawn.
        </p>
      )}
      <table class="evts">
        <tbody>
          {rows.slice(hidden).map(({ event, result }) => {
            const seconds = event.seconds ?? result?.seconds ?? null;
            const ok = event.ok ?? result?.ok ?? null;
            return (
              <tr key={event.seq} class={event.kind === "provost" ? "pv" : undefined}>
                <td class="t">{secondOf(event.at_ms, props.zone)}</td>
                <td class="k">{event.tool ?? KIND[event.kind]}</td>
                <td>
                  <EventText event={event} />
                  {result !== null && result.text !== "" && (
                    <details class="res">
                      <summary>what it answered</summary>
                      <pre class="evt">
                        {result.text}
                        {result.cut && <span class="cut"> (cut: it was longer)</span>}
                      </pre>
                    </details>
                  )}
                </td>
                <td class="s">{seconds !== null ? seconds + " s" : ""}</td>
                <td class={ok === false ? "r bad" : "r"}>{ok === null ? "" : ok ? "passed" : "failed"}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </>
  );
}

/** What it committed: each commit, where it is, its size; "open" reads its diff and draws it as the text it is. */
export function Committed(props: { product: string; run: string; rows: CommitRow[]; zone: string }) {
  const [diffs, setDiffs] = useState<Record<string, { text: string; cut: boolean } | null>>({});
  const [failure, setFailure] = useState<string | null>(null);

  async function open(commit: string): Promise<void> {
    if (commit in diffs) {
      const { [commit]: _shut, ...rest } = diffs;
      setDiffs(rest);
      return;
    }
    setDiffs({ ...diffs, [commit]: null });
    try {
      // Only the diff is wanted: one event is asked for and not used.
      const answer = await read<RunRead>("run", { product: props.product, run: props.run, commit, limit: 1 });
      if (answer.diff === null) throw new Error("The kernel gave no diff for " + commit.slice(0, 9) + ".");
      const diff = answer.diff;
      setDiffs((had) => ({ ...had, [commit]: { text: diff.text, cut: diff.cut } }));
      setFailure(null);
    } catch (failed) {
      setDiffs((had) => {
        const { [commit]: _gone, ...rest } = had;
        return rest;
      });
      setFailure(failed instanceof Error ? failed.message : String(failed));
    }
  }

  if (props.rows.length === 0) return <p class="fine">It committed nothing.</p>;
  return (
    <>
      <table class="commits">
        <tbody>
          {props.rows.map((row) => {
            const diff = diffs[row.commit];
            return (
              <>
                <tr key={row.commit}>
                  <td class="id" title={row.commit}>
                    {row.short}
                  </td>
                  <td>{row.subject}</td>
                  <td class="q">
                    {commitWhere(row)} · {stampOf(row.at_ms, props.zone)}
                  </td>
                  <td class="q">
                    {plural(row.files, "file", "files")}, +{row.added} −{row.removed}
                  </td>
                  <td class="act">
                    <button class="go diffb" type="button" onClick={() => void open(row.commit)}>
                      {row.commit in diffs ? "close" : "open"}
                    </button>
                  </td>
                </tr>
                {row.commit in diffs && (
                  <tr key={row.commit + "d"}>
                    <td colSpan={5}>
                      {diff == null ? (
                        <p class="fine">Reading&hellip;</p>
                      ) : (
                        <>
                          <pre class="diff">{diff.text}</pre>
                          {diff.cut && <p class="fine">The diff is longer than is shown here: it was cut at 200,000 characters.</p>}
                        </>
                      )}
                    </td>
                  </tr>
                )}
              </>
            );
          })}
        </tbody>
      </table>
      {failure !== null && (
        <p class="err" role="alert">
          {failure}
        </p>
      )}
    </>
  );
}

export function Checks(props: { rows: CheckRow[]; zone: string }) {
  if (props.rows.length === 0) return <p class="fine">No check has run on it yet.</p>;
  return <CheckList rows={props.rows} zone={props.zone} />;
}

export function Dev(props: { dev: DevServes | null; zone: string }) {
  if (props.dev === null) return <p class="fine">Nothing is known of DEV yet.</p>;
  return <p class="q1 dev">{devWords(props.dev, props.zone)}</p>;
}
