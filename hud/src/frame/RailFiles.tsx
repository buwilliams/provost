import type { ComponentChildren, RefObject } from "preact";
import { useContext, useLayoutEffect, useRef, useState } from "preact/hooks";
import type { Frame } from "../api";
import { current, parse, type Route } from "../router";
import { maxFile, sourceContext } from "../parts/sourceData";
import { SourceDrop } from "./Drafts";
import { summary, UploadContext } from "./Uploads";

/** Files stay local and scoped to the record where they were dropped, even
 * when the terminal is pinned to a different Product or Variation. */
export function RailFiles({ address, route, frame, input, onNavigate, children }: {
  address: string | null; route: Route; frame: Frame;
  onNavigate?(event: MouseEvent): void;
  input: RefObject<HTMLInputElement | null>; children: ComponentChildren;
}) {
  const uploads = useContext(UploadContext);
  const drop = useContext(SourceDrop);
  const ref = useRef<HTMLDivElement>(null);
  const [over, hover] = useState(false);
  const [warning, warn] = useState("");
  const [staged, set] = useState(new Map<string,File[]>());
  const url = address ? new URL(address, location.href) : null;
  const context = url ? sourceContext(parse(url.pathname, url.search)) : {};
  if (context.product) context.line ??= frame.line;
  const key = JSON.stringify(context);
  const files = staged.get(key) ?? [];
  const name = context.thing
    ? frame.path.find(row=>row.id===context.thing)?.name ?? context.thing
    : frame.banner?.product.name ?? "Awaiting a Product";
  const available = address && uploads && !frame.banner?.record.read_only;
  function replace(files: File[]) {
    set(old=>{
      const next = new Map(old);
      if (files.length) next.set(key,files);
      else next.delete(key);
      return next;
    });
  }
  function stage(selection: FileList | null) {
    if (!selection || !available || current().address!==route.address) return;
    const incoming=Array.from(selection).filter(f=>f.size>0 && f.size<=maxFile);
    warn(incoming.length===selection.length?"":"Choose nonempty files up to 1 GB.");
    replace([...files,...incoming]);
  }
  useLayoutEffect(() => {
    hover(false);
    warn("");
  }, [key]);
  useLayoutEffect(()=>{
    const rail=ref.current!.parentElement!;
    const drag=(e:DragEvent)=>{
      const transfer=e.dataTransfer;
      if (!transfer?.types.includes("Files")||e.defaultPrevented) return;
      // Claim files before nested Sources editors can send them immediately.
      // Text, links and explicit inputs keep their local behavior.
      e.preventDefault();
      e.stopPropagation();
      const allowed=available && !drop?.holds.size && current().address===route.address;
      if (e.type==="drop"){
        hover(false);
        if (allowed) stage(transfer.files);
      }else{
        transfer.dropEffect=allowed?"copy":"none";
        hover(!!allowed);
      }
    };
    const leave=(event:DragEvent)=>{if (!rail.contains(event.relatedTarget as Node|null)) hover(false);};
    rail.addEventListener("dragover",drag,true);
    rail.addEventListener("drop",drag,true);
    rail.addEventListener("dragleave",leave);
    return ()=>{
      rail.removeEventListener("dragover",drag,true);
      rail.removeEventListener("drop",drag,true);
      rail.removeEventListener("dragleave",leave);
    };
  });
  return <div ref={ref} class="wsDrop">
    {over && <div class="wsDropTarget">Drop files on <strong>{name}</strong></div>}
    {uploads?.visible && <a class="wsUpload" href="/uploads" onClick={onNavigate}><span role="status">
      Uploads · {uploads.offline?"Status unavailable":summary(uploads.rows,uploads.sending,uploads.warning)}
    </span></a>}
    {available && <input type="file" hidden multiple ref={input} onChange={e=>{stage(e.currentTarget.files);e.currentTarget.value="";}} />}
    {warning && <p role="alert">{warning}</p>}
    {available && files.length>0 && <div class="wsFiles">
      <strong>Staged for {name}</strong>
      {files.map((f,i)=><div key={i}><span>{f.name}</span><button aria-label={"Remove "+f.name}
        onClick={()=>replace(files.filter((_,j)=>j!==i))}>×</button></div>)}
      <p>Organizing with the default agent may use credits.</p>
      <button type="button" class="go" onClick={()=>{
        if (route.address!==current().address) return;
        uploads.upload(files,context);
        replace([]);
      }}>Save and organize</button>
    </div>}
    <footer>{available ? <button onClick={()=>input.current?.click()} title={"Add files to "+name}>
      <svg viewBox="0 0 24 24" class="wsIcon" aria-hidden="true"><path d="M12 16V3M7 8l5-5 5 5 M4 15v5h16v-5"/></svg>
      Add files</button> : <span/>}{children}</footer>
  </div>;
}
