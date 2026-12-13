import { useContext, useState } from "preact/hooks";
import { change, read } from "../api";
import type { AgentProfile, AgentProfiles } from "../api";
import { Creations, ProfileEditor } from "../frame/Drafts";
import type { PageDef, PageProps } from "../frame/page";
import { productTab, withLine } from "../router";
import { usePagination } from "../parts/Collection";
import { Tell } from "../parts/tell";
import "./agents.css";

const blank: { id?: string; name: string; command: string } = { name: "", command: "" };

function View({ data, route, again }: PageProps<AgentProfiles>) {
  const product = new URLSearchParams(route.address.split("?")[1]).get("for");
  const back = product && productTab(withLine("/p/" + encodeURIComponent(product) + "/configure", { v: route.line }), "agent");
  const editor = useContext(ProfileEditor)!;
  const creations = useContext(Creations);
  const creation = creations?.main ?? creations?.panel;
  const { visible, pager } = usePagination(data.profiles);
  const [removing, setRemoving] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  const empty = data.profiles.length === 0;
  const draft = editor.draft ?? (empty ? blank : null);

  function open(profile: typeof blank | null) {
    setError("");
    setStatus("");
    setRemoving(null);
    editor.open(profile);
  }

  async function write(remove?: AgentProfile) {
    if (editor.busy) return;
    editor.setBusy(true);
    setError("");
    setStatus("");
    try {
      if (remove) {
        await change("agent/delete", { id: remove.id });
        setRemoving(null);
        setStatus(remove.name + " deleted.");
      } else if (draft) {
        const { profile } = await change<{ profile: AgentProfile }>("agent/save", { ...draft, name: draft.name.trim(), command: draft.command.trim() });
        editor.open(null);
        setStatus(profile.name + " saved.");
      }
      again();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      editor.setBusy(false);
    }
  }

  return (
    <div class="agentProfiles">
      <div class="overviewHead">
        <h1>Agent profiles</h1>
        <div class="tools">
          {back && <a class="btn sm" href={back}>Back to Product</a>}
          {!draft && <button class="btn" type="button" disabled={editor.busy} onClick={() => open(blank)}>+ Add profile</button>}
          <Tell class="btn">Ask Provost Agent</Tell>
        </div>
      </div>
      <p class="purpose">Choose a profile when you start a Product or change its agent in Settings. Editing a profile leaves existing Products unchanged.</p>
      {status && !editor.draft && <p class="profileNotice" role="status">{status}</p>}
      {draft && (
        <form class="profileForm" aria-label={draft.id ? "Edit profile" : "New profile"} onSubmit={(event) => { event.preventDefault(); void write(); }}>
          <h2>{draft.id ? "Edit profile" : empty ? "Create your first profile" : "New profile"}</h2>
          <div class="profileFields">
            <label>
              Name
              <input class="in" required autoComplete="off" value={draft.name} placeholder="Quick" disabled={editor.busy}
                onInput={(event) => editor.setDraft({ ...draft, name: event.currentTarget.value })} />
            </label>
            <label>
              Command
              <input class="in" required autoComplete="off" spellcheck={false} value={draft.command} placeholder="codex" disabled={editor.busy}
                onInput={(event) => editor.setDraft({ ...draft, command: event.currentTarget.value })} />
            </label>
          </div>
          <p class="fine">Use an installed command or path, such as <code>claude --model sonnet</code> or <code>agy</code>. Leave out passwords and API keys.</p>
          <div class="tools">
            <button class="btn" type="submit" disabled={editor.busy || !draft.name.trim() || !draft.command.trim()}>Save</button>
            {(!empty || editor.draft) && <button class="btn" type="button" disabled={editor.busy} onClick={() => open(null)}>Cancel</button>}
          </div>
        </form>
      )}
      {error && <p class="err" role="alert">{error}</p>}
      {!empty && (
        <ul class="profileList" aria-label="Agent profiles">
          {visible.map((profile) => (
            <li key={profile.id}>
              <div class="profileDetails">
                <b>{profile.name}</b>
                <code>{profile.command}</code>
              </div>
              {!draft && (
                <div class="tools">
                  {removing === profile.id ? (
                    <>
                      <span>Delete {profile.name}?</span>
                      <button class="btn" type="button" disabled={editor.busy} onClick={() => void write(profile)}>Yes, delete</button>
                      <button class="btn" type="button" disabled={editor.busy} onClick={() => open(null)}>Cancel</button>
                    </>
                  ) : (
                    <>
                      <button class="btn" type="button" aria-label={"Edit " + profile.name} disabled={editor.busy} onClick={() => open(profile)}>Edit</button>
                      <button class="btn" type="button" aria-label={"Delete " + profile.name} disabled={editor.busy} onClick={() => { open(null); setRemoving(profile.id); }}>Delete</button>
                    </>
                  )}
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
      {pager}
      {!back && creation && <a class="btn" href="/">Return to {creation.from === "bring" ? "Bring in a Product" : "New Product"}</a>}
    </div>
  );
}

export const page: PageDef<AgentProfiles> = {
  read: () => read<AgentProfiles>("agents"),
  frame: (data) => data.frame,
  View,
};
