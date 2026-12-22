import { useContext, useEffect, useMemo, useRef, useState } from "preact/hooks";
import { InDetailsRail } from "../frame/detailContext";
import { useSourceDropHold } from "../frame/Drafts";
import { bytes, maxBatch, maxFile, note, sourceTitle } from "./sourceData";
import type { Pending, Source } from "./sourceData";

interface Props {
  words: string;
  setWords: (value: string) => void;
  first: boolean;
  global: boolean;
  selected: Source[];
  remove: (id: string) => void;
  pending: Pending[];
  queue: (items: Pending[]) => void;
  busy: boolean;
  save: (items: Pending[], organize: boolean) => void;
  upload: (files: File[]) => void;
}

function Icon({ path }: { path: string }) {
  return <svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.9"
    stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={path} /></svg>;
}

/** Browser permissions may come back after navigation. Release the microphone either way. */
function Microphone({ add, error, recording, setRecording }: {
  add: (file: File) => void;
  error: (message: string) => void;
  recording: boolean;
  setRecording: (on: boolean) => void;
}) {
  const recorder = useRef<MediaRecorder | null>(null);
  const rail = useContext(InDetailsRail);
  const alive = useRef(true);
  const [waiting, setWaiting] = useState(false);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
      recorder.current?.stream.getTracks().forEach(track => track.stop());
    };
  }, []);

  async function start() {
    if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === "undefined") {
      error("To record, open Provost on localhost or HTTPS in a browser with microphone access. You can also add an audio file.");
      return;
    }
    error("");
    setWaiting(true);
    setRecording(true);
    let stream: MediaStream | undefined;
    try {
      stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      if (!alive.current) {
        stream.getTracks().forEach(track => track.stop());
        return;
      }
      const mic = new MediaRecorder(stream);
      recorder.current = mic;
      const chunks: Blob[] = [];
      mic.ondataavailable = event => { if (event.data.size) chunks.push(event.data); };
      mic.onstop = () => {
        mic.stream.getTracks().forEach(track => track.stop());
        if (!alive.current) return;
        recorder.current = null;
        setRecording(false);
        if (!chunks.length) return error("The recording was empty. Check the microphone and try again.");
        const ext = mic.mimeType.includes("mp4") ? "m4a" : mic.mimeType.includes("ogg") ? "ogg" : "weba";
        const name = "Voice note " + new Date().toISOString().replaceAll(":", "-") + "." + ext;
        add(new File(chunks, name, { type: mic.mimeType }));
      };
      mic.onerror = () => {
        mic.stream.getTracks().forEach(track => track.stop());
        if (alive.current) error("Recording stopped unexpectedly. Check your microphone.");
      };
      mic.start();
    } catch {
      stream?.getTracks().forEach(track => track.stop());
      if (alive.current) {
        setRecording(false);
        error("Could not record. Check your microphone and allow access for this site, or add an audio file.");
      }
    } finally {
      if (alive.current) setWaiting(false);
    }
  }

  return (
    <button class={(rail ? "btn sm" : "srcTool") + (recording ? " srcRecording" : "")} type="button" disabled={waiting}
      onClick={() => recording ? recorder.current?.stop() : void start()}>
      <Icon path={recording ? "M6 6h12v12H6z" : "M9 5a3 3 0 0 1 6 0v6a3 3 0 1 1-6 0zM5 10v1a7 7 0 0 0 14 0v-1M12 18v4M9 22h6"} />
      {waiting ? "Waiting for microphone…" : recording ? "Stop recording" : "Record audio"}
    </button>
  );
}

function notes(words: string): Pending[] {
  if (!words.trim()) return [];
  const lines = words.trim().split(/\n+/);
  return lines.every(line => /^https?:\/\/\S+$/i.test(line.trim())) ? lines.map(note) : [note(words)];
}

