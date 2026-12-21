import { createContext } from "preact";
import type { ComponentChildren } from "preact";
import { useCallback, useEffect, useRef, useState } from "preact/hooks";
import { change, read } from "../api";
import { maxBatch, maxFile, saveSource, sourceHref } from "../parts/sourceData";
import type { Context, Pending, Proposal } from "../parts/sourceData";
import "./uploads.css";

export const uploadLabels = {
  uploading: "Uploading", queued: "Queued", reading: "Reading files", organizing: "Organizing",
  failed: "Failed", interrupted: "Interrupted", unassigned: "Needs a Product", ready: "Ready to review", complete: "Complete",
};
type State = keyof typeof uploadLabels;
type Scope = { product?: string | null; line?: number };
export interface UploadJob extends Scope {
  id: string;
  state: State;
  names: string[];
  ids: string[];
  total: number;
  updated_ms: number;
  agent?: string | null;
  message: string;
  unassigned?: string[];
  plans: (Pick<Proposal, "id" | "product" | "line" | "name" | "status" | "created_product"> & { ids?: string[] })[];
}

export function productSourcesHref({ product, line }: Scope) {
  return product ? "/p/" + encodeURIComponent(product) + "?tab=sources" + (line ? "&v=" + line : "") : "/uploads";
}

export function proposalHref(plan: UploadJob["plans"][number]) {
  return sourceHref(productSourcesHref(plan), plan.id);
}

interface Transfer {
  id: string;
  context: Context;
  items: Pending[];
  part: number;
  progress: string;
  failure?: string;
}

export const UploadContext = createContext<ReturnType<typeof useUploads> | null>(null);

