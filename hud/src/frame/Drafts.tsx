import { UploadContext } from "./Uploads";
import { sourceContext } from "../parts/sourceData";
import { current, parse } from "../router";
import { createContext } from "preact";
import type { ComponentChildren } from "preact";
import { useCallback, useContext, useLayoutEffect, useRef, useState } from "preact/hooks";
import type { AgentProfile, Destination } from "../api";
import type { Pending, Source } from "../parts/sourceData";

type Profile = Omit<AgentProfile, "id"> & { id?: string };
type Creation = {
  from: "bring" | "words";
  words: string;
  profile: string;
  planning: boolean;
  paused: boolean;
};

/** Keep each import's edits separate from manual creation, including trips to Agent profiles. */
interface CreationDrafts {
  main?: Creation;
  imports: Map<string, Creation>;
  returnToImport?: string;
  legacyImports: Map<string, string>;
}
export const Creations = createContext<CreationDrafts | null>(null);

/** A drop can open another Product. Keep each unfinished draft with the record it came from. */
interface SourceDraft {
  words: string;
  pending: Pending[];
  selected: Source[];
  feedback: Record<string, string>;
}

/** Keep unsent text and selections separate from immediate file uploads. */
export const SourceDrop = createContext<{
  holds: Set<symbol>;
  drafts: Map<string, SourceDraft>;
} | null>(null);

/** Don't navigate away from an upload, retry, recording or unsaved edit on drop. */
export function useSourceDropHold(active: boolean) {
  const holds = useContext(SourceDrop)?.holds;
  useLayoutEffect(() => {
    if (!active || !holds) return;
    const token = Symbol();
    holds.add(token);
    return () => { holds.delete(token); };
  }, [active, holds]);
}

function fileTransfer(event: DragEvent) {
  const data = event.dataTransfer;
  return data && (data.types.includes("Files") || data.files.length) ? data : null;
}

/** Local drop targets claim the event first. Never let a file replace the HUD, or intercept dragged text. */
export function useFileDrop() {
  const drop = useContext(SourceDrop);
  const upload = useContext(UploadContext)?.upload;
  return useCallback((event: DragEvent, address: string | null) => {
    const data = fileTransfer(event);
    if (event.defaultPrevented || !data) return false;
    event.preventDefault();
    const allowed = drop && address && upload && !drop.holds.size;
    if (event.type === "dragover") data.dropEffect = allowed ? "copy" : "none";
    if (event.type !== "drop" || !allowed || !data.files.length) return false;
    const target = new URL(address, window.location.href);
    upload(Array.from(data.files), sourceContext(parse(target.pathname, target.search)));
    return true;
  }, [drop, upload]);
}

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
export function Drafts({ children, address }: { children: ComponentChildren; address?: string }) {
  const creations = useRef<CreationDrafts>({ imports: new Map(), legacyImports: new Map() });
  const holds = useRef(new Set<symbol>());
  const drafts = useRef(new Map<string, SourceDraft>());
  // During navigation the old frame stays visible. Block files before any of its targets can claim them.
  useLayoutEffect(() => {
    function guard(event: DragEvent) {
      const data = fileTransfer(event);
      if (!data || address === current().address) return;
      event.preventDefault();
      event.stopPropagation();
      if (event.type === "dragover") data.dropEffect = "none";
    }
    if (!address) return;
    window.addEventListener("dragover", guard, true);
    window.addEventListener("drop", guard, true);
    return () => {
      window.removeEventListener("dragover", guard, true);
      window.removeEventListener("drop", guard, true);
    };
  }, [address]);
  const editor = useEditor();
  const [focus, select] = useState<Focus | null>(null);
  return (
    <Creations.Provider value={creations.current}>
      <ProfileEditor.Provider value={editor}>
        <DeliveryContext.Provider value={{ focus, select }}>
          <SourceDrop.Provider value={{ holds: holds.current, drafts: drafts.current }}>{children}</SourceDrop.Provider>
        </DeliveryContext.Provider>
      </ProfileEditor.Provider>
    </Creations.Provider>
  );
}

// Keep unsent edits in this window only. The line number stays fixed if another
// copy becomes main while the editor is in the background.
export type Edits = Map<string, unknown>;
export const TabEdits = createContext<{ edits: Edits; changed():void } | null>(null);
export function draftKey(product:string, line:number|null, name:string) {
  return JSON.stringify([product,line,name]);
}
export function useDraft<T>(key:string, empty:T): [T,(value:T)=>void] {
  const cache=useContext(TabEdits);
  const [local,set]=useState(empty);
  const value=cache ? (cache.edits.get(key) as T | undefined) ?? empty : local;
  return [value, (next:T)=>{
    if (!cache) return set(next);
    if (next===empty) cache.edits.delete(key);
    else cache.edits.set(key,next);
    cache.changed();
  }];
}
