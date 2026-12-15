import { Sources } from "../parts/Sources";
import { useContext, useState, useEffect } from "preact/hooks";
import { change, read } from "../api";
import type { GeneralTask, Made, PlaceAt, ProductsRow, ShutRow } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { Creations } from "../frame/Drafts";
import { needsCount } from "../format";
import { Mark, WORK, markOf } from "../frame/Mark";
import { Figures } from "../parts/Figures";
import { BringIn, BringLine, NewProduct } from "../parts/bring";

import { tabHref } from "../parts/head";

import { go } from "../router";
import "../parts/making.css";

type Glance = PlaceAt<"products">;

/** Keep exceptional holds visible without asking for a routine review. */
function LeavingLine(props: { products: ProductsRow[]; running: number }) {
  const known = props.products.filter((p) => p.leaving !== undefined);
  const named = (rows: ProductsRow[]) =>
    rows.map((p, i) => (
      <>
        {i > 0 && ", "}
        <a key={p.id} href={p.leaving!.href}>
          {p.name}
        </a>
      </>
    ));
  const noLimit = known.filter((p) => p.leaving!.unbounded);
  if (noLimit.length > 0) return <h1 class="verdict leave">Work has no limit set · {named(noLimit)}</h1>;
  if (props.running === 0 && known.some((p) => p.work?.subscription_wait)) {
    return <h1 class="verdict leave">Waiting for subscription usage to reset. Provost will retry automatically.</h1>;
  }
  return null;
}

/** Machine and push failures. Repeated work is represented once in Needs you. */
export function loudWords(row: ProductsRow): string[] {
  const work = row.work ?? null;
  if (work === null) return [];
  const said: string[] = [];
  if (!work.machine.here && work.machine.state !== "heard") said.push("machine " + work.machine.name + " not heard from");
  if (work.not_pushed !== null) said.push("landed work is not on the remote");
  return said;
}

function General({ rows, again }: { rows: GeneralTask[]; again: () => void }) {
  const [busy, setBusy] = useState(false);
  const [words, setWords] = useState("");
  const [assignee, setAssignee] = useState("user");
  const [error, setError] = useState("");
  const mine = rows.filter(row => row.assignee === "user" && row.finished_ms === null).length;
  async function send(body: object) {
    setBusy(true);
    setError("");
    try {
      await change("general", body);
      if ("words" in body) setWords("");
      again();
    } catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }
  return <details class="generalTasks">
    <summary>General Tasks{mine > 0 && <strong> · Needs you ({mine})</strong>}</summary>
    <form class="tools" onSubmit={e => { e.preventDefault(); void send({action:"add", words, assignee}); }}>
      <input class="in" aria-label="General Task" placeholder="Work outside any Product" value={words} maxLength={2000} onInput={e => setWords(e.currentTarget.value)} />
      <select class="in" aria-label="Assignee" value={assignee} onChange={e => setAssignee(e.currentTarget.value)}>
        <option value="user">You</option><option value="agent">Agent advice</option>
      </select>
      <button class="btn sm" disabled={busy || !words.trim()}>Add Task</button>
    </form>
    {error && <p class="err" role="alert">{error}</p>}
    {rows.map(r => <article key={r.id}>
      <strong>GEN-{r.id} · {r.assignee === "user" ? "You" : "Agent"}</strong> {r.action}{" "}
      {r.finished_ms !== null ? <p>{r.result}</p> : <button class="btn sm" disabled={busy}
        onClick={() => send({action:r.assignee === "user" ? "finish" : "consult", number:r.id})}>
        {r.assignee === "user" ? "Mark finished" : "Ask Agent (uses credits)"}
      </button>}
    </article>)}
  </details>;
}

function Row({ row, zone }: { row: ProductsRow; zone: string }) {
  const needs = row.banner.needs;
  const total = needsCount(needs);
  const runs = tabHref(row.href, "runs", "product") + "#" + WORK;
  const mark = markOf(row.banner, zone);
  const loud = loudWords(row);
  const parked = row.work?.parked_features ?? 0;
  const bring = row.bring?.state === "to_vet" || row.bring?.state === "vetted" ? null : row.bring;
  const update = [row.work?.subscription_wait && "Subscription limit · " + row.work.subscription_wait, ...loud, parked && parked + " parked"].filter(Boolean).join(" · ");
  return (
    <article class="project">
      <a class="identity" href={row.href}>
        <h2>
          {row.name} <i>›</i>
        </h2>
        {row.text && <p>{row.text}</p>}
        {row.outcomes_total ? (
          <p>
            <b>
              {row.outcomes_achieved} of {row.outcomes_total} Outcomes achieved
            </b>
          </p>
        ) : (
          row.outcomes_total === 0 && <p>{row.banner.velocity.scope.of ? "No Outcomes defined yet." : "No work planned yet."}</p>
        )}
      </a>
      <Figures banner={row.banner} trend={row.trend} href={(key) => tabHref(row.href, key, "product")} />
      <a class="metric need" href={needs.to_vet && total === 1 ? needs.to_vet : needs.href}>
        <small>Needs you</small>
        <b class={total ? "warn" : ""}>{total}</b>
        <div>{needs.holding ? needs.holding + " holding up work" : needs.to_vet ? "1 to confirm" : needs.actions?.length ? needs.actions.length + " to review" : needs.open ? "Can wait" : "Nothing pending"}</div>
        {total > 0 && <p>Review →</p>}
      </a>
      {(mark || update || bring) && (
        <div class="update">
          <Mark banner={row.banner} zone={zone} />
          {update && <a href={runs}>{update}</a>}
          <BringLine bring={bring} />
        </div>
      )}
    </article>
  );
}

