import { useContext, useEffect, useState } from "preact/hooks";
import { change, read } from "../api";
import type { AgentProfile, AgentProfiles } from "../api";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { Creations, ProfileEditor } from "../frame/Drafts";
import type { PageDef, PageProps } from "../frame/page";
import { productTab, withLine } from "../router";
import { usePagination } from "../parts/Collection";
import { Tell } from "../parts/tell";
import "./agents.css";
import "./installation.css";

const blank: { id?: string; name: string; command: string } = { name: "", command: "" };

function View({ data, route, again }: PageProps<AgentProfiles>) {
  const rail = useContext(InDetailsRail);
  const query = new URLSearchParams(route.address.split("?")[1]);
  const product = query.get("for");
  const selected = rail ? data.profiles.find(profile => profile.id === query.get("profile")) : undefined;
  function profileHref(id: string) {
    const params = new URLSearchParams(query);
    params.set("profile", id);
    return "/agents?" + params;
  }
  const back = product && productTab(withLine("/p/" + encodeURIComponent(product) + "/configure", { v: route.line }), "agent");
  const editor = useContext(ProfileEditor)!;
  const creations = useContext(Creations);
  const creation = creations?.main;
  const { visible, pager } = usePagination(data.profiles);
  const [removing, setRemoving] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  const empty = data.profiles.length === 0;
  const current = data.default_agent;
  const draft = editor.draft ?? (empty ? blank : null);
  // Profile drafts outlive navigation. Never put one profile's fields under another's name.
  const otherDraft = selected && draft && selected.id !== draft.id;
  useEffect(() => setRemoving(null), [route.address]);

  function open(profile: typeof blank | null) {
    setError("");
    setStatus("");
    setRemoving(null);
    editor.open(profile);
  }

  async function write(action: "save" | "delete" | "default", saved?: AgentProfile) {
    if (editor.busy) return;
    editor.setBusy(true);
    setError("");
    setStatus("");
    try {
      if (action === "default") {
        await change("agent/default", saved ? { id: saved.id } : { reset: true });
        setRemoving(null);
        setStatus(saved ? saved.name + " is the system default." : "Using the configured agent.");
      } else if (action === "delete" && saved) {
        await change("agent/delete", { id: saved.id });
        setRemoving(null);
        setStatus(saved.name + " deleted.");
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

  const add = !draft && <button class="btn addProfile" type="button" disabled={editor.busy} onClick={() => open(blank)}>+ Add profile</button>;
  const reset = current?.id && !draft && (
    <button class="btn sm" type="button" disabled={editor.busy} onClick={() => void write("default")}>
      {current.overridden ? "Clear saved default" : "Use configured agent (" + current.configured + ")"}
    </button>
  );
  const identifier = current?.overridden ? "Saved default" : "System default";
  function controls(profile: AgentProfile) {
    if (draft) return null;
    return <div class={rail ? "detailActions" : "tools"}>
      {removing === profile.id ? <>
        <span>Delete {profile.name}?</span>
        <button class="btn" type="button" disabled={editor.busy} onClick={() => void write("delete", profile)}>Yes, delete</button>
        <button class="btn" type="button" disabled={editor.busy} onClick={() => open(null)}>Cancel</button>
      </> : <>
        <button class="btn" type="button" aria-label={"Edit " + profile.name} disabled={editor.busy} onClick={() => open(profile)}>Edit</button>
        {current && !current.overridden && current.id !== profile.id && (
          <button class="btn" type="button" aria-label={"Make " + profile.name + " the system default"} disabled={editor.busy}
            onClick={() => void write("default", profile)}>Make system default</button>
        )}
        {current?.id !== profile.id
          ? <button class="btn" type="button" aria-label={"Delete " + profile.name} disabled={editor.busy} onClick={() => { open(null); setRemoving(profile.id); }}>Delete</button>
          : rail && reset}
      </>}
    </div>;
  }
  const returnTo = creations?.returnToImport ?? (creation && "/");
  const returnLabel = creations?.returnToImport ? "Return to import" : "Return to " + (creation?.from === "bring" ? "Bring in a Product" : "New Product");
  return (
    <div class="agentProfiles">
      <div class="overviewHead">
        <h1>{selected?.name ?? "Agent profiles"}</h1>
        {!rail && <div class="tools">
          {back && <a class="btn sm" href={back}>Back to Product</a>}
          {add}
          <Tell class="btn">Ask Provost Agent</Tell>
        </div>}
      </div>
      {current && (!selected || current.overridden) && <div class="tools profileDefault">
        <strong>System default · {current.name}</strong>
        {current.overridden && <span>Set by <code>PROVOST_AGENT</code>. Remove the override and restart Provost to choose a profile.</span>}
        {!rail && reset}
      </div>}
      {!selected && <p class="purpose">The system default is used for Sources, Provost Agent outside a Product and new Products. Existing Products keep their settings.</p>}
      {status && !editor.draft && <p class="profileNotice" role="status">{status}</p>}
      {draft && !otherDraft && (
        <form class="profileForm" aria-label={draft.id ? "Edit profile" : "New profile"} onSubmit={(event) => { event.preventDefault(); void write("save"); }}>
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
          <div class={rail ? "detailActions" : "tools"}>
            <button class="btn" type="submit" disabled={editor.busy || !draft.name.trim() || !draft.command.trim()}>Save</button>
            {(!empty || editor.draft) && <button class="btn" type="button" disabled={editor.busy} onClick={() => open(null)}>Cancel</button>}
          </div>
        </form>
      )}
      {error && <p class="err" role="alert">{error}</p>}
      {rail ? selected ? <>
        {(!draft || otherDraft) && <dl class="installFacts">
          <dt>Command</dt><dd><code>{selected.command}</code></dd>
          {current?.id === selected.id && <><dt>Default</dt><dd>{identifier}</dd></>}
        </dl>}
        {otherDraft && <div class="detailGroup">
          <DetailRow href={draft.id ? profileHref(draft.id) : "/agents"} label="Return to unsaved profile" note={draft.name} />
        </div>}
        {controls(selected)}
      </> : <>
        {!empty && <nav class="detailGroup" aria-label="Agent profiles">
          {visible.map(profile => <DetailRow key={profile.id} href={profileHref(profile.id)} label={profile.name}
            note={current?.id === profile.id ? identifier : undefined} />)}
        </nav>}
        {pager}
        {(back || returnTo) && <div class="detailGroup">
          <DetailRow href={back || returnTo!} label={back ? "Back to Product" : returnLabel} />
        </div>}
        <div class="detailActions">{add}<Tell class="btn">Ask Provost Agent</Tell></div>
      </> : <>
        {!empty && <ul class="profileList" aria-label="Agent profiles">
          {visible.map(profile => <li key={profile.id}>
            <div class="profileDetails">
              <b>{profile.name}{current?.id === profile.id && " · " + identifier}</b>
              <code>{profile.command}</code>
            </div>
            {controls(profile)}
          </li>)}
        </ul>}
        {pager}
        {!back && returnTo && <a class="btn" href={returnTo}>{returnLabel}</a>}
      </>}
    </div>
  );
}

export const page: PageDef<AgentProfiles> = {
  read: () => read<AgentProfiles>("agents"),
  frame: (data) => data.frame,
  View,
};
