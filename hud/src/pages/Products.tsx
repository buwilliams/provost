import {openTalk} from "../parts/tell";
// The glance: the Products stop. One row for each Product, drawn from what the kernel gives.
// It has no tabs and no bar: its two parts are Sections that fold, as on every other screen ("Your Products", open
// on arriving, and "Needs you", every open question across the Products). "Halt everything" is in the one Menu while anything runs; a Product's Configure
// and its variations side by side are in the Menu once he is inside the Product.
// A row says no sentence of its work (item 262): where the work is stopped, or its record takes no change, is the
// one short mark in the row's Needs you cell, the same mark as the banner's; what "~" means is on the "~" itself.

import { useState } from "preact/hooks";
import { change, read } from "../api";
import type { Made, PlaceAt, ProductsRow, ShutRow } from "../api";
import type { MenuAt, PageDef, PageProps } from "../frame/page";
import { estimateWords, minutes, needWords, signed, standardWords, standingWords, velocityFigure } from "../format";
import { Mark, WORK, markOf } from "../frame/Mark";
import { Approx } from "../parts/Approx";
import { BringIn, BringLine, NewProduct, REMOTE } from "../parts/bring";
import { Bars, Sparkline } from "../parts/charts";
import { tabHref } from "../parts/head";
import { Section } from "../parts/Section";
import { HaltMany } from "../parts/work";
import { go } from "../router";
import type { Route } from "../router";
import "../parts/making.css";
import "./products.css";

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
  if (safe && props.running === 0 && known.some(p => p.work?.subscription_wait)) {
    return <h1 class="verdict leave">Waiting for subscription usage to reset. Provost will retry automatically.</h1>;
  }
  if (safe) return null;
  return (
    <h1 class="verdict leave">
      {noLimit.length>0?<>Work has no limit set · {named(noLimit)}</>:<>Agents are thrashing · {named(thrashing)}</>}
      {noLimit.length > 0 && thrashing.length > 0 && <> Thrashing: {named(thrashing)}.</>}
    </h1>
  );
}

const PAGE = "products";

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

function Figures(props: { row: ProductsRow }) {
  const b = props.row.banner;
  const velocity = velocityFigure(b.velocity.value);
  const last = b.pace.last;
  // One cell says it for all three only where none of the three has a figure: a Pace that is there is shown.
  if (velocity === null && last === null) {
    return (
      <div class="m dim txt wide">
        <div class="mh">Velocity &middot; Pace &middot; Estimate for completion</div>
        <div class="mv">no figures yet</div>
      </div>
    );
  }
  const estimate = estimateWords(b.estimate);
  const left = b.estimate.left === 1 ? "1 Feature left" : b.estimate.left + " Features left";
  return (
    <>
      {velocity === null ? (
        <a href={tabHref(props.row.href,"velocity","product")} class="m dim txt">
          <div class="mh">Velocity</div>
          <div class="mv">no figures yet</div>
        </a>
      ) : (
        <a href={tabHref(props.row.href,"velocity","product")} class="m">
          <div class="mh">Velocity</div>
          <div class="mv">
            {velocity}
            {b.velocity.approx && <Approx why={b.approx_why} />}
          </div>
          <div class="mw">
            {standingWords(b.velocity.standing)}
            {b.velocity.quality.measured ? "" : " · quality not measured"}
          </div>
          <Sparkline points={props.row.trend} />
        </a>
      )}
      {last === null ? (
        <a href={tabHref(props.row.href,"pace","product")} class="m dim txt">
          <div class="mh">Pace</div>
          <div class="mv">no figures yet</div>
        </a>
      ) : (
        <a href={tabHref(props.row.href,"pace","product")} class="m">
          <div class="mh">Pace</div>
          <div class="mv">{minutes(last.minutes)}</div>
          <div class="mw">{standardWords(b.pace.standard_minutes)}</div>
          <Bars loops={b.pace.loops} standard={b.pace.standard_minutes} />
          <div class="ms">convergence {signed(last.convergence)}</div>
        </a>
      )}
      {estimate.figure === null ? (
        <a href={tabHref(props.row.href,"estimate","product")} class="m dim txt">
          <div class="mh">Estimate for completion</div>
          <div class="mv">{estimate.words}</div>
        </a>
      ) : (
        <a href={tabHref(props.row.href,"estimate","product")} class="m">
          <div class="mh">Estimate for completion</div>
          <div class="mv">
            {estimate.figure}
            {estimate.approx && <Approx why={b.approx_why} />}
          </div>
          <div class="mw">{estimate.words}</div>
          <div class="ms">{left}</div>
        </a>
      )}
    </>
  );
}