/**
 * A Product in the list that is not found on this machine. It is shown, loud, with why; nothing runs for it.
 * He brings it back by naming its remote again, or takes it off this machine by typing its name.
 */
function ShutRowView(props: { row: ShutRow; again: () => void }) {
  const row = props.row;
  const [asking, setAsking] = useState(false);
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: Event): Promise<void> {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await change<{ deleted: boolean }>("delete", { product: row.id, name: typed });
      props.again();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div class="strip shut">
      <div class="subj">
        <div class="kind">Product</div>
        <div class="name">{row.name}</div>
        <div class="rec loud" role="alert">
          Not found: {row.reason}.
        </div>
      </div>
      <div class="m txt wide">
        <div class="mh">To bring it back</div>
        <div class="mw">
          {row.remote !== null ? "Press Bring in a Product and name its remote again: " + row.remote : "It had no remote, so its record was on this machine only."}
          {!row.missing && " What this machine still holds of it must be taken off first."}
        </div>
        {asking ? (
          <form class="off" onSubmit={submit}>
            <label>
              Type its name, {row.name}, to take it off this machine: <input class="in" value={typed} onInput={(e) => setTyped(e.currentTarget.value)} autocomplete="off" />
            </label>{" "}
            <button class="btn sm" type="submit" disabled={busy || typed !== row.name}>
              Take it off
            </button>{" "}
            <button class="btn sm" type="button" onClick={() => setAsking(false)}>
              Cancel
            </button>
            {error !== null && (
              <p class="err" role="alert">
                {error}
              </p>
            )}
          </form>
        ) : (
          <button class="go" type="button" onClick={() => setAsking(true)}>
            Take it off this machine
          </button>
        )}
      </div>
    </div>
  );
}

function View(props: PageProps<Glance>) {
  const page = props.data.page;
  const drafts = useContext(Creations);
  const [form, setForm] = useState<"new" | "in" | null>(() => {
    if (location.hash === "#new" || location.hash === "#bring") return location.hash === "#new" ? "new" : "in";
    return drafts?.main ? (drafts.main.from === "bring" ? "in" : "new") : null;
  });
  useEffect(() => {
    if (location.hash === "#new" || location.hash === "#bring") setForm(location.hash === "#new" ? "new" : "in");
  }, [props.route.address, location.hash]);
  const [made, setMade] = useState<Made | null>(null);

  /** Made, he is taken to what Provost is doing with it. One whose record was already at that place is said so here first. */
  const [offset, setOffset] = useState(0);
  const total = page.products.length + page.shut.length;
  const start = Math.min(offset, Math.max(0, Math.floor((total - 1) / 25) * 25));
  function started(answer: Made, paused: boolean): void {
    setForm(null);
    if (paused && !answer.restored) return go(answer.product.href);
    if (answer.restored || answer.bring === null) {
      setMade(answer);
      props.again();
    } else go(answer.product.href + "/brought");
  }
  return (
    <>
      <LeavingLine products={page.products} running={page.running} />
      <div class="overviewHead portfolio">
        <h1>Your Products</h1>
        <div class="tools">
          <button class="btn new" type="button" aria-expanded={form === "new"} onClick={() => setForm("new")}>
            + New Product
          </button>
          <button class="btn in" type="button" aria-expanded={form === "in"} onClick={() => setForm("in")}>
            Bring in a Product
          </button>
        </div>
      </div>
      <General rows={page.general ?? []} again={props.again} />
      {!form && total === 0 && <p class="lede">Approved Products will appear here. You can also create one by hand or bring in an existing Product.</p>}
      {form === "new" && <NewProduct profiles={page.profiles} close={() => setForm(null)} again={props.again} made={started} />}
      {form === "in" && <BringIn profiles={page.profiles} close={() => setForm(null)} again={props.again} made={started} />}
      {made !== null && (
        <p class="fine made" role="status">
          <b>{made.product.name}</b> is made.{made.restored && " Its record was already on the remote; it was taken from there and built again here."}{" "}
          <a class="go" href={made.product.href}>
            Open it
          </a>
        </p>
      )}
      <div class="rows">
        {page.products.slice(start, start + 25).map((row) => (
          <Row key={row.id} row={row} zone={props.data.frame.zone} />
        ))}
        {page.shut.slice(Math.max(0, start - page.products.length), Math.max(0, start + 25 - page.products.length)).map((row) => (
          <ShutRowView key={row.id} row={row} again={props.again} />
        ))}
      </div>
      {total > 25 && (
        <div class="turn">
          <button class="btn" disabled={!start} onClick={() => setOffset(start - 25)}>
            Previous
          </button>
          <span>
            {start + 1}–{Math.min(total, start + 25)} of {total}
          </span>
          <button class="btn" disabled={start + 25 >= total} onClick={() => setOffset(start + 25)}>
            Next
          </button>
        </div>
      )}
      <Sources {...props} />
    </>
  );
}

export const page: PageDef<Glance> = {
  read: () => read<Glance>("place"),
  frame: (data) => data.frame,
  first: (data) => data.page.products[0]?.href ?? null,
  View,
};
