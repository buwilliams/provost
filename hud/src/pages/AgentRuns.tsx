import { useContext, useEffect, useState } from "preact/hooks";
import { read, type PlaceAt } from "../api";
import { ConversationFilter, EnterSession } from "../frame/SessionDock";
import { secondOf, stampOf } from "../format";
import { HomeRuns, active, runStates, useHomeRuns, type History, type HomeRun } from "../frame/HomeRuns";
import { ProductAction, type Scope } from "../frame/HomeConversation";
import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { Creations } from "../frame/Drafts";
import type { PageDef, PageProps } from "../frame/page";
import { BringIn } from "../parts/bring";
import { Collection } from "../parts/Collection";
import { agentRunsHref, go, importReview, importReviewHref, runsSession, withSession } from "../router";

type Portfolio = PlaceAt<"products">;

function ReviewImport({ id, turn, page }: { id: string; turn?: HomeRun; page: PageProps<Portfolio> }) {
  const rail = useContext(InDetailsRail);
  const drafts = useContext(Creations);
  const actions = useContext(HomeRuns)?.creations;
  const product = turn?.created_product ?? actions?.results[id]?.product;
  const back = turn ? agentRunsHref("products", id) : "/";
  const words = turn
    ? turn.state === "answered" && turn.creation?.bring && turn.creation.words
    : drafts?.legacyImports.get(id);
  if (product && rail) return <div class="detailGroup"><DetailRow label="Open Product" href={product.href} note={product.name} /></div>;
  if (product) return <a class="btn" href={product.href}>Open Product</a>;
  if (!words) return <>
    <p>{turn ? "This Run has no import to review." : "This import was available only in the original tab. Ask the Agent to prepare it again."}</p>
    {!rail && <a href={back}>{turn ? "Back to conversation" : "Back to Products"}</a>}
  </>;
  return <BringIn review={{ address: importReviewHref(id), words }} profiles={page.data.page.profiles}
    again={page.again} close={() => go(back)} made={(made, paused) => {
      actions?.created(id, made.product);
      go(made.product.href + (paused || made.restored || made.bring === null ? "" : "/brought"));
    }} />;
}

/** A bookmarked Run may be older than the history loaded into the sidebar. */
function Detail({ scope, id, page, recent }: { scope: Scope; id: string; page: PageProps<Portfolio>; recent?: HomeRun }) {
  const rail = useContext(InDetailsRail);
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
  const zone = page.data.frame.zone;
  if (turn && importReview(page.route)) return <ReviewImport id={id} turn={turn} page={page} />;
  const time = (ms: number) => stampOf(ms, zone).split(" ")[0] + " " + secondOf(ms, zone);
  return <>
    {!recent && failure && <p role="alert" class="err">{failure} <button class="go" onClick={() => retry(attempt + 1)}>Retry</button></p>}
    {turn ? <article>
      {!rail && scope === "products" && <EnterSession run={id} />}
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
      {scope === "products" && <ProductAction turn={turn} />}
      {rail && scope === "products" && <div class="detailActions"><EnterSession run={id} /></div>}
    </article> : !failure && <p>Reading…</p>}
  </>;
}

function RunList({ history, scope, zone, session }: { session?: string; history: ReturnType<typeof useHomeRuns>; scope: Scope; zone: string }) {
  const rail = useContext(InDetailsRail);
  return <>
    {history.error}
    <Collection name="Agent Runs" rows={history.turns} newest state={history.table}
      href={turn => withSession(agentRunsHref(scope, turn.run), session)} empty="No messages yet."
      columns={[
        { title: "Run", preview: "note", value: turn => turn.run },
        { title: "Message", preview: "title", value: turn => turn.text, display: turn => <span class="chatPreview">{turn.text}</span> },
        { title: "State", preview: "note", value: turn => runStates[turn.state], filter: "select", filterLabel: "states", filterOptions: Object.values(runStates) },
        { title: "Queued", value: turn => turn.created_ms, display: turn => stampOf(turn.created_ms, zone) },
        { title: "Conversation", filterOnly: true, filter: "search", filterLabel: "Runs",
          value: turn => [turn.run, turn.text, turn.message, turn.file, turn.agent].join(" ") },
      ]} />
    {rail && history.older ? <div class="detailActions">{history.older}</div> : history.older}
  </>;
}

/** A filtered read must never replace the Agent's live Requests queue.
 * Each session gets its own page cursor and table state. */
function ConversationRuns({ session, zone }: { session: string; zone: string }) {
  const history = useHomeRuns("products", session);
  return <>
    <ConversationFilter clear={agentRunsHref("products")} />
    {history.loading ? <p>Reading…</p> : <RunList history={history} scope="products" zone={zone} session={session} />}
  </>;
}

function View(page: PageProps<Portfolio>) {
  const { data, route } = page;
  const history = useContext(HomeRuns);
  const scope = route.name === "profile-runs" ? "profiles" : "products";
  const zone = data.frame.zone;
  const id = route.thing;
  const review = importReview(route);
  const session = runsSession(route);
  return <div class="homeRuns">
    <div class="overviewHead"><h1>{review ? "Review import" : id ? "Conversation" : "Agent Runs"}</h1></div>
    {review && !id ? <ReviewImport key={review} id={review} page={page} />
      : !data.frame.home_runs || !history ? <p>Update the Provost server to save and reopen Agent Runs.</p>
      : session ? <ConversationRuns key={session} session={session} zone={zone} />
      : history.loading ? <p>Reading…</p>
      : id ? <Detail key={scope + id} scope={scope} id={id} page={page} recent={history.turns.find(turn => turn.run === id)} />
      : <RunList history={history} scope={scope} zone={zone} />}
  </div>;
}

export const page: PageDef<Portfolio> = {
  read: () => read<Portfolio>("place"),
  frame: data => data.frame,
  View,
};
