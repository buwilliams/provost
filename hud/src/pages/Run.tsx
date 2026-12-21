// The Run keeps following its live stream while the user inspects its package,
// individual commits or commands. Returning to Commands shows the latest events.

import "./detailPages.css";
import { EnterSession } from "../frame/SessionDock";
import { useContext, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { read } from "../api";
import type { Frame, RunEvent, RunRead, RunRow, SayRow, StreamRun } from "../api";
import { lineWords } from "../frame/page";
import type { NavDef, PageDef, PageProps } from "../frame/page";
import { money, stampOf, timeOf, workNote } from "../format";
import { hearLive, hearRuns } from "../live";
import { Approx } from "../parts/Approx";
import { Checks, Committed, Dev, Ran, Told, commitWhere } from "../parts/detail";
import { tabHref, tabOf } from "../parts/head";
import { weeklyAttempts } from "../parts/Attempts";
import { Markdown } from "../parts/Markdown";
import { Section } from "../parts/Section";
import { StopRun, STAND_IN, hasEnded, kindWords, madeUp, stateWords } from "../parts/runs";
import type { Route } from "../router";
import "./sectioned.css";

const EVENTS_A_READ = 2000;
/** How near the end of the list (in pixels) counts as "at the end": the list then follows what is added. */
const NEAR_END = 24;

const WOKE: Record<string, string> = {
  run_ended: "a run ended",
  asked_time: "the time it asked to be started at came",
  his_word: "your word",
  ready_work: "work was ready",
  task_made: "a Task was made",
  restart: "Provost started again",
  moved: "the line was moved to another machine",
  machine_back: "its machine was heard from again",
  refused_call: "a call it had kept was refused",
};

function title(run: RunRow): string {
  if (run.task !== null) return run.task.name;
  if (run.kind === "coordinating") return "A session of " + run.product.name;
  return run.at !== null ? run.at.name : run.product.name;
}

/** Keep the exchange readable even with the Agent panel closed or on another conversation. */
function Exchange({ message, zone, going }: { message: SayRow; zone: string; going: boolean }) {
  // A retry may have left a program notice before the Agent answered.
  const answers = message.replies.filter((reply) => reply.by === "provost");
  return (
    <Section page="run" name="conversation" title="Conversation" id="conversation">
      <div class="runExchange" aria-live="polite">
        <div>
          <b>You</b> <span>{stampOf(message.said_ms, zone)}</span>
          <p>{message.text}</p>
          {message.file && <small>{message.file.name}</small>}
          {message.taken_back_ms !== null && <small>Taken back {stampOf(message.taken_back_ms, zone)}</small>}
        </div>
        {(answers.length ? answers : message.replies).map((reply) => (
          <div key={reply.id}>
            <b>{reply.by === "provost" ? "Provost Agent" : "Provost"}</b> <span>{stampOf(reply.at_ms, zone)}</span>
            <p>{reply.text}</p>
            {reply.will && reply.will !== reply.text && <p class="next">{reply.will}</p>}
          </div>
        ))}
        {answers.length === 0 && (
          <p class="fine">{going ? "Waiting for the Provost Agent to reply…" : "This Run ended without an Agent reply."}</p>
        )}
      </div>
    </Section>
  );
}

/** The tabs of a run, the first first. */
const TABS = ["run", "package", "commands"] as const;
type TabKey = (typeof TABS)[number];

/** The parts an address ending in "#told" or "#ran" named before the page had tabs: each is a tab of its own now. */
const PART_TAB: Record<string, TabKey> = { told: "package", ran: "commands" };

/**
 * The tab on view: the one the address asks for (`?tab=`); with none, the one that holds the part named after "#"
 * ("#told" is Package, "#ran" is Commands); else the first.
 */
export function runTab(address: string, hash: string): TabKey {
  const queryAt = address.indexOf("?");
  const asked = queryAt >= 0 && new URLSearchParams(address.slice(queryAt + 1).split("#")[0]).get("tab") !== null;
  if (!asked) return PART_TAB[hash.replace(/^#/, "")] ?? TABS[0];
  return tabOf(address, TABS);
}

/** What "~" after a run's cost means: the figure is not yet one the agent tool has counted. */
const NOT_COUNTED = "not counted yet by the agent tool";

/** The one short fact of "The run": where it stands by the clock, and what it has cost. */
function RunFact(props: { run: RunRow; zone: string }) {
  const run = props.run;
  const when = run.ended_ms !== null ? "ended " + timeOf(run.ended_ms, props.zone) : run.started_ms !== null ? "started " + timeOf(run.started_ms, props.zone) : "made " + timeOf(run.made_ms, props.zone);
  return (
    <>
      {when}
      {run.cost_cents !== null && (
        <>
          {" \u00b7 "}
          {run.agent?.cost_about === true && "about "}
          {money(run.cost_cents)}
          {!run.cost_counted && <Approx why={NOT_COUNTED} />}
        </>
      )}
    </>
  );
}

function plural(n: number, one: string, many: string): string {
  return n + " " + (n === 1 ? one : many);
}

/** The one short fact of "What the checks said": how many passed, how many failed. */
function checksFact(rows: RunRead["checks"]): { words: string; loud: boolean } {
  if (rows.length === 0) return { words: "none has run", loud: false };
  const failed = rows.filter((row) => !row.passed).length;
  const passed = rows.length - failed;
  return { words: [passed > 0 ? passed + " passed" : null, failed > 0 ? failed + " failed" : null].filter((part) => part !== null).join(", "), loud: failed > 0 };
}

/** Lead with the result, followed by the technical facts. */
function Work(props: { work?: RunRead["work"]; run: RunRow }) {
  const { run } = props;
  const rail = useContext(InDetailsRail);
  if (rail && (run.task || props.work?.length || run.features?.length)) return null;
  return (
    <>
      {run.report && <><dt>Agent report</dt><dd class="report"><Markdown whole text={run.report} /></dd></>}
      <dt>{props.work?.length ? "Features now" : run.task !== null ? "Job" : run.kind === "coordinating" ? "Features" : "What"}</dt>
      <dd>
        {run.task !== null ? (
          <a class="go" href={run.task.href}>
            {run.task.id} {run.task.name}
          </a>
        ) : props.work?.length ? (
          props.work.map((feature) => (
            <div key={feature.id}>
              <a class="go" href={feature.href}>{feature.id} {feature.name}</a>
              {" · "}{feature.status}{feature.attempts && " · " + weeklyAttempts(feature.attempts.week)} · {feature.check === "none" ? "no full check" : "check " + feature.check}
            </div>
          ))
        ) : run.features !== undefined && run.features.length > 0 ? (
          // The line's coordinating session: the Features its agents have a pass open over now.
          run.features.map((feature, i) => (
            <>
              {i > 0 && " · "}
              <a key={feature.id} class="go" href={feature.href}>
                {feature.id} {feature.name}
              </a>
            </>
          ))
        ) : run.kind === "coordinating" ? (
          hasEnded(run) ? "none now: it has ended" : "none taken yet"
        ) : (
          kindWords(run)
        )}
      </dd>
    </>
  );
}

function RunMenu({ data, address }: { data: RunRead; address: string }) {
  const { run, work } = data;
  return <>
    {run.report && <Markdown whole text={run.report} />}
    <div class="detailGroup">
      {run.task ? <DetailRow label={run.task.name} note={run.task.id} href={run.task.href} />
        : work?.length ? work.map(feature => <DetailRow key={feature.id} label={feature.name} href={feature.href}
          note={[feature.id, feature.status, feature.attempts && weeklyAttempts(feature.attempts.week),
            feature.check === "none" ? "no full check" : "check " + feature.check].filter(Boolean).join(" · ")} />)
        : run.features?.map(feature => <DetailRow key={feature.id} label={feature.name} note={feature.id} href={feature.href} />)}
      <DetailRow label="Package" href={tabHref(address, "package", "run")} />
      <DetailRow label="Commands" value={data.events_total} href={tabHref(address, "commands", "run")} />
    </div>
  </>;
}

function commitOf(route: Route) {
  return new URLSearchParams(route.address.split("?")[1]).get("commit");
}

function CommitDetail({ data, commit }: { data: RunRead; commit: string }) {
  const row = data.commits.find(entry => entry.commit === commit);
  if (!row) return <p class="fine">This commit is unavailable.</p>;
  return <>
    <h1>{row.subject}</h1>
    <p class="fine" title={row.commit}>{row.short} · {commitWhere(row)} · {stampOf(row.at_ms, data.frame.zone)}</p>
    <p>{plural(row.files, "file", "files")} · +{row.added} −{row.removed}</p>
    {data.diff?.commit === commit ? <>
      <pre class="diff">{data.diff.text}</pre>
      {data.diff.cut && <p class="fine">The diff was cut at 200,000 characters.</p>}
    </> : <p class="fine">No difference is available for this commit.</p>}
  </>;
}

/** The facts of the run's row, each on a line of its own. */
function Facts(props: { work?: RunRead["work"]; run: RunRow; zone: string; frame: Frame }) {
  const run = props.run;
  const named = lineWords(run.line, props.frame);
  const times = ["made " + stampOf(run.made_ms, props.zone)];
  if (run.started_ms !== null) times.push("started " + stampOf(run.started_ms, props.zone));
  if (run.ended_ms !== null) times.push("ended " + stampOf(run.ended_ms, props.zone));
  if (!hasEnded(run) && run.last_heard_ms !== null) times.push("last heard " + stampOf(run.last_heard_ms, props.zone));
  return (
    <dl class="form runfacts">
      {!run.report && run.kind !== "conversation" && <Work run={run} work={props.work} />}
      <dt>When</dt>
      <dd>{times.join(" · ")}</dd>
      {run.paid_by === "subscription" ? <><dt>Payment</dt><dd>Subscription</dd></> : <>
      <dt>Cost</dt>
      <dd>
        {run.cost_cents !== null ? (
          <>
            {run.agent?.cost_about === true && "about "}
            {money(run.cost_cents)}
            {!run.cost_counted && <Approx why={NOT_COUNTED} />}
            {madeUp(run)}
            {run.agent?.cost_about === true && " (an estimate from the tokens " + run.agent.shown + " reported, not your bill)"}
          </>
        ) : run.agent?.cost_about === true && hasEnded(run) ? (
          "not known"
        ) : (
          "none counted yet"
        )}
        {run.model === STAND_IN ? " · paid by nobody: a stand-in agent worked it, and nothing was spent" : " · paid by " + (run.paid_by === "api_key" ? "an API key" : "your sign-in")}
      </dd></>}
      {run.agent !== undefined && (
        <>
          <dt>Coding agent</dt>
          <dd class="tool">
            {run.agent.shown}
            {run.tool_version != null && " " + run.tool_version}
          </dd>
        </>
      )}
      {run.model != null && (
        <>
          <dt>Model</dt>
          <dd class="model">{run.model}</dd>
        </>
      )}
      <dt>Where</dt>
      <dd>
        {run.machine.here ? "this machine" : run.machine.name} · line {run.line}
        {named !== null && named !== "line " + run.line && " (" + named + ")"}
        {run.attempts > 1 && " · started " + run.attempts + " times"}
      </dd>
      {run.woke !== null && (
        <>
          <dt>What woke it</dt>
          <dd>{WOKE[run.woke] ?? run.woke}</dd>
        </>
      )}
      {run.end?.note != null && (
        <>
          <dt>Its note</dt>
          <dd class="note">{workNote(run.end.note)}</dd>
        </>
      )}
      <dt>Session</dt>
      <dd>
        {run.session}
      </dd>
    </dl>
  );
}

/** The events held, with those of an answer added: by their numbers, oldest first, none twice. */
export function withEvents(held: RunEvent[], more: RunEvent[]): RunEvent[] {
  const last = held[held.length - 1]?.seq ?? 0;
  const added = more.filter((event) => event.seq > last);
  return added.length === 0 ? held : [...held, ...added];
}

function View(props: PageProps<RunRead>) {
  const rail = useContext(InDetailsRail);
  const product = props.data.run.product.id;
  const id = props.data.run.id;
  const [saved, setLatest] = useState<RunRead>(props.data);
  const latest = saved.run.id === id && saved.run.product.id === product ? saved : props.data;
  const [events, setEvents] = useState<RunEvent[]>(props.data.events);
  const [live, setLive] = useState(true);
  const [failure, setFailure] = useState<string | null>(null);
  const [stopFailure, setStopFailure] = useState<string | null>(null);
  const reading = useRef({ now: false, wanted: false, of: product + "/" + id });
  const eventsNow = useRef(events);
  eventsNow.current = events;
  const box = useRef<HTMLDivElement>(null);
  const atEnd = useRef(!hasEnded(props.data.run));

  function take(answer: RunRead): void {
    eventsNow.current = withEvents(eventsNow.current, answer.events);
    setEvents(eventsNow.current);
    // A stream read can finish after a newer page refresh has already delivered the reply.
    setLatest((held) => held.run.id === answer.run.id && held.run.product.id === answer.run.product.id
      && (held.frame.change ?? 0) > (answer.frame.change ?? 0) ? held : answer);
  }

  /** Read the events after the last one held, and go on while the kernel says there are more. One read at a time. */
  async function follow(): Promise<void> {
    const mine = reading.current;
    if (mine.now) {
      mine.wanted = true;
      return;
    }
    mine.now = true;
    try {
      let more = true;
      while (more) {
        mine.wanted = false;
        const after = eventsNow.current[eventsNow.current.length - 1]?.seq ?? 0;
        const answer = await read<RunRead>("run", { product, run: id, after, limit: EVENTS_A_READ });
        if (reading.current !== mine) return;
        take(answer);
        more = answer.events_more || mine.wanted;
      }
      setFailure(null);
    } catch (failed) {
      if (reading.current === mine) setFailure(failed instanceof Error ? failed.message : String(failed));
    } finally {
      mine.now = false;
    }
  }

  // The page's own read came (first, or again after a change to the record): another run's starts afresh,
  // the same run's is joined to what is held.
  useLayoutEffect(() => {
    const of = product + "/" + id;
    if (reading.current.of !== of) {
      reading.current = { now: false, wanted: false, of };
      eventsNow.current = [];
      atEnd.current = !hasEnded(props.data.run);
    }
    take(props.data);
    if (props.data.events_more) void follow();
  }, [props.data]);

  // Heard from the moment the page is drawn, so no event falls between its read and its listening.
  useLayoutEffect(
    () =>
      hearRuns((event: StreamRun) => {
        if (event.product === product && event.run === id) void follow();
      }),
    [product, id],
  );
  useLayoutEffect(() => {
    let disconnected = false;
    return hearLive((on) => {
      setLive(on);
      if (on && disconnected && !hasEnded(props.data.run)) void follow();
      disconnected = !on;
    });
  }, [product, id, props.data.run.state]);
  // The page is left: a read still going is no longer this page's, and its loop ends at its next answer.
  useEffect(
    () => () => {
      reading.current = { now: false, wanted: false, of: "" };
    },
    [],
  );

  /** He moved the list: whether he is at its end now is what decides if it follows what is added. */
  function scrolled(): void {
    const pane = box.current;
    if (pane !== null) atEnd.current = pane.scrollHeight - pane.scrollTop - pane.clientHeight < NEAR_END;
  }

  // He stays where he is in the list unless he was at its end; then the list follows what was added.
  // A run still going starts at its end, an ended one at its start; opening "Commands" is the same.
  const tab = runTab(props.route.address, window.location.hash);
  useLayoutEffect(() => {
    const pane = box.current;
    if (pane !== null && atEnd.current) pane.scrollTop = pane.scrollHeight;
  }, [events, tab]);

  const { run, conversation, frame } = latest;
  const zone = frame.zone;
  const going = !hasEnded(run);
  const checked = checksFact(latest.checks);
  const told = latest.package ?? props.data.package;
  const commit = rail && commitOf(props.route);
  if (commit) return <CommitDetail data={props.data} commit={commit} />;
  const actions = <>
    <EnterSession run={run.id} product={frame.banner?.product.id} />
    {run.can.halt && <StopRun row={run} again={props.again} failed={setStopFailure} />}
  </>;
  return (
    <>
      <div class={conversation ? "hd recordHead" : "hd"}>
        <div>
          <div class="kind">{conversation ? "Provost Agent" : kindWords(run)}</div>
          <h1>
            {conversation?.focus ? "About " + conversation.focus : title(run)}
          </h1>
          <p class="one state">{stateWords(run, latest.frame.now_ms, zone)}</p>
        </div>
        {!rail && <div class="hd-r tools">{actions}</div>}
      </div>
      {stopFailure !== null && (
        <p class="err" role="alert">
          {stopFailure}
        </p>
      )}
      {tab === "run" && (
        <>
          {conversation && <Exchange message={conversation} zone={zone} going={going} />}
          {rail ? <RunMenu data={latest} address={props.route.address} />
            : run.report && <dl class="form runfacts"><Work run={run} work={latest.work} /></dl>}
          <Section page="run" name="run" title={run.report || conversation ? "Run details" : "The run"} fact={<RunFact run={run} zone={zone} />}>
            <Facts work={latest.work} run={run} zone={zone} frame={frame} />
          </Section>
          {(!conversation || latest.commits.length > 0) && <Section page="run" name="committed" id="committed" title="What it committed" fact={latest.commits.length === 0 ? "nothing" : plural(latest.commits.length, "commit", "commits")}>
            {rail && latest.commits.length > 0
              ? <div class="detailGroup">
                {latest.commits.map(row => <DetailRow key={row.commit} label={row.subject}
                  title={row.commit} note={row.short + " · " + commitWhere(row)}
                  href={props.route.address + (props.route.address.includes("?") ? "&" : "?") + "commit=" + encodeURIComponent(row.commit)} />)}
              </div>
              : <Committed product={product} run={id} rows={latest.commits} zone={zone} />}
          </Section>}
          {(!conversation || latest.checks.length > 0) && <Section page="run" name="checks" id="checks" title="What the checks said" fact={checked.words} loud={checked.loud}>
            <Checks rows={latest.checks} zone={zone} />
          </Section>}
          {!conversation && <Section page="run" name="dev" id="dev" title="What DEV serves" fact={latest.dev === null ? "not known yet" : "commit " + latest.dev.commit.slice(0, 9)}>
            <Dev dev={latest.dev} zone={zone} />
          </Section>}
          {rail && <div class="detailActions">{actions}</div>}
        </>
      )}
      {tab === "package" && (
        <Section page="run" name="package" title="Its agent package" fact={told !== null ? "told " + timeOf(told.sent_ms, zone) : run.started_ms !== null ? "none was kept" : "not started"}>
          <Told package={told} started={run.started_ms !== null} zone={zone} />
        </Section>
      )}
      {tab === "commands" && (
        <Section
          page="run"
          name="commands"
          title="What it ran"
          fact={
            <span class="ranfact">
              <span class="n">{events.length === latest.events_total ? plural(events.length, "event", "events") : events.length + " of " + latest.events_total + " events"}</span>
              {going && (
                <>
                  {" \u00b7 "}
                  <span class={live ? "lv" : "lv off"} role="status">
                    {live ? "live" : "not live"}
                  </span>
                </>
              )}
            </span>
          }
        >
          {events.length === 0 ? (
            <p class="fine">{going ? "Nothing has come from it yet." : "It left no stream of events."}</p>
          ) : (
            <div class="ran" ref={box} onScroll={scrolled}>
              <Ran events={events} zone={zone} />
            </div>
          )}
          {failure !== null && (
            <p class="err" role="alert">
              {failure}{" "}
              <button class="btn sm go" type="button" onClick={() => void follow()}>
                Read it again
              </button>
            </p>
          )}
        </Section>
      )}
    </>
  );
}

/** What the navigation bar holds: the run's three tabs, the one on view named by the address (or by an old "#told", "#ran"). */
function nav(_data: RunRead, route: Route): NavDef {
  return {
    tabs: [
      { key: "run", label: "Run" },
      { key: "package", label: "Package" },
      { key: "commands", label: "Commands" },
    ],
    address: tabHref(route.address, runTab(route.address, typeof window !== "undefined" ? window.location.hash : ""), TABS[0]),
  };
}

export const page: PageDef<RunRead> = {
  read: (route) => read<RunRead>("run", { product: route.product, run: route.thing, commit: commitOf(route) }),
  frame: (data) => data.frame,
  nav,
  View,
};
