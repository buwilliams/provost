// From outside: what only he has. A reviewer's words, the bill, a date. He gives it here (or says it in You and
// Provost from any page); each thing is listed with his words, where Provost placed it and what it became.

import { useState } from "preact/hooks";
import { change, read } from "../api";
import type { Conversation, Cost, ReplyRow, SayBody, SayRow, ThingLink } from "../api";
import type { NavDef, PageDef, PageProps } from "../frame/page";
import { lineOf } from "../frame/page";
import { money, stampOf } from "../format";
import { Approx } from "../parts/Approx";
import { Section } from "../parts/Section";
import { didField, didVerb } from "../parts/says";
import { Tell } from "../parts/tell";
import "./needs.css";
import "./sections-c.css";

/** The route's name: what its Sections are remembered by. */
const PAGE = "outside";

interface Outside {
  talk: Conversation;
  cost: Cost;
}

const MOST = 100;

function Thing(props: { thing: ThingLink }) {
  const thing = props.thing;
  return (
    <>
      <a href={thing.href}>{thing.kind === "product" ? thing.name : thing.id}</a>
      {thing.kind !== "product" && thing.name !== "" && " " + thing.name}
    </>
  );
}

/** Where his words stand while no reply has come: read, being read, or failed. */
function waitingWords(say: SayRow): string {
  if (say.turn.state === "failed") return "Provost's turn failed before it placed this. Say it again, to the Provost Agent.";
  if (say.turn.state === "waiting" || say.turn.state === "working") return "Provost is reading it.";
  return "Kept as you gave it. Nothing has been made of it yet.";
}

