// The limits of a Product's unattended work: his limit for a stretch away, each run's caps, the budgets (the
// Product's own and each Release's: read here, set on the Product's page), and the figures that are fixed. Every
// figure is the kernel's, from `leaving`; the Product's own budget is the banner's.

import { useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { Leaving } from "../api";
import type { NavDef, PageDef, PageProps } from "../frame/page";
import { money, stampOf } from "../format";
import { budgetHref } from "../parts/Budget";
import { Boxes, asCents, asNumber, dollars, refusalOf } from "../parts/boxes";
import type { Refused } from "../parts/boxes";
import "./figures.css";
import { Section } from "../parts/Section";
import "./away.css";
import "./sections-c.css";

/** The route's name: what its Sections are remembered by. */
const PAGE = "limits";
import { pageUnder } from "../router";

type StretchLimit = Leaving["limits"]["stretch"];

/** What his limit for a stretch away is now, in words. */
export function stretchWords(stretch: StretchLimit, zone: string): string {
  if (stretch === null) return "You have set no limit for a stretch away.";
  return (
    "Your limit is " +
    money(stretch.cents) +
    ", set " +
    stampOf(stretch.set_ms, zone) +
    ". " +
    money(stretch.spent_since_cents) +
    " is spent since; " +
    (stretch.room_cents > 0 ? money(stretch.room_cents) + " is left." : "nothing is left, and nothing new starts.")
  );
}

/**
 * His limit for a stretch away: one box in dollars to set it, and one press to lift it.
 * The box refuses nothing itself; the kernel's refusal is shown at it.
 */
export function Stretch(props: { product: string; stretch: StretchLimit; zone: string; again: () => void; disabled?: boolean }) {
  const [typed, setTyped] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<Refused | null>(null);
  const was = props.stretch !== null ? dollars(props.stretch.cents) : "";
  const value = typed !== null && typed.trim() !== "" ? asCents(typed) : null;
  // Setting the same figure again is still his word: a stretch begins when he sets it.
  const any = value !== null;

  async function send(body: object): Promise<void> {
    if (busy) return;
    setBusy(true);
    setRefused(null);
    try {
      await change<object>("limit", body);
      setTyped(null);
      props.again();
    } catch (error) {
      if (error instanceof ApiError && error.code === "not_signed_in") return;
      setRefused(refusalOf(error));
    } finally {
      setBusy(false);
    }
  }

  const bad = refused !== null && (refused.field === "cents" || refused.field === "lift");
  return (
    <form
      class="boxes stretch"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        if (any) void send({ product: props.product, cents: value });
      }}
    >
      <p class="now">{stretchWords(props.stretch, props.zone)}</p>
      <div class="row">
        <label>
          <span>Spend at most</span>$
          <input
            class={"in" + (bad ? " bad" : "")}
            type="text"
            inputMode="decimal"
            name="cents"
            aria-label="The limit for a stretch away, in dollars"
            aria-invalid={bad}
            placeholder="20.00"
            value={typed ?? was}
            disabled={props.disabled}
            onInput={(e) => setTyped(e.currentTarget.value)}
          />
          <i>while I am away</i>
        </label>
        <button class="btn sm set" type="submit" disabled={busy || !any || props.disabled}>
          {props.stretch === null ? "Set it" : "Set it again"}
        </button>
        {props.stretch !== null && (
          <button class="btn sm lift" type="button" disabled={busy || props.disabled} onClick={() => void send({ product: props.product, lift: true })}>
            Lift it
          </button>
        )}
      </div>
      {refused !== null && (
        <p class="err" role="alert">
          {refused.words}
        </p>
      )}
    </form>
  );
}

