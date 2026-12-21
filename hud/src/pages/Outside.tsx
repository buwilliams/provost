// Keep the original submission with the agent's reply and its place in the Product.

import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { useContext, useState } from "preact/hooks";
import { change, read } from "../api";
import type { Conversation, ReplyRow, SayBody, SayRow, ThingLink } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { lineOf } from "../frame/page";
import { stampOf } from "../format";
import { usePagination } from "../parts/Collection";
import { withLine, pageUnder } from "../router";
import { Section } from "../parts/Section";
import { didField, didVerb } from "../parts/says";
import { oneLine } from "../parts/question";
import { Tell } from "../parts/tell";
import "./needs.css";
import "./sections-c.css";
import "./settingsPages.css";

const PAGE = "outside";

interface Outside {
  talk: Conversation;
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

function Given(props: { say: SayRow; zone: string; base: string }) {
  const say = props.say;
  const reply = say.replies[say.replies.length - 1] ?? null;
  const back = say.taken_back_ms !== null;
  const rail = useContext(InDetailsRail);
  if (rail) return <article>
    <h1>From outside</h1>
    <p class="fine">{say.id} · {stampOf(say.said_ms, props.zone)}</p>
    <p class={back ? "quote back" : "quote"}>{say.text}</p>
    {say.taken_back_ms !== null && <p class="fine">Taken back {stampOf(say.taken_back_ms, props.zone)}</p>}
    <h2>Agent reply</h2>
    <p class="quote">{reply ? [reply.will, reply.text].filter(Boolean).join(" ") : waitingWords(say)}</p>
    {reply?.placed && <div class="detailGroup">
      <DetailRow label={reply.placed.name || reply.placed.id} note={"Placed at " + reply.placed.id} href={reply.placed.href} />
    </div>}
    {reply && !reply.placed && <p class="fine">Kept with {say.level.name}.</p>}
    {reply && reply.did.length > 0 && <div class="detailGroup">
      {reply.did.map((row, i) => {
        const text = [didVerb(row), didField(row)].filter(Boolean).join(" · ");
        return row.thing
          ? <DetailRow key={i} label={row.thing.name || row.thing.id} note={text} href={row.thing.href} />
          : <p key={i} class="detailNote">{text}</p>;
      })}
      {!back && <DetailRow label="Change details" href={pageUnder(props.base, "changed")} />}
    </div>}
  </article>;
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
            <dt>Activity</dt>
            <dd>
              <a href={pageUnder(props.base, "changed")}>Change details</a>
            </dd>
          </>
        )}
      </dl>
    </div>
  );
}

function View(props: PageProps<Outside>) {
  const rail = useContext(InDetailsRail);
  const { talk } = props.data;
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
  const { visible, pager } = usePagination(newest);
  const base = withLine(product?.href ?? "/p/" + encodeURIComponent(props.route.product ?? ""), { v: props.route.line ?? undefined });
  const selected = new URLSearchParams(props.route.address.split("?")[1]).get("say");
  const say = selected && newest.find(row => row.id === selected);
  if (rail && say) return <div class="outside"><Given say={say} zone={frame.zone} base={base} /></div>;
  if (rail && selected !== "new") return <div class="outside">
    <h1>From outside</h1>
    {selected && <p role="status">This submission is no longer in the latest {MOST}.</p>}
    <nav class="detailGroup" aria-label="From outside">
      {product && <DetailRow label="New input" icon="add" href={pageUnder(base, "outside?say=new")} />}
      <DetailRow label={frame.banner?.record.read_only ? "Bills" : "Record a bill"} href={pageUnder(base, "cost")} />
      <DetailRow label="Activity" href={pageUnder(base, "history")} />
    </nav>
    <h2>Previous submissions</h2>
    {newest.length === 0 && <p class="fine">No submissions yet.</p>}
    <nav class="detailGroup" aria-label="Previous submissions">
      {visible.map(row => <DetailRow key={row.id} label={oneLine(row.text, 100) || row.id}
        note={[row.id, stampOf(row.said_ms, frame.zone), row.taken_back_ms !== null && "Taken back"].filter(Boolean).join(" · ")}
        href={pageUnder(base, "outside?say=" + encodeURIComponent(row.id))} />)}
    </nav>
    {pager}
    {talk.more && <p class="fine">Earlier submissions are in the conversation with the <Tell />.</p>}
  </div>;
  return (
    <div class="outside">
      <div class="overviewHead">
        <h1>From outside</h1>
        {!rail && <div class="tools">
          <a class="btn sm" href={pageUnder(base, "cost")}>{frame.banner?.record.read_only ? "Bills" : "Record a bill"}</a>
          <a class="btn sm" href={pageUnder(base, "history")}>Back to Activity</a>
        </div>}
      </div>
      {product !== null && (
        <Section page={PAGE} name="give" title="New input">
          <form class={rail ? "out" : "drop out"} onSubmit={give}>
            <span class={rail ? "fine" : undefined}>Paste feedback, a date or other information. The Provost Agent will tell you where it belongs.</span>
            <textarea class="ta" rows={4} aria-label="What came from outside" placeholder="A reviewer's words, a date you were given, anything only you have" value={words} onInput={(e) => setWords(e.currentTarget.value)} />
            <div class={rail ? "detailActions" : undefined}>
              <button class="btn p sm" type="submit" disabled={busy || words.trim() === ""}>
                {busy ? "Giving…" : "Give it to Provost"}
              </button>
            </div>
            {kept !== null && <span class="kept">Kept word for word as {kept}. Provost's reply follows here and in the Provost Agent.</span>}
            {refusal !== null && (
              <p class="err" role="alert">
                Provost did not take it: {refusal}
              </p>
            )}
          </form>
        </Section>
      )}
      {rail && kept && <div class="detailGroup">
        <DetailRow label="View submission" value={kept} href={pageUnder(base, "outside?say=" + encodeURIComponent(kept))} />
      </div>}
      {!rail && <Section page={PAGE} name="gave" title="Previous submissions" fact={newest.length === 0 ? "nothing yet" : newest.length + (talk.more ? ", the newest" : "")}>
        {newest.length === 0 && <p class="fine">Nothing from outside has been given for {product?.name ?? "this Product"} yet.</p>}
        <div class="cg">
          {visible.map((say) => (
            <Given key={say.id} say={say} zone={frame.zone} base={base} />
          ))}
        </div>
        {pager}
        {talk.more && (
          <p class="fine">
            Only the newest {MOST} are listed here; the rest are in the conversation, in the <Tell />.
          </p>
        )}
      </Section>}
    </div>
  );
}

export const page: PageDef<Outside> = {
  read: async (route) => ({
    talk: await read<Conversation>("conversation", { product: route.product, outside: "true", line: lineOf(route), limit: MOST }),
  }),
  frame: (data) => data.talk.frame,
  View,
};
