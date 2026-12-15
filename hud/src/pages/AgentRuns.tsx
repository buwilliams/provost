import { useContext, useEffect, useState } from "preact/hooks";
import { read, type PlaceAt } from "../api";
import { secondOf, stampOf } from "../format";
import { HomeRuns, active, runStates, type History, type HomeRun } from "../frame/HomeRuns";
import type { Scope } from "../frame/HomeConversation";
import type { PageDef, PageProps } from "../frame/page";
import { Collection } from "../parts/Collection";
import { agentRunsHref } from "../router";

type Portfolio = PlaceAt<"products">;

/** A bookmarked Run may be older than the history loaded into the sidebar. */
function Detail({ scope, id, zone, recent }: { scope: Scope; id: string; zone: string; recent?: HomeRun }) {
  const [detail, setDetail] = useState<HomeRun>();
  const [failure, setFailure] = useState("");
  const [attempt, retry] = useState(0);
  useEffect(() => {
    if (recent) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    async function fetchRun() {
      try {
        const result = await read<History>("conversation", { home: scope, run: id });
        if (stopped) return;
        const row = result.turns.find(turn => turn.run === id && turn.scope === scope);
        if (!row) throw new Error("Run not found.");
        setDetail(row);
        setFailure("");
        if (active(row)) timer = setTimeout(fetchRun, 3000);
      } catch (error) {
        if (!stopped) setFailure(error instanceof Error ? error.message : String(error));
      }
    }
    void fetchRun();
    return () => { stopped = true; clearTimeout(timer); };
  }, [scope, id, !!recent, attempt]);

  const turn = recent ?? detail;
  const time = (ms: number) => stampOf(ms, zone).split(" ")[0] + " " + secondOf(ms, zone);
  return <>
    {!recent && failure && <p role="alert" class="err">{failure} <button class="go" onClick={() => retry(attempt + 1)}>Retry</button></p>}
    {turn ? <article>
      <dl>
        <dt>Status</dt><dd><span role="status" class="badge" data-value={runStates[turn.state]}>{runStates[turn.state]}</span></dd>
        {turn.agent && <><dt>Agent</dt><dd>{turn.agent}</dd></>}
        <dt>Queued</dt><dd>{time(turn.created_ms)}</dd>
        {turn.started_ms != null && <><dt>Started</dt><dd>{time(turn.started_ms)}</dd></>}
        {turn.ended_ms != null && <><dt>Ended</dt><dd>{time(turn.ended_ms)}</dd></>}
        {turn.file && <><dt>File</dt><dd>{turn.file}</dd></>}
      </dl>
      <h2>You</h2><p>{turn.text}</p>
      {turn.message && <><h2>{turn.state === "failed" ? "What went wrong" : "Provost Agent"}</h2><p>{turn.message}</p></>}
    </article> : !failure && <p>Reading…</p>}
  </>;
}

function View({ data, route }: PageProps<Portfolio>) {
  const history = useContext(HomeRuns);
  const scope = route.name === "profile-runs" ? "profiles" : "products";
  const zone = data.frame.zone;
  const id = route.thing;
  return <div class="homeRuns">
    <div class="overviewHead"><h1>{id ? "Conversation" : "Agent Runs"}</h1></div>
    {!data.frame.home_runs || !history ? <p>Update the Provost server to save and reopen Agent Runs.</p>
      : history.loading ? <p>Reading…</p>
      : id ? <Detail key={scope + id} scope={scope} id={id} zone={zone} recent={history.turns.find(turn => turn.run === id)} />
      : <>
        {history.error}
        <Collection name="Agent Runs" rows={history.turns} newest state={history.table}
          href={turn => agentRunsHref(scope, turn.run)} empty="No messages yet."
          columns={[
            { title: "Run", value: turn => turn.run },
            { title: "Message", value: turn => turn.text, display: turn => <span class="chatPreview">{turn.text}</span> },
            { title: "State", value: turn => runStates[turn.state], filter: "select", filterLabel: "states", filterOptions: Object.values(runStates) },
            { title: "Queued", value: turn => turn.created_ms, display: turn => stampOf(turn.created_ms, zone) },
            { title: "Conversation", filterOnly: true, filter: "search", filterLabel: "Runs",
              value: turn => [turn.run, turn.text, turn.message, turn.file, turn.agent].join(" ") },
          ]} />
        {history.older}
      </>}
  </div>;
}

export const page: PageDef<Portfolio> = {
  read: () => read<Portfolio>("place"),
  frame: data => data.frame,
  View,
};
