import { createContext } from "preact";
import type { ComponentChildren } from "preact";
import { useContext, useLayoutEffect, useRef, useState } from "preact/hooks";
import type { AgentProfile, Destination } from "../api";

type Profile = Omit<AgentProfile, "id"> & { id?: string };
type Creation = {
  from: "bring" | "words";
  words: string;
  profile: string;
  planning: boolean;
  paused: boolean;
};

/** In memory only. A trip to Agent profiles should not discard a spec or how the owner wants to start. */
export const Creations = createContext<{ main?: Creation; panel?: Creation } | null>(null);

function useEditor() {
  const [draft, setDraft] = useState<Profile | null>(null);
  const [busy, setBusy] = useState(false);
  return { draft, open: setDraft, setDraft, busy, setBusy };
}

export const ProfileEditor = createContext<ReturnType<typeof useEditor> | null>(null);

export type DestinationDraft = Pick<Destination, "name" | "version" | "instructions" | "status_url"> & { id?: string };
type Focus = { product: string; selected: DestinationDraft | null };
export const DeliveryContext = createContext<{ focus: Focus | null; select: (focus: Focus | null) => void } | null>(null);

/** Only the selected form fields travel with the Product conversation. Never include observed health or a report. */
export function useDeliveryContext(product: string | null, target?: DestinationDraft | null) {
  const select = useContext(DeliveryContext)?.select;
  const { id, name, instructions, version, status_url } = target ?? {};
  useLayoutEffect(() => {
    if (!product || !select) return;
    select({ product, selected: name === undefined ? null : { id, name, instructions: instructions ?? "", version: version ?? "", status_url: status_url ?? "" } });
    return () => select(null);
  }, [product, select, id, name, instructions, version, status_url]);
}

/** Share the selected profile between the page and its Provost Agent, including while the panel is folded. */
export function Drafts({ children }: { children: ComponentChildren }) {
  const creations = useRef({});
  const editor = useEditor();
  const [focus, select] = useState<Focus | null>(null);
  return (
    <Creations.Provider value={creations.current}>
      <ProfileEditor.Provider value={editor}>
        <DeliveryContext.Provider value={{ focus, select }}>{children}</DeliveryContext.Provider>
      </ProfileEditor.Provider>
    </Creations.Provider>
  );
}
