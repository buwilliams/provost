import { createContext } from "preact";
import type { ComponentChildren } from "preact";
import { useRef, useState } from "preact/hooks";
import { change } from "../api";
import type { AgentProfile } from "../api";

type Profile = Omit<AgentProfile, "id"> & { id?: string };
type Creation = {
  from: "bring" | "words";
  words: string;
  profile: string;
  planning: boolean;
  branch: string;
};

/** In memory only. A trip to Agent profiles should not discard a spec, a branch or a plan. */
export const Creations = createContext<{ main?: Creation; panel?: Creation } | null>(null);

function useEditor() {
  const [draft, setDraft] = useState<Profile | null>(null);
  const [reply, setReply] = useState<{ words: string; message: string } | null>(null);
  const [busy, setBusy] = useState(false);

  function open(profile: Profile | null) {
    setDraft(profile);
    setReply(null);
  }

  /** The Agent can fill in the form. Only Save can write it, and only the user can choose the profile to edit. */
  async function ask(words: string) {
    setBusy(true);
    try {
      const answer = await change<{ profile: Profile; message: string }>("agent/draft", { words, ...draft });
      setDraft({ id: draft?.id, name: answer.profile.name, command: answer.profile.command });
      setReply({ words, message: answer.message });
    } finally {
      setBusy(false);
    }
  }

  return { draft, open, setDraft, reply, ask, busy, setBusy };
}

export const ProfileEditor = createContext<ReturnType<typeof useEditor> | null>(null);

/** Share the selected profile between the page and its Provost Agent, including while the panel is folded. */
export function Drafts({ children }: { children: ComponentChildren }) {
  const creations = useRef({});
  const editor = useEditor();
  return (
    <Creations.Provider value={creations.current}>
      <ProfileEditor.Provider value={editor}>{children}</ProfileEditor.Provider>
    </Creations.Provider>
  );
}
