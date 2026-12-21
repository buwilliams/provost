import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { useContext, useState } from "preact/hooks";
import { ApiError, change, read } from "../api";
import type { Leaving } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { money, stampOf } from "../format";
import { pageUnder, productTab, withLine } from "../router";
import { Boxes, asCents, asNumber, dollars, refusalOf } from "../parts/boxes";
import type { Refused } from "../parts/boxes";
import "./figures.css";
import { Section } from "../parts/Section";
import "./away.css";
import "./sections-c.css";
import "./settingsPages.css";

const PAGE = "limits";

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
    if (busy || props.disabled) return;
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
        if (any && !props.disabled) void send({ product: props.product, cents: value });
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
            disabled={props.disabled || busy}
            onInput={(e) => setTyped(e.currentTarget.value)}
          />
          <i>while I am away</i>
        </label>
        <button class="btn sm set" type="submit" disabled={busy || !any || props.disabled}>
          {props.stretch === null ? "Set limit" : "Reset limit"}
        </button>
        {props.stretch !== null && (
          <button class="btn sm lift" type="button" disabled={busy || props.disabled} onClick={() => void send({ product: props.product, lift: true })}>
            Remove limit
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
  const rail = useContext(InDetailsRail);
  const { frame, limits } = props.data;
  const product = frame.banner?.product ?? null;
  const readOnly = props.data.record.read_only;
  if (!product) return <p class="fine">There is no Product in view.</p>;
  const stretch = limits.stretch;
  const base = withLine(product.href, { v: props.route.line ?? undefined });
  const cost = pageUnder(base, "cost");
  return (
    <div class="limitsPage">
      <div class="overviewHead">
        <h1>{readOnly ? "Run limits" : "Edit limits"}</h1>
        {!rail && <div class="tools">
          <a class="btn sm" href={productTab(cost, "budgets")}>Budget balances</a>
          <a class="btn sm" href={productTab(cost, "comes")}>Back to Cost and limits</a>
        </div>}
      </div>
      <Section page={PAGE} name="stretch" title="Unattended spending" fact={readOnly ? "read only" : stretch === null ? "no limit set" : money(stretch.cents) + " \u00b7 " + (stretch.room_cents > 0 ? money(stretch.room_cents) + " left" : "nothing left")} loud={readOnly || (stretch !== null && stretch.room_cents <= 0)}>
        <div class="card lmt">
          {readOnly && (
            <p class="err" role="status">
              This Product's record can only be read now, so no limit can be changed here.
            </p>
          )}
          <p class="fine first">This limit covers all agents from the moment you set it. Work pauses at the limit until you raise or remove it.</p>
          <Stretch product={product.id} stretch={limits.stretch} zone={frame.zone} again={props.again} disabled={readOnly} />
        </div>
      </Section>
      <Section page={PAGE} name="each" title="Stalled sessions" fact={"silent " + limits.run.stall_minutes + " min before stalled"}>
        <div class="card lmt">
          <p class="fine first">
            Provost marks a session stalled after this much silence. If it stays silent, Provost stops it and starts a new session.
          </p>
          <Boxes
            command="limit"
            base={{ product: product.id }}
            button="Save"
            again={props.again}
            disabled={readOnly}
            boxes={[{ field: "stall_minutes", label: "Silent before stalled", was: String(limits.run.stall_minutes), unit: "min", read: asNumber }]}
          />
        </div>
      </Section>
      {(!rail || limits.starts_per_minute > 0) && <Section page={PAGE} name="fixed" title="Fixed limits">
        <div class="card lmt">
          <p class="fixed">
            {limits.starts_per_minute > 0 && (
              <>
                At most <b>{limits.starts_per_minute}</b> {limits.starts_per_minute === 1 ? "run starts" : "runs start"} a minute.{" "}
              </>
            )}
            {!rail && <a class="btn sm" href="/machines">Machine limits</a>}
          </p>
        </div>
      </Section>}
      {rail && <nav class="detailGroup" aria-label="Related limits">
        <DetailRow label="Machine limits" href="/machines" />
        <DetailRow label="Budget balances" href={productTab(cost, "budgets")} />
        <DetailRow label="Cost and limits" href={productTab(cost, "comes")} />
      </nav>}
    </div>
  );
}

export const page: PageDef<Leaving> = {
  read: (route) => read<Leaving>("leaving", { product: route.product, line: route.line }),
  frame: (data) => data.frame,
  View,
};
