import { useContext, useState, useEffect, useRef } from "preact/hooks";
import { DetailMenu, InDetailsRail } from "../frame/detailContext";
import { railHref, railView } from "../frame/detailLinks";
import { DetailRow } from "../frame/DetailRow";
import { discoverProduct } from "../parts/discover";
import { change, read } from "../api";
import type { Made, PlaceAt, ProductsRow, ShutRow } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { Creations } from "../frame/Drafts";
import { UploadContext } from "../frame/Uploads";
import { needsCount } from "../format";
import { Mark, WORK, markOf } from "../frame/Mark";
import { Figures } from "../parts/Figures";
import { BringIn, BringLine, NewProduct, refusalWords } from "../parts/bring";

import { tabHref } from "../parts/head";

import { go } from "../router";
import "../parts/making.css";

type Glance = PlaceAt<"products">;

/** Keep exceptional holds visible without asking for a routine review. */
function LeavingLine(props: { products: ProductsRow[]; running: number }) {
  const known = props.products.filter((p) => p.leaving !== undefined);
  const rail = useContext(InDetailsRail);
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
  if (rail && noLimit.length) return <div class="detailGroup">
    {noLimit.map(p => <DetailRow key={p.id} label={p.name} note="Work has no limit set" href={p.leaving!.href} attention />)}
  </div>;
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

function Row({ row, zone }: { row: ProductsRow; zone: string }) {
  const needs = row.banner.needs;
  const total = needsCount(needs);
  const runs = tabHref(row.href, "runs", "product") + "#" + WORK;
  const mark = markOf(row.banner, zone);
  const loud = loudWords(row);
  const parked = row.work?.parked_features ?? 0;
  const paused = row.banner.product.paused || row.banner.product.halted;
  const bring = row.bring?.state === "to_vet" || row.bring?.state === "vetted" || row.bring?.state === "studied"
    || (paused && row.bring?.state !== "could_not") ? null : row.bring;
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
  const rail = useContext(InDetailsRail);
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
          <div class={rail ? "detailActions" : undefined}>
            <button class="go" type="button" onClick={() => setAsking(true)}>Take it off this machine</button>
          </div>
        )}
      </div>
    </div>
  );
}

