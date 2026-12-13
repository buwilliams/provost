import { useContext, useState, useEffect } from "preact/hooks";
import { change, read } from "../api";
import type { Made, PlaceAt, ProductsRow, ShutRow } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { Creations } from "../frame/Drafts";
import { timeOf } from "../format";
import { Mark, WORK, markOf } from "../frame/Mark";
import { Figures } from "../parts/Figures";
import { BringIn, BringLine, NewProduct } from "../parts/bring";

import { tabHref } from "../parts/head";

import { HaltMany } from "../parts/work";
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
  const thrashing = known.filter((p) => p.leaving!.thrashing);
  const safe = noLimit.length === 0 && thrashing.length === 0;
  if (safe && props.running === 0 && known.some((p) => p.work?.subscription_wait)) {
    return <h1 class="verdict leave">Waiting for subscription usage to reset. Provost will retry automatically.</h1>;
  }
  if (safe) return null;
  return (
    <h1 class="verdict leave">
      {noLimit.length > 0 ? <>Work has no limit set · {named(noLimit)}</> : <>Agents are thrashing · {named(thrashing)}</>}
      {noLimit.length > 0 && thrashing.length > 0 && <> Thrashing: {named(thrashing)}.</>}
    </h1>
  );
}

/**
 * The three things of a Product's work that are loud and are no mark (the banner cannot know them): sessions that
 * settle nothing, a machine not heard from, landed work that would not push. Each in a few words; the figures and
 * git's reason are on the Product's Runs tab, where the row's words lead.
 * `stopped`: the row's mark already says the work is stopped or held. Sessions settle nothing while it is, so that
 * is not said a second time beside the mark; it is on the Runs tab still.
 */
export function loudWords(row: ProductsRow, stopped = false): string[] {
  const work = row.work ?? null;
  if (work === null) return [];
  const said: string[] = [];
  if (work.owed.idle_sessions >= 2 && !stopped) said.push("the last " + work.owed.idle_sessions + " sessions settled nothing");
  if (!work.machine.here && work.machine.state !== "heard") said.push("machine " + work.machine.name + " not heard from");
  if (work.not_pushed !== null) said.push("landed work is not on the remote");
  return said;
}

function Row({ row, zone }: { row: ProductsRow; zone: string }) {
  const needs = row.banner.needs;
  const total = needs.open + (needs.to_vet ? 1 : 0);
  const runs = tabHref(row.href, "runs", "product") + "#" + WORK;
  const mark = markOf(row.banner, zone);
  const loud = loudWords(row, mark !== null && mark.what !== "record");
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
      <a class="metric need" href={needs.to_vet && !needs.open ? needs.to_vet : needs.href}>
        <small>Needs you</small>
        <b class={total ? "warn" : ""}>{total}</b>
        <div>{needs.holding ? needs.holding + " holding up work" : needs.to_vet ? "1 to confirm" : needs.open ? "Can wait" : "Nothing pending"}</div>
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

/** Keep a global stop separate from actions for any one Product. */
function StopAllWork({ again }: { again: () => void }) {
  const [confirm, setConfirm] = useState(false);
  return (
    <div class="tools stopAll">
      {confirm ? (
        <>
          <p role="alert">Stop all Runs and coding sessions across every Product? Work stays paused until you resume it.</p>
          <button class="btn sm" type="button" onClick={() => setConfirm(false)}>Cancel</button>
          <HaltMany label="Yes, stop all work" title="Stop agents and sessions for every Product" again={() => { setConfirm(false); again(); }} />
        </>
      ) : (
        <button class="btn sm" type="button" onClick={() => setConfirm(true)}>Stop all work</button>
      )}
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
  function started(answer: Made): void {
    setForm(null);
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
      {!form && total === 0 && <p class="lede">There is no Product yet. Make the first one with &ldquo;+ New Product&rdquo;.</p>}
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
      {(page.running > 0 || page.products.some(p => p.running > 0)) && <StopAllWork again={props.again} />}
      <footer class="synced">Updated · {timeOf(props.data.frame.now_ms, "UTC")} UTC</footer>
    </>
  );
}

export const page: PageDef<Glance> = {
  read: () => read<Glance>("place"),
  frame: (data) => data.frame,
  first: (data) => data.page.products[0]?.href ?? null,
  View,
};