function message(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

export function activeUpload(job: UploadJob) {
  return ["uploading", "queued", "reading", "organizing"].includes(job.state);
}

export function summary(jobs: UploadJob[], sending: Transfer[], warning: string) {
  if (sending.some(item => item.failure) || warning) return "Upload failed";
  if (sending.length) return sending[0]!.progress;
  const current = jobs.find(activeUpload);
  if (current) return uploadLabels[current.state];
  if (jobs.some(job => job.state === "unassigned")) return uploadLabels.unassigned;
  if (jobs.some(job => job.state === "failed" || job.state === "interrupted")) return "Needs attention";
  if (jobs.some(job => job.state === "ready")) return "Ready to review";
  return "Complete";
}

/** The shell owns transfers even when the original page is unmounted. Once saved,
 * the kernel owns all reading, agent work, results and subsequent retries. */
function useUploads(signedIn: boolean, viewing: boolean) {
  const [jobs, setJobs] = useState<UploadJob[]>([]);
  const [sending, setSending] = useState<Transfer[]>([]);
  const [warning, setWarning] = useState("");
  const [offline, setOffline] = useState("");
  const [checked, setChecked] = useState(0);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState("");
  const [guidance, setGuidance] = useState<Record<string, string>>({});
  const generation = useRef(0);
  const refresh = useCallback(async () => {
    const turn = ++generation.current;
    try {
      const result = await read<{ jobs: UploadJob[] }>("sources", { jobs: "true" });
      if (turn !== generation.current || !result.jobs) return;
      setOffline("");
      setJobs(result.jobs);
      // The last response can be lost after the kernel committed all bytes.
      setSending(list => list.filter(t => !result.jobs.some(j => j.id === t.id && j.ids.length === j.total)));
    } catch (e) {
      if (turn === generation.current) setOffline(message(e));
    } finally {
      // Even identical errors must schedule another check while offline.
      if (turn === generation.current) setChecked(n => n + 1);
    }
  }, []);
  const follow = jobs.some(activeUpload);
  useEffect(() => {
    if (signedIn) void refresh();
  }, [signedIn, viewing, refresh]);
  useEffect(() => {
    if (!signedIn) return;
    window.addEventListener("focus", refresh);
    window.addEventListener("online", refresh);
    return () => {
      generation.current++;
      window.removeEventListener("focus", refresh);
      window.removeEventListener("online", refresh);
    };
  }, [signedIn, refresh]);
  useEffect(() => {
    if (!signedIn) return;
    const timer = window.setTimeout(refresh, offline ? 5000 : follow ? 1200 : viewing ? 4000 : 30000);
    return () => window.clearTimeout(timer);
  }, [checked, jobs, signedIn, follow, offline, viewing, refresh]);
  const received = useCallback((job: UploadJob) => {
    generation.current++;
    setOffline("");
    setJobs(rows => [job, ...rows.filter(row => row.id !== job.id)]);
  }, []);

  const send = useCallback(async (work: Transfer) => {
    const show = () => setSending(list => [work, ...list.filter(item => item.id !== work.id)]);
    work.failure = undefined;
    show();
    try {
      for (; work.part < work.items.length; work.part++) {
        await saveSource(work.items[work.part]!, work.context, progress => {
          work.progress = (work.items.length > 1 ? (work.part + 1) + " of " + work.items.length + " · " : "") + progress;
          show();
        }, { job: work.id, part: work.part, total: work.items.length, received });
      }
      setSending(list => list.filter(item => item.id !== work.id));
    } catch (e) {
      work.failure = message(e);
      show();
      void refresh();
    }
  }, [received, refresh]);

  const upload = useCallback((files: File[], context: Context) => {
    const valid: File[] = [], skipped: File[] = [];
    for (const file of files) (file.size && file.size <= maxFile ? valid : skipped).push(file);
    if (skipped.length) setWarning("Choose nonempty files up to 1 GB. Skipped " + skipped.map(f => f.name).join(", ") + ".");
    for (let i = 0; i < valid.length; i += maxBatch) {
      const items = valid.slice(i, i + maxBatch).map(file => ({ file, name: file.name }));
      void send({ id: "JOB-" + crypto.randomUUID().replaceAll("-", ""), context, items, part: 0, progress: "Uploading" });
    }
  }, [send]);

  function guide(id: string, text: string) {
    setGuidance(previous => {
      const next = { ...previous };
      if (text) next[id] = text;
      else delete next[id];
      return next;
    });
  }

  async function act(job: UploadJob, action: "retry" | "dismiss_job") {
    setBusy(job.id);
    setError("");
    try {
      const text = action === "retry" ? guidance[job.id]?.trim() || undefined : undefined;
      const result = await change<{ job?: UploadJob }>("source", { action, job: job.id, text });
      guide(job.id, "");
      if (result.job) received(result.job);
      else if (action === "dismiss_job") {
        generation.current++;
        setJobs(rows => rows.filter(row => row.id !== job.id));
      }
    } catch (e) {
      setError(message(e));
      void refresh();
    } finally {
      setBusy("");
    }
  }

  function dismissLocal(item?: Transfer) {
    if (item) setSending(items => items.filter(row => row.id !== item.id));
    else setWarning("");
  }

  const rows = jobs.filter(job => !sending.some(item => item.id === job.id));
  const visible = !!(rows.length || sending.length || warning || offline);
  const version = jobs.map(job => job.id + job.state + job.ids.length +
    job.plans.map(plan => plan.id + plan.status).join(",")).join(";");
  const activeIds = new Map<string, string>();
  for (const job of jobs.filter(activeUpload)) {
    // A retry of a split batch works only on files without a proposal.
    const reviewed = new Set(job.plans.flatMap(plan => plan.ids ?? []));
    for (const id of job.ids) if (!reviewed.has(id)) activeIds.set(id, uploadLabels[job.state]);
  }
  return {
    upload, received, refresh, version, activeIds,
    rows, sending, warning, offline, error, busy, visible, loading: signedIn && !checked,
    act, send, dismissLocal, guidance, guide,
  };
}

export function Uploads({ children, embedded, signedIn = false, hint = false, viewing = false }: {
  children: ComponentChildren; embedded?: boolean; signedIn?: boolean; hint?: boolean; viewing?: boolean;
}) {
  const state = useUploads(signedIn, viewing);
  const { visible, rows, sending, warning, offline } = state;
  return <UploadContext.Provider value={state}>
    {children}
    {!embedded && (hint || visible) && <footer class="sourceHint">
      {visible && <a href="/uploads" class="uploadToggle">
        Uploads <span role="status">{offline ? "Status unavailable" : summary(rows, sending, warning)}</span>
      </a>}
      {hint && <span>Drop files anywhere on the page and Provost will sort them out for you.</span>}
    </footer>}
  </UploadContext.Provider>;
}
