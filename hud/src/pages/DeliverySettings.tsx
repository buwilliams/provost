import { useLayoutEffect, useState } from "preact/hooks";
import { change } from "../api";
import type { Delivery, Destination, ProductPage } from "../api";
import { useDeliveryContext, useSourceDropHold } from "../frame/Drafts";
import type { DestinationDraft } from "../frame/Drafts";
import { usePagination } from "../parts/Collection";
import { Tell } from "../parts/tell";
import { productTab } from "../router";
import "./agents.css";
import "./delivery.css";

const blank: DestinationDraft = { name: "", version: "", instructions: "", status_url: "" };

function MainUpdates({ d, product, again, locked }: { d: Delivery; product: string; again: () => void; locked: boolean }) {
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const direct = d.branch === "main";
  async function update(enabled: boolean) {
    if (busy) return;
    setError("");
    setBusy(true);
    try {
      await change("delivery/automatic", { product, enabled });
      setConfirm(false);
      again();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }
  return (
    <section>
      <div class="deliveryHead">
        <h2>Updates to main</h2>
        {!locked && !direct && !confirm && (
          <button class="btn sm" type="button" disabled={busy} onClick={() => d.automatic ? void update(false) : setConfirm(true)}>
            {d.automatic ? "Require approval" : "Enable automatic updates"}
          </button>
        )}
      </div>
      <p>{direct
        ? "Agents already work on main. No branch update is needed."
        : d.automatic
          ? "Provost updates main automatically when the candidate passes the required checks."
          : "You review each verified commit before Provost updates main."}</p>
      {confirm && !locked && !direct && !d.automatic && (
        <div class="tools">
          <span>Allow future verified updates without approval? Deployment stays separate.</span>
          <button class="btn sm" type="button" disabled={busy} onClick={() => void update(true)}>Enable</button>
          <button class="btn sm" type="button" disabled={busy} onClick={() => setConfirm(false)}>Cancel</button>
        </div>
      )}
      {error && <p class="err" role="alert">{error}</p>}
    </section>
  );
}

const fields = ["name", "version", "instructions", "status_url"] as const;
const values = ({ id, name, version, instructions, status_url }: DestinationDraft): DestinationDraft => ({ id, name, version, instructions, status_url });

function Destinations({ rows, product, again, locked }: { rows: Destination[]; product: string; again: () => void; locked: boolean }) {
  const { visible, pager } = usePagination(rows);
  const [removing, setRemoving] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);
  const [draft, setDraft] = useState<DestinationDraft | null>(null);
  const [initial, setInitial] = useState(blank);
  const [known, setKnown] = useState<Set<string>>(new Set());
  const [conflict, setConflict] = useState(false);
  const current = draft && (draft.id
    ? rows.find((row) => row.id === draft.id)
    : rows.find((row) => !known.has(row.id) && (!draft.name.trim() || row.name.toLowerCase() === draft.name.trim().toLowerCase())));
  const deleted = !!draft?.id && !current;
  useSourceDropHold(!!draft && fields.some(key => draft[key] !== initial[key]));
  useDeliveryContext(locked ? null : product, deleted ? null : draft);

  function open(next: DestinationDraft | null) {
    setDraft(next);
    setInitial(next ?? blank);
    setKnown(new Set(rows.map((row) => row.id)));
    setConflict(false);
    setRemoving(null);
    setError("");
    setStatus("");
  }

  // An agent or another window can save while this form is open. Ignore health
  // refreshes, adopt the saved fields, and keep only the owner's unsaved edits.
  useLayoutEffect(() => {
    if (!draft || busy) return;
    const edits = fields.filter((key) => draft[key] !== initial[key]);
    if (deleted) {
      if (!edits.length) open(null);
      return;
    }
    if (!current || (current.id === initial.id && fields.every((key) => current[key] === initial[key]))) return;
    const pending = edits.filter((key) => draft[key].trim() !== current[key]);
    if (!pending.length) {
      open(null);
      setStatus(current.name + " saved.");
      return;
    }
    const merged = values(current);
    for (const key of pending) merged[key] = draft[key];
    setConflict(conflict || pending.some((key) => initial[key] !== current[key]));
    setInitial(values(current));
    setDraft(merged);
    setError("");
  }, [draft, busy, current, initial, deleted]);

  async function write(remove?: Destination) {
    if (locked || busy || conflict || deleted) return;
    setError("");
    setBusy(true);
    try {
      if (remove) {
        await change("destination/delete", { product, id: remove.id });
        open(null);
        setStatus(remove.name + " removed from tracking.");
      } else if (draft) {
        await change("destination/save", {
          product, id: draft.id, name: draft.name.trim(), version: draft.version.trim(),
          instructions: draft.instructions.trim(), status_url: draft.status_url.trim(),
        });
        open(null);
        setStatus(draft.name.trim() + " saved.");
      }
      again();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div class="agentProfiles destinationSettings">
      <div class="deliveryHead">
        <h2>Production destinations</h2>
        {!locked && (
          <div class="tools">
            {!draft && <button class="btn sm" type="button" disabled={busy} onClick={() => open(blank)}>+ Add destination</button>}
            <Tell class="btn sm">Ask Provost Agent</Tell>
          </div>
        )}
      </div>
      <p>Each destination follows verified main unless you pin a commit. Saving a destination does not deploy it.</p>
      {draft && !locked && (
        <form class="profileForm" aria-label={draft.id ? "Edit destination" : "New destination"} onSubmit={(event) => { event.preventDefault(); void write(); }}>
          <h2>{draft.id ? "Edit destination" : "New destination"}</h2>
          <div class="profileFields">
            <label>Name
              <input class="in" required autoComplete="off" value={draft.name} placeholder="Acme Europe" disabled={busy}
                onInput={(event) => setDraft({ ...draft, name: event.currentTarget.value })} />
            </label>
            <label>Pin to commit (optional)
              <input class="in" autoComplete="off" value={draft.version} placeholder="Follow verified main" spellcheck={false} disabled={busy}
                onInput={(event) => setDraft({ ...draft, version: event.currentTarget.value })} />
            </label>
            <label class="destinationInstructions">Status URL (optional)
              <input class="in" type="url" autoComplete="off" value={draft.status_url} placeholder="https://example.com/status" spellcheck={false} disabled={busy}
                onInput={(event) => setDraft({ ...draft, status_url: event.currentTarget.value })} />
              <span class="fine">Use HTTPS or local HTTP. Provost reads <code>commit</code> and <code>healthy</code> from JSON. Leave blank for agent or CI reports.</span>
            </label>
            <label class="destinationInstructions">Instructions for agents (optional)
              <textarea class="in" value={draft.instructions} rows={3} placeholder="Where this runs and how to verify it" disabled={busy}
                onInput={(event) => setDraft({ ...draft, instructions: event.currentTarget.value })} />
            </label>
          </div>
          <p class="fine">To pin a version, paste its full Git commit hash. Keep credentials out of these settings.</p>
          {deleted ? <p role="status">This destination was removed. Your unsaved edits are still shown here.</p>
            : conflict && (
              <div class="tools" role="status">
                <span>The saved destination changed while you were editing. The form still shows your edits.</span>
                <button class="btn sm" type="button" onClick={() => setConflict(false)}>Keep my edits</button>
                <button class="btn sm" type="button" onClick={() => open(initial)}>Use saved version</button>
              </div>
            )}
          <div class="tools">
            <button class="btn" type="submit" disabled={busy || conflict || deleted || !draft.name.trim()}>Save</button>
            <button class="btn" type="button" disabled={busy} onClick={() => open(null)}>Cancel</button>
          </div>
        </form>
      )}
      {error && <p class="err" role="alert">{error}</p>}
      {!draft && status && <p class="profileNotice" role="status">{status}</p>}
      {!rows.length ? <p>No destinations tracked.</p> : (
        <ul class="profileList" aria-label="Production destinations">
          {visible.map((row) => (
            <li key={row.id}>
              <div class="profileDetails">
                <b>{row.name}</b>
                {row.version ? <code title={row.version}>Pinned · {row.version.slice(0, 8)}</code> : <span>Verified main</span>}
              </div>
              {!draft && !locked && (
                <div class="tools">
                  {removing === row.id ? (
                    <>
                      <span>Stop tracking {row.name}?</span>
                      <button class="btn sm" type="button" disabled={busy} onClick={() => void write(row)}>Yes, delete</button>
                      <button class="btn sm" type="button" disabled={busy} onClick={() => open(null)}>Cancel</button>
                    </>
                  ) : (
                    <>
                      <button class="btn sm" type="button" aria-label={"Edit " + row.name} disabled={busy}
                        onClick={() => open(values(row))}>Edit</button>
                      <button class="btn sm" type="button" aria-label={"Delete " + row.name} disabled={busy} onClick={() => { open(null); setRemoving(row.id); }}>Delete</button>
                    </>
                  )}
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
      {pager}
    </div>
  );
}

export function DeliverySettings({ page, base, again, locked }: { page: ProductPage; base: string; again: () => void; locked: boolean }) {
  const d = page.delivery;
  const product = page.thing.id;
  return (
    <div class="deliveryDetail">
      <div class="overviewHead">
        <h1>Delivery</h1>
        <div class="tools">
          <a class="btn sm" href={productTab(base, "settings")}>Back to Settings</a>
          <a class="btn sm" href={productTab(base, "production")}>Production</a>
        </div>
      </div>
      {!d?.destinations ? <p>Restart with the updated kernel to configure delivery.</p> : !d.primary ? (
        <a class="btn" href={productTab("/p/" + encodeURIComponent(product), "delivery")}>Open delivery settings on the main line</a>
      ) : (
        <>
          <MainUpdates key={String(d.automatic)} d={d} product={product} again={again} locked={locked} />
          <Destinations rows={d.destinations} product={product} again={again} locked={locked} />
        </>
      )}
    </div>
  );
}
