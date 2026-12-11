// "Open {the Product's coding agent} here": his own session of the real tool, opened at a Product, a Feature, a Task
// or on a run's own session, and the rows of the sessions that are open. The kernel decides whether it may
// be opened; this file posts the request and draws the answer, a refusal as its words.
// The tool is named as the kernel names it for the Product in view (`frame.agent`, items 254 to 256); where no one
// Product is in view the words are plain: "a coding agent".

import { createContext } from "preact";
import { useContext, useState } from "preact/hooks";
import { change } from "../api";
import type { AgentShown, Halted, Id, Ms, RunRow, TerminalOpen, TerminalOpened } from "../api";
import { stampOf } from "../format";
import { go } from "../router";
import { stateWords } from "./runs";
import "./terminal.css";

/** The coding agent of the Product in view, as the frame gives it; null where no one Product is in view. The frame provides it. */
export const AgentInView = createContext<AgentShown | null>(null);

/** The tool's name where one is known; "a coding agent" where none is. */
export function agentName(agent: AgentShown | null | undefined): string {
  return agent != null && agent.shown !== "" ? agent.shown : "a coding agent";
}

/** "Claude Code sessions" where the tool is known; "coding agent sessions" where the list spans Products. */
export function sessionsOf(agent: AgentShown | null | undefined): string {
  return agent != null && agent.shown !== "" ? agent.shown + " sessions" : "coding agent sessions";
}

/** A terminal's size worked from the page before there is one: the column's room in characters of the terminal's type. */
export function sizeFromPage(): { cols: number; rows: number } {
  const column = document.querySelector("#field .main");
  const width = column?.clientWidth || window.innerWidth || 1024;
  const height = column?.clientHeight || window.innerHeight || 768;
  const within = (n: number, least: number, most: number) => Math.min(most, Math.max(least, Math.floor(n)));
  return { cols: within((width - 76) / 7.83, 20, 300), rows: within((height - 190) / 17, 5, 120) };
}

/** A failure to draw: the kernel's words. */
export type Failure = { said: string } | null;

export function failureOf(error: unknown): Failure {
  return { said: error instanceof Error ? error.message : String(error) };
}

export function FailureLine(props: { failure: Failure }) {
  const failure = props.failure;
  if (failure === null) return null;
  return (
    <span class="err" role="alert">
      {failure.said}
    </span>
  );
}

/** Ask the kernel for a terminal and go to it. An open one that already holds the session is answered instead. */
export async function openTerminal(ask: Omit<TerminalOpen, "cols" | "rows">): Promise<void> {
  const body: TerminalOpen = { ...ask, ...sizeFromPage() };
  const opened = await change<TerminalOpened>("terminal/open", body);
  go(opened.terminal.href);
}

function OpenButton(props: { ask: Omit<TerminalOpen, "cols" | "rows">; label: string; title: string }) {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<Failure>(null);
  async function open(): Promise<void> {
    setBusy(true);
    setFailure(null);
    try {
      await openTerminal(props.ask);
    } catch (error) {
      setFailure(failureOf(error));
    } finally {
      setBusy(false);
    }
  }
  return (
    <span class="oc">
      <button class="btn sm openclaude" type="button" disabled={busy} title={props.title} onClick={() => void open()}>
        {props.label}
      </button>
      <FailureLine failure={failure} />
    </span>
  );
}

/** The quiet button in the head of a Product, a Feature or a Task. `at` is the Feature or Task in view; none at a Product. */
export function OpenClaude(props: { product: string; line: number | null; at?: Id }) {
  const ask: Omit<TerminalOpen, "cols" | "rows"> = { product: props.product };
  if (props.line !== null) ask.line = props.line;
  if (props.at !== undefined) ask.at = props.at;
  const agent = useContext(AgentInView);
  return <OpenButton ask={ask} label={"Open " + agentName(agent) + " here"} title={agent != null ? "The real " + agent.shown + ", in this page, in the working copy of this line" : "The Product's own coding agent, in this page, in the working copy of this line"} />;
}

/**
 * On a run's page: "Open its session" when the kernel says it can be, else why not, in plain words.
 * A run still at work is halted first (Halt stands beside this in the page's head).
 */