function Became(props: { reply: ReplyRow }) {
  const reply = props.reply;
  return (
    <>
      {reply.will !== null && reply.will + " "}
      {reply.text}
      {reply.did.length > 0 && (
        <ul class="did">
          {reply.did.map((row, i) => (
            <li key={row.change + "/" + i}>
              {didVerb(row)}
              {row.thing !== null && (
                <>
                  {" "}
                  <Thing thing={row.thing} />
                </>
              )}
              {didField(row) !== null && " · " + didField(row)}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function Given(props: { say: SayRow; zone: string; product: string }) {
  const say = props.say;
  const reply = say.replies[say.replies.length - 1] ?? null;
  const back = say.taken_back_ms !== null;
  return (
    <div class="card from">
      <div class="fh">
        <b>From outside</b>
        <span>
          you, {stampOf(say.said_ms, props.zone)} &middot; {say.id}
        </span>
      </div>
      <p class={back ? "quote back" : "quote"}>{say.text}</p>
      <dl class="form">
        <dt>Placed at</dt>
        <dd class="placed">{reply !== null && reply.placed !== null ? <Thing thing={reply.placed} /> : reply !== null ? "Nowhere below " + say.level.name + ": kept with it." : waitingWords(say)}</dd>
        {reply !== null && (
          <>
            <dt>It became</dt>
            <dd class="became">
              <Became reply={reply} />
            </dd>
          </>
        )}
        {back && say.taken_back_ms !== null && (
          <>
            <dt>Taken back</dt>
            <dd>By you, {stampOf(say.taken_back_ms, props.zone)}.</dd>
          </>
        )}
        {!back && reply !== null && reply.did.length > 0 && (
          <>
            <dt>To confirm</dt>
            <dd>
              <a href={"/p/" + encodeURIComponent(props.product) + "/changed"}>In what changed</a>
            </dd>
          </>
        )}
      </dl>
    </div>
  );
}

/** The bill: his last cost figure, what has been estimated since, and the way to give a new one. */
function Bill(props: { cost: Cost; zone: string; href: string; why?: string | null }) {
  const last = props.cost.figures[0] ?? null;
  const spent = props.cost.spent;
  return (
    <div class="card bill">
      {last === null ? (
        <p class="sub2">You have given no cost figure yet. Until you do, Spent holds only what is estimated.</p>
      ) : (
        <p class="sub2">
          <b>{money(last.total_cents)}</b>, as of {stampOf(last.as_of_ms, props.zone)}, in {last.parts.length === 1 ? "one part" : last.parts.length + " parts"}.
        </p>
      )}
      <dl class="form">
        <dt>Placed at</dt>
        <dd>The Product: cost used, a term of Velocity.</dd>
        <dt>Since then</dt>
        <dd>
          Model use {money(spent.estimated_since_cents)}
          <Approx /> and hosting {money(spent.hosting_since_cents)}
          <Approx />, estimated with no figure, so {money(spent.total_cents)}
          {spent.approx && <Approx why={props.why} />} in all.
        </dd>
        <dt>To give</dt>
        <dd>
          <a class="go" href={props.href}>
            A new cost figure
          </a>
        </dd>
      </dl>
    </div>
  );
}

function View(props: PageProps<Outside>) {
  const { talk, cost } = props.data;
  const frame = talk.frame;
  const product = frame.banner?.product ?? null;
  const [words, setWords] = useState("");
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [kept, setKept] = useState<string | null>(null);

  async function give(event: Event): Promise<void> {
    event.preventDefault();
    if (busy || product === null || words.trim() === "") return;
    setBusy(true);
    setRefusal(null);
    setKept(null);
    try {
      const body: SayBody = { product: product.id, text: words, about: product.id, at: product.id, outside: true };
      const line = lineOf(props.route);
      if (line !== null) body.line = line;
      const said = await change<{ id: string }>("say", body);
      setWords("");
      setKept(said.id);
      props.again();
    } catch (error) {
      // His words stay in the box: nothing he pasted is lost to a refusal.
      setRefusal(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  }

  const newest = [...talk.says].reverse();
  const last = cost.figures[0] ?? null;
  return (
    <div class="outside">
      {product !== null && (
        <Section page={PAGE} name="give" title="Give something from outside" fact="a reviewer's words, the bill, a date" first>
          <form class="drop out" onSubmit={give}>
            <span>Paste it here, or say it to the Provost Agent from any page. Provost works out what it is, places it, and says where it went.</span>
            <textarea class="ta" rows={4} aria-label="What came from outside" placeholder="A reviewer's words, a date you were given, anything only you have" value={words} onInput={(e) => setWords(e.currentTarget.value)} />
            <button class="btn p sm" type="submit" disabled={busy || words.trim() === ""}>
              {busy ? "Giving…" : "Give it to Provost"}
            </button>
            {kept !== null && <span class="kept">Kept word for word as {kept}. Provost's reply follows here and in the Provost Agent.</span>}
            {refusal !== null && (
              <p class="err" role="alert">
                Provost did not take it: {refusal}
              </p>
            )}
          </form>
        </Section>
      )}
      <Section page={PAGE} name="gave" title="What you gave" fact={newest.length === 0 ? "nothing yet" : newest.length + (talk.more ? ", the newest" : "")} first={product === null}>
        {newest.length === 0 && <p class="fine">Nothing from outside has been given for {product?.name ?? "this Product"} yet.</p>}
        <div class="cg">
          {newest.map((say) => (
            <Given key={say.id} say={say} zone={frame.zone} product={product?.id ?? ""} />
          ))}
        </div>
        {talk.more && (
          <p class="fine">
            Only the newest {MOST} are listed here; the rest are in the conversation, in the <Tell />.
          </p>
        )}
      </Section>
      {product !== null && (
        <Section page={PAGE} name="bill" title="The bill" fact={last === null ? "no cost figure yet" : "you, " + stampOf(last.given_ms, frame.zone)}>
          <Bill cost={cost} zone={frame.zone} href={product.href + "/cost"} why={frame.banner?.approx_why} />
        </Section>
      )}
    </div>
  );
}

/** The bar names the page: one view, so one tab. */
const nav = (): NavDef => ({ tabs: [{ key: "outside", label: "From outside" }] });

export const page: PageDef<Outside> = {
  read: async (route) => {
    const [talk, cost] = await Promise.all([
      read<Conversation>("conversation", { product: route.product, outside: "true", line: lineOf(route), limit: MOST }),
      read<Cost>("cost", { product: route.product }),
    ]);
    return { talk, cost };
  },
  frame: (data) => data.talk.frame,
  nav,
  View,
};
