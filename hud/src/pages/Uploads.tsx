import { useContext } from "preact/hooks";
import { read } from "../api";
import type { PlaceAt } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { activeUpload, productSourcesHref, proposalHref, UploadContext, uploadLabels } from "../frame/Uploads";
import type { UploadJob } from "../frame/Uploads";
import { sourceHref } from "../parts/sourceData";
import { Sources } from "../parts/Sources";
import { uploadDetail } from "../router";
import "./installation.css";

type Portfolio = PlaceAt<"products">;

function Batch({ job, product, transferring }: { job: UploadJob; product?: string | null; transferring: boolean }) {
  const rail = useContext(InDetailsRail);
  const { act, busy, guidance, guide } = useContext(UploadContext)!;
  const active = activeUpload(job);
  const retry = job.state === "unassigned" || job.state === "failed";
  const assigned = new Set(job.plans.flatMap(plan => plan.ids ?? []));
  const pending = !!job.unassigned?.length;
  const originals = job.names.map((name, index) => ({ name, index, id: job.ids[index] }));
  const remaining = originals.filter(row => !row.id || !assigned.has(row.id));
  const files = (rows: typeof originals, address = productSourcesHref(job)) => rows.map(({ name, index, id }) => id
    ? rail ? <DetailRow key={index} href={sourceHref(address, id)} label={name} />
      : <a key={index} href={sourceHref(address, id)}>{name}</a>
    : <span key={index}>{name}</span>);

  return <article class="card">
    <div><strong>{uploadLabels[job.state]}</strong>
      <small>{new Date(job.updated_ms).toLocaleString()}</small></div>
    <small>{job.ids.length} of {job.total} saved{!job.plans.length && product && " · " + product}{job.agent && " · " + job.agent}</small>
    {job.message && <p>{job.message}</p>}
    {job.plans.map(plan => rail ? <nav class="detailGroup" key={plan.id} aria-label={plan.name}>
      {plan.status === "dismissed" ? <p class="fine">Dismissed · {plan.name}</p> : plan.status === "applied"
        ? <>
          {plan.created_product && plan.product && <DetailRow href={"/p/" + encodeURIComponent(plan.product)} label={plan.name} note="Created Product" />}
          <DetailRow href={productSourcesHref(plan)} label="Open Sources" note={"Applied · " + plan.name} />
        </>
        : <DetailRow href={proposalHref(plan)} label={"Review " + plan.name} note={plan.product ? "Existing Product" : "New Product"} />}
      {files(originals.filter(row => row.id && plan.ids?.includes(row.id)), productSourcesHref(plan.status === "dismissed" ? job : plan))}
    </nav> : <div class="uploadDestination" key={plan.id}>
      {plan.status === "dismissed" ? <span>Dismissed · {plan.name}</span> : plan.status === "applied"
        ? <><span>{plan.created_product ? "Created" : "Applied"} · <b>{plan.name}</b></span>
          {plan.created_product && plan.product && <a class="btn sm" href={"/p/" + encodeURIComponent(plan.product)}>Open Product</a>}
          <a class="btn sm" href={productSourcesHref(plan)} aria-label={"Open Sources for " + plan.name}>Open Sources</a></>
        : <><span>{plan.product ? "Existing Product" : "New Product"} · <b>{plan.name}</b></span>
          <a class="btn sm" href={proposalHref(plan)}>Review<span class="sr"> {plan.name}</span></a></>}
      {!!plan.ids?.length && <div class="uploadNames">
        {files(originals.filter(row => row.id && plan.ids?.includes(row.id)), productSourcesHref(plan.status === "dismissed" ? job : plan))}
      </div>}
    </div>)}
    {!!remaining.length && <div class={rail ? "detailGroup" : "uploadNames"}>
      {pending && !!job.plans.length && <b>Awaiting a Product</b>}
      {files(remaining)}
    </div>}
    {job.state === "uploading" && <p>Waiting for the remaining files. Keep the sending tab open.</p>}
    {active && !transferring && <p>You can close the browser. Provost will keep working.</p>}
    {retry && !!job.ids.length && <label class="uploadGuide">Guidance for the Agent (optional)
      <small>{job.product ? "Describe what these files should add to " + product + "."
        : "Name an existing Product or suggest a new one."}
        {pending && !!job.plans.length && " Only files awaiting a Product will be retried."}</small>
      <textarea rows={2} value={guidance[job.id] ?? ""} onInput={e => guide(job.id, e.currentTarget.value)}
        disabled={busy === job.id} />
    </label>}
    {rail && job.state === "failed" && <nav class="detailGroup"><DetailRow href="/agents" label="Agent profiles" /></nav>}
    {!active && <div class={rail ? "detailActions" : undefined}>
      {(retry || job.state === "interrupted") && !!job.ids.length &&
        <button class="btn sm" disabled={!!busy} onClick={() => void act(job, "retry")}>
          {job.state === "interrupted" ? "Organize saved files" : "Retry organization"}</button>}
      {!rail && job.state === "failed" && <a href="/agents">Agent profiles</a>}
      <button class="btn sm" disabled={!!busy} onClick={() => void act(job, "dismiss_job")}>Dismiss</button>
    </div>}
  </article>;
}