export function OpenSession(props: { run: RunRow }) {
  const run = props.run;
  if (run.can.open_session) {
    return <OpenButton ask={{ product: run.product.id, run: run.id }} label="Open its session" title={"Speak to the agent of " + run.id + ": the same conversation, resumed in a terminal"} />;
  }
  switch (run.can.open_session_why) {
    case "live":
      // One stopped where it was (a budget, a limit, a due date, your pause) is not at work, and has not ended either.
      return <span class="oc why">{run.state === "waiting" && run.started_ms !== null ? "It is stopped where it was, and has not ended. Halt it, then open it." : "It is at work. Halt it, then open it."}</span>;
    case "elsewhere":
      return <span class="oc why">It worked on another machine; its session is there.</span>;
    case "held":
      return run.held_by !== null ? (
        <span class="oc why">
          Its session is open in{" "}
          <a class="go" href={run.product.href + "/terminal/" + encodeURIComponent(run.held_by)}>
            your terminal {run.held_by}
          </a>
        </span>
      ) : (
        <span class="oc why">Its session is open in a terminal of yours.</span>
      );
    case "never_started":
      return <span class="oc why">It never started, so it has no session.</span>;
    case null:
      return null;
  }
}

/** One press ends a terminal (a halt of that one run); the page then reads again. */
export function EndButton(props: { row: RunRow; again: () => void; failed: (message: string | null) => void }) {
  const [busy, setBusy] = useState(false);
  async function end(): Promise<void> {
    setBusy(true);
    props.failed(null);
    try {
      await change<Halted>("halt", { product: props.row.product.id, run: props.row.id });
      props.again();
    } catch (failure) {
      props.failed(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }
  return (
    <button class="btn sm end" type="button" disabled={busy} onClick={() => void end()} title={"End the session " + props.row.id + " now"}>
      End
    </button>
  );
}

/** What a terminal was opened at, in words: a Feature or Task, a run's own session, or the Product. */
export function openedAt(row: RunRow): string {
  const at = row.at ?? row.task;
  // Opened at the Product itself, its name is said once.
  const where = at !== null && at.id !== row.product.id ? at.id + " " + at.name : row.product.name;
  return row.of_run !== null ? where + ", on the session of " + row.of_run : where;
}

/** The open sessions as rows: where each was opened, since when, and End. `named` adds the Product (the list over every Product). */
export function SessionRows(props: { rows: RunRow[]; now: Ms; zone: string; again: () => void; named?: boolean }) {
  const [failure, setFailure] = useState<string | null>(null);
  return (
    <>
      <table class="runs sessions">
        <thead>
          <tr>
            <th>Session</th>
            <th>Opened at</th>
            <th>Since</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {props.rows.map((row) => (
            <tr key={row.product.id + "/" + row.id} class="lk">
              <td class="id">
                <a href={row.href}>{row.id}</a>
              </td>
              <td class="wh">
                {openedAt(row)}
                <small>
                  {props.named === true && row.product.name + " · "}
                  {props.named === true && row.agent !== undefined && row.agent.shown + " · "}line {row.line}
                  {!row.machine.here && " · on " + row.machine.name}
                </small>
              </td>
              <td class="st2">
                {row.started_ms !== null ? stampOf(row.started_ms, props.zone) : "not started yet"}
                <small>{stateWords(row, props.now, props.zone)}</small>
              </td>
              <td class="act">{row.can.halt && <EndButton row={row} again={props.again} failed={setFailure} />}</td>
            </tr>
          ))}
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

/** On the Product's page: its open sessions, when it has any. */
export function SessionsCard(props: { rows: RunRow[]; now: Ms; zone: string; again: () => void; bare?: boolean }) {
  const agent = useContext(AgentInView);
  if (props.rows.length === 0) return null;
  // `bare`: the rows only, for a Section named for them.
  if (props.bare === true) return <SessionRows rows={props.rows} now={props.now} zone={props.zone} again={props.again} />;
  return (
    <div class="card runs sessions">
      <div class="h2r">
        <h2>Open {sessionsOf(agent)}</h2>
        <span>yours; their cost is not counted by run</span>
      </div>
      <SessionRows rows={props.rows} now={props.now} zone={props.zone} again={props.again} />
    </div>
  );
}
