import type { Banner as BannerData, Estimate, Pace, Velocity } from "../api";
import { lineName } from "./page";
import { productTab } from "../router";
import { estimateWords, minutes, needWords, standardWords, standingWords, velocityFigure } from "../format";
import { Approx } from "../parts/Approx";
import { Mark } from "./Mark";

const NONE = "no figures yet";

/** The mark after a figure that holds an estimated part: a space and "~" at the figure's own size, with what it means on the mark itself. */
export function Tilde(props: { why?: string | null }) {
  return <Approx why={props.why} />;
}

export function VelocityCell(props: { velocity: Velocity; href: string; why?: string | null }) {
  const v = props.velocity;
  const figure = velocityFigure(v.value, v.standing);
  // The Product's Velocity, the same on every page.
  const head = "Velocity";
  if (figure === null) {
    return (
      <a class="m dim" href={props.href}>
        <div class="mh">{head}</div>
        <div class="mv">{NONE}</div>
      </a>
    );
  }
  // "Ahead" with no check behind it is not yet earned: that quality is not measured is said first, so it is never the part cut off.
  const words = [v.quality.measured ? "" : "quality not measured", standingWords(v.standing), v.frozen ? "as it stood when met" : ""];
  return (
    <a class="m" href={props.href} title={v.of.name + ": " + words.filter((w) => w !== "").join(", ")}>
      <div class="mh">{head}</div>
      <div class="mv">
        {figure}
        {v.approx && <Tilde why={props.why} />}
      </div>
      <div class="mw">{words.filter((w) => w !== "").join(" · ")}</div>
    </a>
  );
}

export function PaceCell(props: { pace: Pace; href: string }) {
  const last = props.pace.last;
  if (last === null) {
    return (
      <a class="m dim" href={props.href}>
        <div class="mh">Pace</div>
        <div class="mv">{NONE}</div>
      </a>
    );
  }
  return (
    <a class="m" href={props.href}>
      <div class="mh">Pace</div>
      <div class="mv">{minutes(last.minutes)}</div>
      <div class="mw">
        {standardWords(props.pace.standard_minutes)}
        {last.claimed ? " · landing claimed" : ""}
      </div>
    </a>
  );
}

export function EstimateCell(props: { estimate: Estimate; href: string; none: boolean }) {
  const words = estimateWords(props.estimate);
  if (words.figure === null) {
    return (
      <a class="m dim" href={props.href}>
        <div class="mh">Estimate for completion</div>
        <div class="mv">{props.none ? NONE : words.words}</div>
      </a>
    );
  }
  return (
    <a class="m" href={props.href}>
      <div class="mh">Estimate for completion</div>
      <div class="mv">
        {words.figure}
        {words.approx && <Tilde />}
      </div>
      <div class="mw">{words.words}</div>
    </a>
  );
}

/**
 * The banner: the Product in view and its measures, in the same places on every page below the glance.
 * Nothing stands under it. Each cell opens a tab of the Product: the Product itself, Velocity, Pace, Estimate, Needs you. Its last cell, Needs you, holds three links: the count and its words (to the list), what
 * Provost made of the Product while that is his to confirm (to that page), and the one short mark that says where
 * the work is stopped or the record takes no change (to where it is fixed). Where the record is stored up to is
 * said, quietly, at the foot of the Menu; what "~" means is on the "~" itself.
 */
export function Banner(props: { banner: BannerData; zone: string }) {
  const b = props.banner;
  // Each cell opens a tab of the Product (item 273): the banner is no second way around, and the zoom goes to the Product.
  const measure = (tab: string) => productTab(b.product.href, tab);
  const needs = measure("needs");
  // What Provost made of a Product from a spec, or brought in, waits for him: said here, though it is no ask.
  const toConfirm = b.needs.to_vet ?? null;
  const asks = needWords(b.needs.open, b.needs.holding);
  return (
    <div id="banner">
      <div class="strip">
        <a class="subj" href={b.product.href}>
          <div class="mh">Product</div>
          <div class="name" title={b.product.name}>
            <span class="nm">{b.product.name}</span>
            {!b.of_line.main && (
              <span class="tag q of-line" title={"These are the figures of " + lineName(b.of_line) + " of " + b.product.name + "."}>
                {b.of_line.letter !== null ? lineName(b.of_line) : "earlier"}
              </span>
            )}
          </div>
        </a>
        <VelocityCell velocity={b.velocity} href={measure("velocity")} why={b.approx_why} />
        <PaceCell pace={b.pace} href={measure("pace")} />
        {/* One rule for a variation with no loop of its own: where its Velocity and Pace say "no figures yet", its estimate says the same. */}
        <EstimateCell estimate={b.estimate} href={measure("estimate")} none={b.no_figures_yet ?? (!b.of_line.main && b.velocity.value === null && b.pace.last === null)} />
        <div class={b.needs.holding > 0 ? "m need" : "m need calm"}>
          <div class="mh">
            <a class="nl" href={needs} title="Open the list of what needs you">
              Needs you<span class="ch"> &rsaquo;</span>
            </a>
            <Mark banner={b} zone={props.zone} />
          </div>
          <a class="mv" href={needs} title="Open the list of what needs you" aria-label={b.needs.open + " need you"}>
            {b.needs.open}
          </a>
          {/* The cell is narrow and cuts what does not fit: "1 to confirm" stands first, so it is never the part cut off. */}
          <div class="mw">
            {toConfirm !== null && (
              <>
                <a class="toconfirm" href={toConfirm} title={"Confirm what Provost made of " + b.product.name}>
                  1 to confirm
                </a>
                {b.needs.open > 0 && <span class="sep"> &middot; </span>}
              </>
            )}
            {(toConfirm === null || b.needs.open > 0) && (
              <a class="asks" href={needs} title={asks}>
                {asks}
              </a>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
