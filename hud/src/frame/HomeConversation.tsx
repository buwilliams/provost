import { useContext, useState } from "preact/hooks";
import type { AgentProfile, Made } from "../api";
import { change } from "../api";
import { importReviewHref } from "../router";
import { DetailRow } from "./DetailRow";
import { InDetailsRail } from "./detailContext";
import { Creations } from "./Drafts";
import { HomeRuns, RunStatus, type HomeRun } from "./HomeRuns";

export type Scope = "products" | "profiles";
export type Profile = Pick<AgentProfile, "name" | "command"> & { id?: string };
type Creation = { words: string; bring: boolean };
export type Answer = { message: string; profile?: Profile; creation?: Creation; created_product?: Made["product"] };
type Turn = Omit<Answer, "profile"> & { local: string; text: string; file?: string; profile?: boolean };

/** Older kernels accept only synchronous requests and the recent exchanges from this tab. */
export function useLegacyConversation(scope: Scope | null) {
  const drafts = useContext(Creations);
  const [history, setHistory] = useState<Record<Scope, Turn[]>>({ profiles: [], products: [] });
  const [pending, setPending] = useState<{ scope: Scope; text: string } | null>(null);
  const turns = scope ? history[scope] : [];
  async function send(text: string, profile: Profile | null, file: { name: string; text: string } | null) {
    if (!scope) return;
    setPending({ scope, text });
    try {
      const answer = await change<Answer>("say", {
        text,
        home: { scope, profile: profile ?? undefined, history: turns.slice(-10).map(({ text, message }) => ({ text, message })) },
        file_name: file?.name, file_text: file?.text,
      });
      const local = crypto.randomUUID();
      if (scope === "products" && answer.creation?.bring) drafts?.legacyImports.set(local, answer.creation.words);
      const turn: Turn = { ...answer, local, text, file: file?.name, profile: !!answer.profile };
      setHistory((old) => ({ ...old, [scope]: [...old[scope], turn] }));
      return answer.profile;
    } finally {
      setPending(null);
    }
  }
  return { send, turns, pending: pending?.scope === scope ? pending.text : null };
}

export function ProductAction({ turn }: { turn: Turn | HomeRun }) {
  const rail = useContext(InDetailsRail);
  const actions = useContext(HomeRuns)?.creations;
  if ("run" in turn && (turn.state !== "answered" || turn.scope !== "products")) return null;
  const id = "run" in turn ? turn.run : turn.local;
  const result = actions?.results[id];
  const product = turn.created_product ?? result?.product;
  const creation = turn.creation;
  if (!product && !creation) return null;
  if (rail && (product || creation?.bring)) return <div class="detailGroup">
    {product ? <DetailRow label="Open Product" note={product.name} href={product.href} />
      : <DetailRow label="Review import" href={importReviewHref(id)} />}
  </div>;
  return <div class={rail ? "detailActions" : "chatProduct"}>
    {product ? <a class="btn sm" href={product.href} title={product.name}>Open Product</a>
      : creation!.bring ? <a class="btn sm" href={importReviewHref(id)}>Review import</a>
      : <button class="btn sm" type="button" disabled={result?.busy} onClick={() => void actions?.createPaused(id, creation!.words)}>
        {result?.busy ? "Creating…" : "Create paused"}
      </button>}
    {result?.error && !product && <p role="alert" class="err">{result.error}</p>}
  </div>;
}

export function HomeConversation({ scope, turns, pending, reviewProfile }: {
  scope: Scope; turns: (Turn | HomeRun)[]; pending: string | null;
  reviewProfile?: (profile?: Profile, selection?: Profile) => void;
}) {
  return (
    <>
      {!turns.length && !pending && (
        <p class="hint">{scope === "profiles"
          ? "Ask about agents or describe a profile. You review the command before saving."
          : "Ask about your Products, plan a new one or bring in an existing one."}</p>
      )}
      {turns.map((turn, index) => (
        <>
          <div class="me">
            <div class="meta">You</div>
            <div class="you">{turn.text}</div>
            {turn.file && <div class="meta file">{turn.file}</div>}
          </div>
          <div class="pv">
            <div class="meta">
              <b>Provost</b>
              {"run" in turn && <> · <span role="status"><RunStatus turn={turn} /></span></>}
            </div>
            {(turn.message || turn.created_product || turn.creation) && <div class={"run" in turn && turn.state === "failed" ? "pvb wait failed" : "pvb"}>
              {turn.message && <div class="said">{turn.message}</div>}
              {scope === "products" && <ProductAction turn={turn} />}
              {turn.profile && reviewProfile && ("run" in turn || index === turns.length - 1) && (
                <button type="button" class="btn sm" onClick={() => {
                  if ("run" in turn && turn.profile) {
                    const id = turn.selection ? turn.selection.id : turn.profile.id;
                    reviewProfile({ ...turn.profile, id: id ?? undefined }, turn.selection);
                  } else reviewProfile();
                }}>Review draft</button>
              )}
            </div>}
          </div>
        </>
      ))}
      {pending && <>
        <div class="me"><div class="meta">You</div><div class="you">{pending}</div></div>
        <div class="pv"><div class="pvb wait" role="status">Provost is reading it</div></div>
      </>}
    </>
  );
}
