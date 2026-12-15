import { useState } from "preact/hooks";
import type { AgentProfile } from "../api";
import { change } from "../api";
import { RunStatus, type HomeRun } from "./HomeRuns";

export type Scope = "products" | "profiles";
export type Profile = Pick<AgentProfile, "name" | "command"> & { id?: string };
type Creation = { words: string; bring: boolean };
export type Answer = { message: string; profile?: Profile; creation?: Creation };
type Turn = { text: string; message: string; file?: string; creation?: Creation; profile?: boolean };

/** Older kernels accept only synchronous requests and the recent exchanges from this tab. */
export function useLegacyConversation(scope: Scope | null) {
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
      const turn: Turn = { text, message: answer.message, file: file?.name, creation: answer.creation, profile: !!answer.profile };
      setHistory((old) => ({ ...old, [scope]: [...old[scope], turn] }));
      return answer.profile;
    } finally {
      setPending(null);
    }
  }
  return { send, turns, pending: pending?.scope === scope ? pending.text : null };
}

export function HomeConversation({ scope, turns, pending, review, reviewProfile }: {
  scope: Scope; turns: (Turn | HomeRun)[]; pending: string | null;
  review: (creation: Creation) => void; reviewProfile?: (profile?: Profile, selection?: Profile) => void;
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
            {turn.message && <div class={"run" in turn && turn.state === "failed" ? "pvb wait failed" : "pvb"}>
              <div class="said">{turn.message}</div>
              {scope === "products" && turn.creation && (
                <button type="button" class="btn sm" disabled={!!pending} onClick={() => review(turn.creation!)}>
                  {turn.creation.bring ? "Review import" : "Review new Product"}
                </button>
              )}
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