function Row(props: { row: ProductsRow; zone: string }) {
  const row = props.row;
  const needs = row.banner.needs;
  const rest = needs.open - needs.holding;
  // What Provost made of it waits for him to confirm: said in the cell, though it is no ask.
  const toConfirm = needs.to_vet ?? null;
  const asks = needWords(needs.open, needs.holding);
  const runs = tabHref(row.href, "runs", "product") + "#" + WORK;
  const mark = markOf(row.banner, props.zone);
  const loud = loudWords(row, mark !== null && mark.what !== "record");
  // Features the agents parked: nothing starts them again by itself and they are no ask, so the row says how many.
  const parked = row.work?.parked_features ?? 0;
  // A Product on this machine only: said quietly, with the way to attach a remote (its Remote part, opened).
  // Where a remote is already asked for, Needs you counts that and leads to it: it is not said twice.
  const oneMachine = row.banner.record.state === "no_remote" && (needs.remote ?? null) === null;
  // That it is his to confirm is said in the Needs you cell; the line is for what Provost is still doing with it.
  const bring = row.bring !== null && row.bring.state !== "to_vet" ? row.bring : null;
  return (
    <div class="strip">
      <div class="subj">
        <div class="kind">Product</div>
        <div class="name">
          <a href={row.href}>
            {row.name}
            <i>&rsaquo;</i>
          </a>
        </div>
        {row.text !== null && <div class="state">{row.text}</div>}
        {loud.length > 0 && (
          <div class="state work loud">
            <a href={runs} title="Open its runs.">
              {loud.join(" \u00b7 ")}
            </a>
          </div>
        )}
        {row.work?.subscription_wait && <a class="state" href={runs}>Subscription limit · {row.work.subscription_wait}</a>}
        <BringLine bring={bring} />
        <div class="ql chg">
          {row.running > 0 && (
            <a class="running" href={runs} title="Open its runs.">
              {row.running} running
            </a>
          )}
          {parked > 0 && (
            <a class="parked" href={runs} title="Parked: no agent works them, and nothing starts them again by itself. They are named on its Runs tab.">
              {parked} parked
            </a>
          )}

          {oneMachine && (
            <a class="onemachine" href={row.href + "#" + REMOTE} title="On this machine only: no remote is attached. Attach one here.">
              this machine only &middot; attach a remote
            </a>
          )}
        </div>
      </div>
      <Figures row={row} />
      {/* As the banner's cell: the count and its words lead to the list, "1 to confirm" to what Provost made of it, the mark to where the work is set going again. */}
      <div class={needs.holding > 0 ? "m need" : "m need calm"}>
        <div class="mh">
          <a class="nl" href={needs.href} title="Open the list of what needs you">
            Needs you
          </a>
          <Mark banner={row.banner} zone={props.zone} />
        </div>
        <a class="mv" href={needs.href} title="Open the list of what needs you" aria-label={needs.open + " need you"}>
          {needs.open}
        </a>
        <div class="mw">
          {toConfirm !== null && (
            <>
              <a class="toconfirm" href={toConfirm} title={"Confirm what Provost made of " + row.name}>
                1 to confirm
              </a>
              {needs.open > 0 && <span class="sep"> &middot; </span>}
            </>
          )}
          {(toConfirm === null || needs.open > 0) && (
            <a class="asks" href={needs.href}>
              {asks}
            </a>
          )}
        </div>
        <div class="ms">{needs.holding > 0 && rest > 0 ? rest + (rest === 1 ? " pauses nothing" : " pause nothing") : ""}</div>
        {needs.open > 0 && (
          <a class="op" href={needs.href}>
            Open the list
          </a>
        )}
      </div>
    </div>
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
          {row.remote !== null
            ? "Press Bring in an existing Product and name its remote again: " + row.remote
            : "It had no remote, so its record was on this machine only."}
          {!row.missing && " What this machine still holds of it must be taken off first."}
        </div>
        {asking ? (
          <form class="off" onSubmit={submit}>
            <label>
              Type its name, {row.name}, to take it off this machine:{" "}
              <input class="in" value={typed} onInput={(e) => setTyped(e.currentTarget.value)} autocomplete="off" />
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
  const [form, setForm] = useState<"new" | "in" | null>(null);
  const [made, setMade] = useState<Made | null>(null);

  /** Made, he is taken to what Provost is doing with it. One whose record was already at that place is said so here first. */
  const [offset,setOffset]=useState(0);
  const total=page.products.length+page.shut.length;
  const start=Math.min(offset,Math.max(0,Math.floor((total-1)/25)*25));
  function started(answer: Made,planning=false): void {
    setForm(null);
    if(planning&&!answer.restored){go(answer.product.href);openTalk();return;}
    if (answer.restored || answer.bring === null) {
      setMade(answer);
      props.again();
    } else go(answer.product.href + "/brought");
  }
  return (
    <>
      <LeavingLine products={page.products} running={page.running} />
      <Section
        page={PAGE}
        name="products"
        title="Your Products"
        fact={page.products.length + page.shut.length === 0 ? "none yet" : String(page.products.length + page.shut.length)}
        first
        bare
        right={
          <>
            <button class="add new" type="button" aria-expanded={form === "new"} onClick={() => setForm("new")}>
              + New Product
            </button>
            <button class="add in" type="button" aria-expanded={form === "in"} onClick={() => setForm("in")}>
              Bring in an existing Product
            </button>
          </>
        }
      >
      {page.products.length + page.shut.length === 0 && <p class="lede">There is no Product yet. Make the first one with &ldquo;+ New Product&rdquo;.</p>}
      {form === "new" && <NewProduct agents={page.agents} close={() => setForm(null)} again={props.again} made={started} />}
      {form === "in" && <BringIn agents={page.agents} close={() => setForm(null)} again={props.again} made={started} />}
      {made !== null && (
        <p class="fine made" role="status">
          <b>{made.product.name}</b> is made.{made.restored && " Its record was already on the remote; it was taken from there and built again here."}{" "}
          <a class="go" href={made.product.href}>
            Open it
          </a>
        </p>
      )}
      <div class="rows">
        {page.products.slice(start,start+25).map((row) => (
          <Row key={row.id} row={row} zone={props.data.frame.zone} />
        ))}
        {page.shut.slice(Math.max(0,start-page.products.length),Math.max(0,start+25-page.products.length)).map((row) => (
          <ShutRowView key={row.id} row={row} again={props.again} />
        ))}
      </div>
      {total>25&&<div class="turn">
        <button class="btn" disabled={!start} onClick={()=>setOffset(start-25)}>Previous</button>
        <span>{start+1}–{Math.min(total,start+25)} of {total}</span>
        <button class="btn" disabled={start+25>=total} onClick={()=>setOffset(start+25)}>Next</button>
      </div>}
      </Section>

    </>
  );
}

/** The Menu's one entry at the glance, under "Here": "Halt everything", while any Product has a run at work, as it stood on the page. */
function menu(data: Glance, _route: Route, at: MenuAt) {
  if (!data.page.products.some((p) => p.running > 0)) return null;
  return (
    <HaltMany
      label="Stop all work"
      title="Stop every agent of every Product now, and every coding agent session of yours; each Product is paused until you press Resume"
      again={() => {
        at.again();
        at.close();
      }}
    />
  );
}

export const page: PageDef<Glance> = {
  read: () => read<Glance>("place"),
  frame: (data) => data.frame,
  first: (data) => data.page.products[0]?.href ?? null,
  menu,
  View,
};