function View(props: PageProps<Leaving>) {
  const { frame, limits } = props.data;
  const product = frame.banner?.product ?? null;
  const readOnly = props.data.record.read_only;
  // The Product's own budget, above its Releases'. Only one budget is the nearest.
  const own = frame.banner?.product_cap ?? null;
  const ownNearest = own !== null && own.nearest;
  if (product === null) return <p class="fine">There is no Product in view.</p>;
  const stretch = limits.stretch;
  const budgets = limits.caps.length + (own !== null ? 1 : 0);
  // The nearest budget in a few words, and whether it is reached: the Product's own where the kernel says so.
  const near = ownNearest ? own : (limits.caps.find((cap) => cap.nearest) ?? null);
  const nearest = near === null ? null : near.room_cents < 0 ? "over by " + money(-near.room_cents) : money(near.room_cents) + " left";
  const over = near !== null && near.room_cents <= 0;
  return (
    <>
      <Section page={PAGE} name="stretch" title="A stretch away" fact={readOnly ? "read only" : stretch === null ? "no limit set" : money(stretch.cents) + " \u00b7 " + (stretch.room_cents > 0 ? money(stretch.room_cents) + " left" : "nothing left")} loud={readOnly || (stretch !== null && stretch.room_cents <= 0)} first>
        <div class="card lmt">
        {readOnly && (
          <p class="err" role="status">
            This Product's record can only be read now, so no limit can be changed here.
          </p>
        )}
        <p class="fine first">What all the agents together may spend from the moment you set it, counted from what the work really cost. When it is reached the work stops where it is, and goes on when you raise or lift it.</p>
        <Stretch product={product.id} stretch={limits.stretch} zone={frame.zone} again={props.again} disabled={readOnly} />
        </div>
      </Section>
      <Section page={PAGE} name="each" title="Each session and agent" fact={"silent " + limits.run.stall_minutes + " min before stalled"}>
        <div class="card lmt">
        <p class="fine first">
          No session or agent is given a sum or a time of its own: money and time are watched at the Product and the Release, below. One that says nothing for the minutes of silence is called stalled; if it stays silent it is stopped, and Provost starts the next session itself.
        </p>
        <Boxes
          command="limit"
          base={{ product: product.id }}
          button="Change it"
          again={props.again}
          disabled={readOnly}
          boxes={[{ field: "stall_minutes", label: "Silent before stalled", was: String(limits.run.stall_minutes), unit: "min", read: asNumber }]}
        />
        </div>
      </Section>
      <Section page={PAGE} name="budgets" title="The budgets" fact={budgets === 0 ? "none set" : nearest !== null ? budgets + " \u00b7 nearest: " + nearest : String(budgets)} loud={over}>
        <div class="card lmt">
        {own === null && limits.caps.length === 0 ? (
          <p class="fine nocap">
            No budget is set. Give {product.name} one of its own, or a Release one, on <a href={budgetHref(product.href)}>the Product's page</a>, under "Budget".
          </p>
        ) : (
          <>
            <table class="bill caps num">
              <tbody>
                {own !== null && (
                  <tr class={own.nearest ? "own near" : "own"}>
                    <td>
                      <a href={budgetHref(product.href)}>{product.name}, its own</a>
                      {own.nearest && <span class="tag">nearest</span>}
                    </td>
                    <td class="n">budget {money(own.cap_cents)}</td>
                    <td class="n">{own.room_cents < 0 ? "over by " + money(-own.room_cents) : money(own.room_cents) + " left"}</td>
                  </tr>
                )}
                {limits.caps.map((cap) => (
                  <tr key={cap.release} class={cap.nearest && !ownNearest ? "near" : undefined}>
                    <td>
                      <a href={pageUnder(product.href, "r/" + encodeURIComponent(cap.release))}>
                        {cap.release} {cap.name}
                      </a>
                      {cap.nearest && !ownNearest && <span class="tag">nearest</span>}
                    </td>
                    <td class="n">budget {money(cap.cap_cents)}</td>
                    <td class="n">{cap.room_cents < 0 ? "over by " + money(-cap.room_cents) : money(cap.room_cents) + " left"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p class="fine">
              A budget is changed on <a href={budgetHref(product.href)}>the Product's page</a>, under "Budget"{own === null ? "; " + product.name + " has none of its own, and can be given one there" : ""}. When what the work has really cost reaches the nearest budget, or a Release reaches its due date, the work stops where it is until you raise or move it.
            </p>
          </>
        )}
        </div>
      </Section>
      <Section page={PAGE} name="fixed" title="Fixed" fact={"sessions closed after " + limits.terminal_idle_minutes + " idle min"}>
        <div class="card lmt">
        <p class="fixed">
          {limits.starts_per_minute > 0 && (
            <>
              At most <b>{limits.starts_per_minute}</b> {limits.starts_per_minute === 1 ? "run starts" : "runs start"} a minute.{" "}
            </>
          )}
          An open {frame.agent?.shown ?? "coding agent"} session of yours is closed after <b>{limits.terminal_idle_minutes}</b> idle
          minutes. How many runs work at once, and the memory and disk a machine keeps free, are set by machine, at{" "}
          <a href="/machines">Machines</a>.
        </p>
        </div>
      </Section>
    </>
  );
}

/** The bar names the page: one view, so one tab. */
const nav = (): NavDef => ({ tabs: [{ key: "limits", label: "Limits" }] });

export const page: PageDef<Leaving> = {
  read: (route) => read<Leaving>("leaving", { product: route.product }),
  frame: (data) => data.frame,
  nav,
  View,
};