export function SourceComposer({ global, words, setWords, first, selected, remove, pending, queue, busy, save, upload }: Props) {
  const rail = useContext(InDetailsRail);
  const input = useRef<HTMLInputElement>(null);
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState("");
  useSourceDropHold(recording);
  const additions = useMemo(() => notes(words), [words]);
  const batch = [...pending, ...additions];
  const count = batch.length + selected.length;
  const blocked = busy || recording || count > maxBatch;

  function addFiles(files: File[]) {
    setError("");
    // The rail footer handles drops and the file picker. Paste and recordings
    // join this note's draft until the owner submits it.
    if (rail) {
      const valid = files.filter(file => file.size > 0 && file.size <= maxFile);
      if (valid.length < files.length) setError("Choose nonempty files up to 1 GB.");
      if (valid.length) queue([...pending, ...valid.map(file => ({ name: file.name, file }))]);
      return;
    }
    upload(files);
  }

  function submit(organize: boolean) {
    setError("");
    setWords("");
    queue(batch);
    save(batch, organize);
  }

  const tool = rail ? "btn sm" : "srcTool";
  const noteTools = <>
    <Microphone add={file => addFiles([file])} recording={recording} setRecording={setRecording} error={setError} />
    {words.trim() && <button type="button" disabled={recording} class={tool} onClick={() => { queue(batch); setWords(""); }}>+ Add another note</button>}
  </>;
  const actions = <>
    {!batch.some(item => item.file) && <button type="button" class={tool} disabled={blocked || !batch.length} onClick={() => submit(false)}>Save only</button>}
    <button type="button" class={rail ? "btn p" : "btn srcMain"} disabled={blocked || !count} onClick={() => submit(true)}>
      Organize with Agent{count > 1 && " (" + count + ")"}{!rail && <> <span aria-hidden="true">→</span></>}
    </button>
  </>;

  return (
    <fieldset disabled={busy} class="srcComposer">
      <div class="srcPad"
        onDragOver={e => { e.preventDefault(); if (e.dataTransfer?.types.includes("Files")) e.dataTransfer.dropEffect = "copy"; }}
        onDrop={e => {
          e.preventDefault();
          e.stopPropagation();
          if (busy || recording || !e.dataTransfer) return;
          const files = Array.from(e.dataTransfer.files);
          if (files.length) addFiles(files);
          else setWords([words, e.dataTransfer.getData("text/plain")].filter(Boolean).join("\n"));
        }}>
        <textarea rows={first ? 4 : 2} value={words} aria-label="What do you want to accomplish?"
          placeholder="Describe your goal or paste notes and links…"
          onInput={e => setWords(e.currentTarget.value)}
          onPaste={e => {
            if (recording || !e.clipboardData?.files.length) return;
            e.preventDefault();
            addFiles(Array.from(e.clipboardData.files));
          }} />
        {(pending.length > 0 || selected.length > 0) && (
          <div class="srcBatch">
            {selected.map(source => <button key={source.id} class="srcChip" type="button" aria-label={"Remove " + sourceTitle(source)}
              onClick={() => remove(source.id)}><span>{sourceTitle(source)}</span> ×</button>)}
            {pending.map((item, i) => <button key={i} class="srcChip" type="button" disabled={recording} aria-label={"Remove " + item.name}
              onClick={() => queue(pending.filter(x => x !== item))}><span>{item.name} {item.file && bytes(item.file.size)}</span> ×</button>)}
          </div>
        )}
        {!rail && <div class="srcActions">
          <input ref={input} type="file" multiple hidden aria-label="Upload Sources" onChange={e => {
            addFiles(Array.from(e.currentTarget.files ?? []));
            e.currentTarget.value = "";
          }} />
          <button type="button" class="srcTool" disabled={recording} onClick={() => input.current?.click()}>
            <Icon path="m19 11-8.5 8.5a5.3 5.3 0 0 1-7.5-7.5l9.5-9.5a3.8 3.8 0 0 1 5.4 5.4L8.4 17.4a2.3 2.3 0 0 1-3.2-3.2L14 5.4" />
            Add files
          </button>
          {noteTools}
          <div class="srcActions srcEnd">{actions}</div>
        </div>}
      </div>
      {error && <div role="alert" class="err">{error}</div>}
      {count > maxBatch && <div role="alert" class="err">Choose up to {maxBatch} Sources at a time.</div>}
      <p class="srcMuted">{rail ? "Paste files or record audio to include with your notes." : "Files and recordings are saved and sent for organization automatically."} Up to 1 GB per file. Links are saved as references.</p>
      <p class="srcMuted">Your configured Agent receives readings, previews and {global ? "context from across your Products" : "context from this Product"}. This can use credits. {global && "New Products start paused. "}You approve changes to existing Products. Product agents can read the originals filed with their work.</p>
      {rail && <div class="detailActions">{noteTools}{actions}</div>}
    </fieldset>
  );
}