function View(props: PageProps<Glance>) {
  const page = props.data.page;
  const menu = useContext(DetailMenu);
  const rail = useContext(InDetailsRail);
  const create = useRef<HTMLButtonElement>(null);
  const plan = useRef<HTMLDetailsElement>(null);
  const address = useRef<HTMLInputElement>(null);
  const remaining = useContext(UploadContext)?.rows.filter(job => !job.product && job.state === "unassigned")
    .reduce((count, job) => count + (job.unassigned?.length ?? job.ids.length), 0) ?? 0;
  const drafts = useContext(Creations);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [remote, setRemote] = useState("");
  async function discover(path?: string) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await discoverProduct(path);
    } catch (failure) {
      setError(refusalWords(failure));
      props.again();
    } finally {
      setBusy(false);
    }
  }
  const previousHash = useRef(location.hash);
  const [form, setForm] = useState<"new" | "in" | "import" | null>(() => {
    if (location.hash === "#bring") return "import";
    return drafts?.main ? (drafts.main.from === "bring" ? "in" : "new") : null;
  });
  useEffect(() => {
    const previous = previousHash.current;
    previousHash.current = location.hash;
    if (previous !== location.hash && ["#bring", "#plan"].includes(previous)) {
      setForm(null);
      if (plan.current) plan.current.open = false;
    }
    if (location.hash === "#bring") setForm("import");
    if (location.hash === "#new" || location.hash === "#plan") {
      setForm(null);
      if (location.hash === "#new") {
        if (plan.current) plan.current.open = false;
        create.current?.focus();
      }
    }
  }, [props.route.address, location.hash]);
  useEffect(() => {
    if (form === "import") address.current?.focus();
    if (location.hash !== "#plan" || !plan.current) return;
    plan.current.open = true;
    plan.current.querySelector("button")?.focus();
  }, [props.route.address, location.hash, form]);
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
  if (menu) return menu;
  if (rail && railView(props.route) === "summaries") {
    const missing = new URLSearchParams(props.route.address.split("?")[1]).get("missing");
    const shut = page.shut.find(p => p.id === missing);
    if (shut) return <ShutRowView row={shut} again={props.again} />;
    return <nav aria-label="Products">
      <h1>Products</h1>
      <LeavingLine products={page.products} running={page.running} />
      <div class="detailGroup">
        {page.products.map(row => {
          const needs = needsCount(row.banner.needs);
          const progress = row.outcomes_total ? row.outcomes_achieved + " of " + row.outcomes_total + " Outcomes achieved" : null;
          const note = [progress, needs ? needs + " need you" : null, ...loudWords(row)].filter(Boolean).join(" · ");
          return <DetailRow key={row.id} label={row.name} note={note} href={row.href} />;
        })}
        {page.shut.map(row => <DetailRow key={row.id} label={row.name} note="Not found on this machine" attention
          href={railHref("/", "summaries") + "&missing=" + encodeURIComponent(row.id)} />)}
      </div>
      <div class="detailGroup">
        <DetailRow label="New Product" icon="add" href="/#new" />
        <DetailRow label="Bring in a Product" icon="sources" href="/#bring" />
        {remaining > 0 && <DetailRow label="Uploads" value={remaining} href="/uploads" />}
      </div>
    </nav>;
  }
  const summaries = page.products.slice(start, start + 25).map((row) => (
    <Row key={row.id} row={row} zone={props.data.frame.zone} />
  ));
  const choosing = rail && location.hash === "#new";
  const planning = rail && location.hash.startsWith("#plan");
  const closePlan = () => rail ? go("/#plan") : setForm(null);
  const startProduct = <button ref={create} class="btn new" type="button" disabled={busy} onClick={() => void discover()}>
    {choosing ? "Start with an idea" : "+ New Product"}
  </button>;
  return (
    <>
      {rail ? <>
        <h1>{choosing ? "New Product" : planning ? "Start with a plan" : "Bring in a Product"}</h1>
        {choosing && <>
          <div class="detailGroup">
            <DetailRow label="Use saved Sources" href="/uploads" icon="upload" />
            <DetailRow label="Bring in a Product" href="/#bring" icon="sources" />
            <DetailRow label="Start with a plan" href="/#plan" icon="report" />
          </div>
          <div class="detailActions">{startProduct}</div>
        </>}
        {location.hash === "#plan" && <div class="detailGroup">
          <DetailRow label="Plan from a specification" href="/#plan-spec" />
          <DetailRow label="Plan from a repository" href="/#plan-repo" />
        </div>}
      </> : <>
        <LeavingLine products={page.products} running={page.running} />
        <div class="overviewHead portfolio">
          <h1>Your Products</h1>
          <div class="tools">
            {startProduct}
            <button class="btn in" type="button" disabled={busy} aria-expanded={form === "import"} onClick={() => { setError(""); setForm("import"); }}>
              Bring in a Product
            </button>
          </div>
        </div>
      </>}
      {(rail ? location.hash === "#bring" : form === "import") && <form class="newp" onSubmit={e => { e.preventDefault(); if (remote.trim()) void discover(remote.trim()); }}>
        <label>Git address or repository folder<input ref={address} class="ta" required value={remote} onInput={e => setRemote(e.currentTarget.value)} /></label>
        <p class="fine">The Agent will look for a specification and save its findings in Sources. This can use credits. Existing Provost records keep their settings.</p>
        <div class={rail ? "detailActions" : "btns"}>
          <button type="submit" class="btn p" disabled={busy || !remote.trim()}>{busy ? "Opening…" : "Open Product"}</button>
          <button type="button" class="btn" disabled={busy} onClick={() => { setForm(null); setError(""); if (rail) go("/"); }}>Cancel</button>
        </div>
      </form>}
      {error && <p role="alert" class="err">{error}</p>}
      {!rail && !form && total === 0 && !remaining && <p class="lede">Start a conversation in a new Product, drop files here or bring in a repository.</p>}
      {!rail && !form && <details ref={plan} class="fine"><summary>Start with a plan</summary>
        <button class="go" onClick={() => setForm("new")}>Plan from a specification</button>{" · "}
        <button class="go" onClick={() => setForm("in")}>Plan from a repository</button>
      </details>}
      {(rail ? location.hash === "#plan-spec" : form === "new") && <NewProduct profiles={page.profiles} close={closePlan} again={props.again} made={started} />}
      {(rail ? location.hash === "#plan-repo" : form === "in") && <BringIn profiles={page.profiles} close={closePlan} again={props.again} made={started} />}
      {made && rail && <div class="detailGroup"><DetailRow label={made.product.name} note={made.restored ? "Restored from the remote" : "Product created"} href={made.product.href} /></div>}
      {made !== null && !rail && (
        <p class="fine made" role="status">
          <b>{made.product.name}</b> is made.{made.restored && " Its record was already on the remote; it was taken from there and built again here."}{" "}
          <a class="go" href={made.product.href}>
            Open it
          </a>
        </p>
      )}
      {!rail && <div class="rows productList">
        {summaries}
        {page.shut.slice(Math.max(0, start - page.products.length), Math.max(0, start + 25 - page.products.length)).map((row) => (
          <ShutRowView key={row.id} row={row} again={props.again} />
        ))}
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
        {remaining > 0 && <p class="fine">
          {remaining === 1 ? "One Source needs" : remaining + " Sources need"} a Product.{" "}
          <a class="go" href="/uploads">Give the Agent more context in Uploads</a>
        </p>}
      </div>}
    </>
  );
}

export const page: PageDef<Glance> = {
  read: () => read<Glance>("place"),
  frame: (data) => data.frame,
  first: (data) => data.page.products[0]?.href ?? null,
  View,
};
