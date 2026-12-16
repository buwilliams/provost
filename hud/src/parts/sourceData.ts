import type { UploadJob } from "../frame/Uploads";
import { change } from "../api";
import type { Route } from "../router";

export const relations = ["observation", "request", "inference", "decision", "evidence"] as const;

export interface Attribution {
  locator: string;
  note: string;
  quote?: string;
  relation: typeof relations[number];
}

export interface SourceLink extends Attribution {
  source: string;
  interpretation?: string;
  product: string;
  line: number;
  thing: string;
  kind: string;
  name: string;
  href: string;
}

export interface Source {
  id: string;
  name: string;
  origin?: "upload" | "note" | "link";
  kind: "text" | "link" | "image" | "video" | "audio" | "document" | "file";
  size: number;
  created_ms: number;
  status: "saved" | "proposed" | "linked";
  preview: string;
  text?: string;
  warning: string | null;
  url: string | null;
  href: string;
  links: SourceLink[];
}

export interface ProposalItem {
  ref: string;
  kind: "product" | "outcome" | "feature" | "task" | "release";
  target: string | null;
  parent: string | null;
  release?: string | null;
  name: string;
  text: string;
  citations: (Attribution & { source: string })[];
}

export interface Proposal {
  created_product?: boolean;
  id: string;
  ids: string[];
  product: string | null;
  name: string;
  line: number;
  summary: string;
  questions: string[];
  items: ProposalItem[];
  status: "proposed" | "applied" | "dismissed";
  created_ms: number;
  links: SourceLink[];
  previous?: string | null;
  guidance?: string;
}

export interface Library {
  sources: Source[];
  plans: Proposal[];
  products: { id: string; name: string; href: string }[];
}

export interface Suggestions {
  message: string;
  plans: Proposal[];
}

export type Context = { product?: string; thing?: string; line?: number };

/** Notes and references share filenames. Use their first words to distinguish them. */
export function sourceTitle(source: Source): string {
  const label = source.url || (source.origin !== "upload" && source.name === "Note.txt"
    ? source.preview.trim().replace(/^Line \d+\s*\|\s*/, "").split("\n")[0]
    : "");
  if (!label) return source.name;
  return label.length > 68 ? label.slice(0, 67) + "…" : label;
}

export function sourceContext(route: Route): Context {
  return { product: route.product ?? undefined, thing: route.thing ?? undefined, line: route.line ?? undefined };
}

/** Keep the selected variation, tab and Task's Feature when moving through Sources. */
export function sourceHref(address: string, view: string, at = ""): string {
  const [path, query] = address.split("?");
  const params = new URLSearchParams(query);
  if (params.get("tab") === "sources") params.delete("doc");
  if (view) params.set("sources", view);
  else params.delete("sources");
  if (at) params.set("at", at);
  else params.delete("at");
  return path + (params.size ? "?" + params : "");
}

export function seekTo(locator: string): string {
  const clock = locator.match(/\b(?:(\d+):)?(\d+):(\d\d(?:\.\d+)?)\b/);
  const seconds = clock ? Number(clock[1] ?? 0) * 3600 + Number(clock[2]) * 60 + Number(clock[3])
    : Number(locator.match(/\b(\d+(?:\.\d+)?)\s*s(?:ec(?:onds?)?)?\b/i)?.[1]);
  return Number.isFinite(seconds) ? "#t=" + seconds : "";
}

export function bytes(n: number): string {
  if (n >= 1024 ** 2) return (n / 1024 ** 2).toFixed(1) + " MB";
  return n < 1024 ? n + " B" : Math.ceil(n / 1024) + " KB";
}

export interface Pending {
  name: string;
  file?: File;
  text?: string;
  url?: string;
  key?: string;
  resume?: { upload: string; offset: number };
}

export function note(words: string): Pending {
  const value = words.trim();
  if (/^https?:\/\/\S+$/i.test(value)) return { name: value, url: value.replace(/^https?/i, s => s.toLowerCase()) };
  if (words.length > 512 * 1024 && new Blob([words]).size > 2 * 1024 ** 2) {
    return { name: "Note.txt", file: new File([words], "Note.txt", { type: "text/plain" }) };
  }
  return { name: value.split("\n", 1)[0]!.slice(0, 80), text: words };
}

export const maxFile = 1024 ** 3;
export const maxBatch = 40;

async function encode(blob: Blob): Promise<string> {
  const data = new Uint8Array(await blob.arrayBuffer());
  let binary = "";
  for (let i = 0; i < data.byteLength; i += 16384) {
    binary += String.fromCharCode(...data.subarray(i, i + 16384));
  }
  return btoa(binary);
}

/** Read only one chunk into memory. Keep the last acknowledged offset for retry. */
export async function saveSource(item: Pending, context: Context, progress: (message: string) => void,
  batch?: { job: string; part: number; total: number; received: (job: UploadJob) => void }): Promise<Source> {
  const { file, name, text, url } = item;
  if (!file) {
    return (await change<{ source: Source }>("source", { ...context, action: "add", text, url }, item.key ??= crypto.randomUUID())).source;
  }
  const size = file.size;
  let offset = item.resume?.offset ?? 0;
  for (;;) {
    progress("Uploading " + name + " · " + Math.floor(offset * 100 / size) + "%");
    const chunk = file.slice(offset, offset + 2 * 1024 ** 2);
    const body = { ...context, action: "upload", job: batch?.job, part: batch?.part, total: batch?.total, name, size, offset, upload: item.resume?.upload, data: await encode(chunk) };
    const result = await change<{ source: Source; job?: UploadJob } | { upload: string; offset: number }>("source", body, item.key ??= crypto.randomUUID());
    if ("source" in result) {
      if (batch && batch.part + 1 === batch.total) {
        if (!result.job) throw new Error("Provost did not confirm the upload status. Check your saved Sources before retrying.");
        batch.received(result.job);
      }
      return result.source;
    }
    if (!result.upload || result.offset !== offset + chunk.size || result.offset >= size) {
      throw new Error("Provost could not confirm how much of the file it received. Remove it and add it again.");
    }
    item.resume = result;
    delete item.key;
    offset = result.offset;
  }
}
