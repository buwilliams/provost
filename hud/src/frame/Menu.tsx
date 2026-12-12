import type { ComponentChildren } from "preact";
import type { Frame } from "../api";
import { clockOf, recordWords } from "../format";
import "./mark.css";
import { budgetHref } from "../parts/Budget";
import { compareHref, pageUnder, productTab } from "../router";
import type { Route } from "../router";

/** One entry that is a link: one line, with what it is said on hover. */
function Entry(props: { title: string; href: string; words: string; close: () => void }) {
  return (
    <a role="menuitem" href={props.href} title={props.words} onClick={props.close}>
      <b>{props.title}</b>
    </a>
  );
}

/** The zone every time on the pages is written in: "UTC", or the place with its short name ("America/New_York (EDT)"). */
function zoneWords(frame: Frame): string {
  const short = clockOf(frame.now_ms, frame.zone).zone;
  return short === frame.zone || short === "" ? frame.zone : frame.zone + " (" + short + ")";
}

/**
 * The one Menu, by place, under the top bar's button. Three groups under small headings:
 * - Here: what the page in view gives of its own (`here`: what needs him, what changed and the history at this
 *   place, and what he can do here), headed with the place. Left out where the page gives nothing.
 * - The Product in view, by its name: its pages. Left out where no Product is in view.
 * - Provost: what belongs to no one Product, Sign out, and at the foot, quiet, where the record of the Product in
 *   view is stored up to and the zone the times are in.
 * An entry is there under the condition its button or link had on the page; what does not apply is left out.
 */
export function Menu(props: { frame: Frame | null; route?: Route | null; place?: string | null; here?: ComponentChildren; close: () => void }) {
  const frame = props.frame;
  const route = props.route ?? null;
  const product = frame?.banner?.product ?? null;
  const here = props.here ?? null;
  // At the Product itself, what "Here" says already is said once, there: the page gives it under these conditions.
  const atProduct = route?.name === "product" && here !== null;
  const needsHere = atProduct && (frame?.banner?.needs.open ?? 0) > 0;
  const changedHere = atProduct && (frame?.changed?.total ?? 0) > 0;
  const close = props.close;
  // What Provost made of the Product waits for him to confirm: no ask, and so an entry of its own.
  const toConfirm = frame?.banner?.needs.to_vet ?? null;
  // Where the record of the Product in view is stored up to: quiet, at the foot. Trouble with it is the banner's mark.
  const record = frame !== null && frame.banner ? recordWords(frame.banner.record, frame.zone) : null;
  return (
    <div id="menu" class="on" role="menu">
      {here !== null && (
        <details class="grp here" open={product===null} aria-label={"Here" + (props.place != null ? ": " + props.place : "")}>
          <summary class="gh">Here{props.place != null && <> &middot; {props.place}</>}</summary>
          <div class="gb">{here}</div>
        </details>
      )}
      {product !== null && (
        <details class="grp product" aria-label={product.name}>
          <summary class="gh">Product tools · {product.name}</summary>
          <div class="gb">
            {toConfirm !== null && <Entry title={"Confirm what Provost made of " + product.name} href={toConfirm} words="What Provost made of it from your words, or brought in: read it, and say it reads right. Nothing waits on it." close={close} />}
            {!needsHere && <Entry title="What needs you" href={productTab(product.href, "needs")} words="The open questions, those that pause work first." close={close} />}
            {!changedHere && <Entry title="Change details" href={pageUnder(product.href, "changed")} words="Inspect changes across the Product." close={close} />}
            <Entry title="Budget and dates" href={budgetHref(product.href)} words="The budget of the Product itself, and the budget and the dates of each open Release, to change." close={close} />
            <Entry title="Configure" href={pageUnder(product.href, "configure")} words="The Outcomes, Releases, Features and Tasks, the documents, what stands and the coding agent, to change by hand." close={close} />
            <Entry title="Limits" href={pageUnder(product.href, "limits")} words="What the work may spend and how long it may run without you." close={close} />
            <Entry title="The measures" href={productTab(product.href, "velocity")} words="Velocity term by term, Pace loop by loop, and the rows behind them." close={close} />
            {frame?.agent?.billing !== "subscription" && <Entry title="Cost figure" href={pageUnder(product.href, "cost")} words="Give the figure from your bill. Spent and Velocity follow it." close={close} />}
            <Entry title="From outside" href={pageUnder(product.href, "outside")} words="A reviewer's words, the bill, a date: what only you have. Provost places it and says where it went." close={close} />
            <Entry title="Variations, side by side" href={compareHref(product.id, null, route?.line ?? null)} words="The Product's variations beside the main line." close={close} />
            {!atProduct && <Entry title="Activity" href={pageUnder(product.href, "history")} words="Every change to the record, newest first." close={close} />}
            <Entry title="Leaving" href={pageUnder(product.href, "leaving")} words="What goes on without you, and what would stop it." close={close} />
          </div>
        </details>
      )}
      <div class="grp provost" role="group" aria-label="Provost">
        <div class="gh">Provost</div>
        <div class="gb">
          <Entry title="Products" href="/" words="Your Products" close={close}/>
          <Entry title="New Product" href="/#new" words="Start with your words or a spec" close={close}/>
          <Entry title="Bring in a Product" href="/#bring" words="Start with an existing project" close={close}/>
          <Entry title="Coding agent sessions" href="/terminals" words="Your own sessions that are open. Find one again, or end it." close={close} />
          <Entry title="Machines" href="/machines" words="Where runs work. Add a runner on another machine." close={close} />
          <Entry title="Tokens" href="/tokens" words="What an agent signs in with. Made and struck by you." close={close} />
          <a role="menuitem" href="https://github.com/buwilliams/provost#readme" target="_blank" rel="noopener" title="Open the Provost guide" onClick={close}><b>Provost guide ↗</b></a>
          <form method="post" action="/signout">
            <button type="submit" role="menuitem">
              <b>Sign out</b>
            </button>
          </form>
        </div>
        {record !== null && <p class={record.loud ? "zone record loud" : "zone record"}>{record.text}</p>}
        {frame !== null && <p class="zone">Times are in {zoneWords(frame)}.</p>}
      </div>
    </div>
  );
}