function View(props: PageProps<Portfolio>) {
  const { data, route } = props;
  const rail = useContext(InDetailsRail);
  const uploads = useContext(UploadContext);
  if (!uploads) return null;
  if (uploadDetail(route)) return <Sources {...props} />;
  const { rows, sending, warning, offline, error, visible, loading, refresh, send, dismissLocal } = uploads;
  const jobId = new URLSearchParams(route.address.split("?")[1]).get("job");
  const selected = rail ? rows.find(job => job.id === jobId) : undefined;
  const productName = (job: UploadJob) => data.page.products.find(row => row.id === job.product)?.name ?? job.product;
  const transferring = sending.length > 0 || rows.some(row => row.state === "uploading");
  return <div class="uploadList">
    <div class="overviewHead"><h1>Uploads</h1></div>
    {offline && <p role="alert" class="err">Couldn’t update status. {offline} <button class="btn sm" onClick={refresh}>Refresh</button></p>}
    {error && <p role="alert" class="err">{error}</p>}
    {warning && <article class="card"><p role="alert" class="err">{warning}</p>
      <button class="btn sm" onClick={() => dismissLocal()}>Dismiss</button></article>}
    {!visible && <p role="status">{loading ? "Checking uploads…" : "No recent uploads."}</p>}
    {sending.map(item => <article key={item.id} class="card">
      <strong>{item.progress}</strong>
      {item.items.length > 1 && <div class="uploadNames">
        {item.items.map((file, index) => <span key={index}>{file.name}</span>)}
      </div>}
      {item.failure ? <>
        <p role="alert" class="err">{item.failure}</p>
        <div><button class="btn sm" onClick={() => void send(item)}>Retry upload</button>
          <button class="btn sm" onClick={() => dismissLocal(item)}>Dismiss</button></div>
      </> : <p>Keep this tab open until the files are saved. You can keep working.</p>}
    </article>)}
    {rail && !selected ? <nav class="detailGroup" aria-label="Uploads">
      {rows.map(job => <DetailRow key={job.id} label={job.names[0] || "Upload"}
        note={[job.total > 1 && job.total + " files", productName(job), uploadLabels[job.state]].filter(Boolean).join(" · ")}
        href={"/uploads?job=" + encodeURIComponent(job.id)} attention={["failed", "interrupted", "unassigned"].includes(job.state)} />)}
    </nav> : (selected ? [selected] : rows).map(job => <Batch key={job.id} job={job} transferring={transferring} product={productName(job)} />)}
  </div>;
}

export const page: PageDef<Portfolio> = {
  read: () => read<Portfolio>("place"),
  frame: data => data.frame,
  View,
};
