import { useState } from "preact/hooks";
import { change, type Compared, type LineRow, type MainPreview, type MadeVariation } from "../api";
import { actsOf, DevSlot, PutNotHere, SaidLine, type Said } from "../parts/lines";
import { money } from "../format";
import { holdPageRefresh } from "../live";
import { lineLabel } from "./workspaceTabs";

type Review = { line: LineRow; preview?: MainPreview; work?: "Pause" | "Resume" };
export function VariationManager({
  data,
  put,
  again,
  select,
  compare: canCompare,
  removed,
  hasDraft,
}: {
  data: Compared;
  compare: boolean;
  put: number | null;
  again(): void;
  select(line: LineRow, compare: boolean): void;
  removed(line: LineRow): void;
  hasDraft(n: number): boolean;
}) {
  const { frame, compare } = data;
  const [adding, add] = useState(false);
  const [name, rename] = useState("");
  const [review, ask] = useState<Review>();
  const [typed, type] = useState("");
  const [busy, wait] = useState(false);
  const [failure, warn] = useState("");
  const [said, say] = useState<Said | null>(null);
  const acts = actsOf(frame, put, say, again)!;
  const { id: product } = acts.product;
  const current = frame.in_view;
  const cap = frame.banner?.product_cap;
  const title = (line: Pick<LineRow, "main" | "letter">) => lineLabel(line) || "main";
  async function run(work: () => Promise<void>) {
    if (busy) return;
    wait(true);
    warn("");
    try {
      await work();
    } catch (error) {
      warn(error instanceof Error ? error.message : String(error));
    } finally {
      wait(false);
    }
  }
  function update(
    command: string,
    body: { variation: number; state?: string; name?: string; revision?: number },
    done?: () => void,
  ) {
    void run(async () => {
      const release = command === "delete" && body.variation === frame.line ? holdPageRefresh() : undefined;
      try {
        await change(command, { product, ...body });
      } catch (error) {
        if (release) again();
        throw error;
      } finally {
        release?.();
      }
      ask(undefined);
      done?.();
      if (!release) again();
    });
  }
  const canEdit = !acts.locked;
  return (
    <article class="wsVersions">
      <header>
        <h1>Variations</h1>
        {canEdit && (
          <button
            class="btn newvar"
            type="button"
            aria-expanded={adding}
            disabled={busy}
            onClick={() => {
              add(!adding);
              ask(undefined);
            }}
          >
            Create Variation
          </button>
        )}
      </header>
      {failure && (
        <p role="alert" class="err">
          {failure}
        </p>
      )}
      {adding && (
        <form
          class="newv wsReview"
          onSubmit={e => {
            e.preventDefault();
            void run(async () => {
              const result = await change<MadeVariation>("make", {
                product,
                line: frame.line,
                kind: "variation",
                name: name.trim(),
              });
              add(false);
              rename("");
              select(result.thing, false);
            });
          }}
        >
          <label>
            Variation name
            <input required disabled={busy} value={name} onInput={e => rename(e.currentTarget.value)} />
          </label>
          <p>
            Copy the saved specifications, records, Sources and implementation from{" "}
            <strong>{current ? title(current) : "main"}</strong>. The new Variation starts paused. Its work shares the Product
            budget.
          </p>
          {hasDraft(frame.line) && <p role="status">Unsaved edits will stay in the original.</p>}
          <button class="btn p" disabled={busy || !name.trim()}>
            Create and switch
          </button>
          <button type="button" class="btn" disabled={busy} onClick={() => add(false)}>
            Cancel
          </button>
        </form>
      )}
      <SaidLine said={said} acts={acts} />
      <PutNotHere lines={compare.columns.map(c => c.line)} put={put} />
      {compare.columns.map(({ line, differs, can_delete, can_choose, ready_tasks, eligible_features }) => {
        const variation = line.n;
        const active = frame.line === variation;
        const paused = line.state === "set_aside";
        const target = review?.line.n === variation ? review : undefined;
        const preview = target?.preview;
        const work = paused ? "Resume" : "Pause";
        const confirm = line.letter || String(line.n);
        return (
          <section class="wsVariation" data-line={variation} key={variation} aria-current={active}>
            <h2>
              {title(line)} {active && <small>Selected</small>}
            </h2>
            <p>
              {paused ? "Paused" : line.running ? line.running + " running" : line.state === "landed" ? "Landed" : "Enabled"}
              {line.made_from && " · Copied from " + title(line.made_from) + " at change " + line.made_from.change}
            </p>
            {line.words && line.words !== line.letter && <p>{line.words}</p>}
            {differs && (
              <details>
                <summary>
                  {differs.documents.length} changed documents · {differs.things.length} changed records
                </summary>
                {differs.documents.map(doc => (
                  <p key={doc}>{doc}</p>
                ))}
                {differs.things.map(row => (
                  <p key={row.id}>
                    {row.id} · {row.name}
                  </p>
                ))}
              </details>
            )}
            <div class="wsLinks">
              {!active && (
                <>
                  <button disabled={busy} onClick={() => select(line, false)}>
                    Switch
                  </button>
                  {canCompare && (
                    <button disabled={busy} onClick={() => select(line, true)}>
                      Compare
                    </button>
                  )}
                </>
              )}
              {canEdit && (paused || line.state === "live") && (
                <button
                  disabled={busy}
                  onClick={() => {
                    add(false);
                    ask({ line, work });
                  }}
                >
                  {work}
                </button>
              )}
              {canEdit && !line.main && (
                <>
                  {can_choose && (
                    <button
                      disabled={busy}
                      onClick={() =>
                        void run(async () => {
                          add(false);
                          const preview = await change<MainPreview>("main", { product, variation, preview: true });
                          ask({ line, preview });
                        })
                      }
                    >
                      Make main
                    </button>
                  )}
                  {can_delete && (
                    <button
                      disabled={busy}
                      onClick={() => {
                        type("");
                        add(false);
                        ask({ line });
                      }}
                    >
                      Delete
                    </button>
                  )}
                </>
              )}
            </div>
            {target && (
              <div class="wsReview">
                {target.work ? (
                  <>
                    {target.work !== work ? (
                      <p>Work state has changed. Review the current state before continuing.</p>
                    ) : paused ? (
                      <>
                        <h3>Resume {title(line)}?</h3>
                        {eligible_features !== undefined && (
                          <p>
                            {eligible_features} eligible Features · {ready_tasks} ready Tasks before Product limits.
                          </p>
                        )}
                        <p>
                          Agents can start automatically and use credits. All Variations share the Product budget.
                          {cap && " " + money(cap.room_cents) + " remaining of " + money(cap.cap_cents) + "."}
                        </p>
                        {(frame.banner?.product.paused || frame.banner?.product.halted) && <p>Product work is still paused.</p>}
                        <button class="btn p" disabled={busy} onClick={() => update("change", { variation, state: "live" })}>
                          Confirm resume
                        </button>
                      </>
                    ) : (
                      <>
                        <h3>Pause {title(line)}?</h3>
                        <p>Stop active Runs and take this Variation off DEV. Other Variations keep working.</p>
                        <button class="btn p" disabled={busy} onClick={() => update("drop", { variation })}>
                          Confirm pause
                        </button>
                      </>
                    )}
                  </>
                ) : preview ? (
                  <>
                    <h3>Make {preview.title} main?</h3>
                    <p>
                      The previous main and other Variations keep their files and work state.
                      {preview.others?.length
                        ? " Other copies include " + preview.others.map(l => l.letter || "Original").join(", ") + "."
                        : ""}
                    </p>
                    <p>
                      {preview.running} running · {preview.landings_not_in_it ?? "Unknown number of"} main updates missing
                    </p>
                    {preview.changes?.map((text, i) => (
                      <p key={i}>{text}</p>
                    ))}
                    <p>DEV · {preview.dev.replaceAll("_", " ")}. Git main and Production have separate delivery controls.</p>
                    <button
                      class="btn p"
                      disabled={busy || preview.revision === undefined}
                      onClick={() => update("main", { variation, revision: preview.revision })}
                    >
                      Confirm make main
                    </button>
                  </>
                ) : (
                  <>
                    {hasDraft(variation) ? (
                      <p>Save or discard the open drafts in this Variation before deleting it.</p>
                    ) : (
                      <label>
                        Type <strong>{confirm}</strong> to permanently delete this Variation.
                        <input value={typed} onInput={e => type(e.currentTarget.value)} />
                      </label>
                    )}
                    <button
                      class="btn"
                      disabled={busy || typed !== confirm || hasDraft(variation)}
                      onClick={() => update("delete", { variation, name: typed }, () => removed(line))}
                    >
                      Delete permanently
                    </button>
                  </>
                )}
                <button class="btn" disabled={busy} onClick={() => ask(undefined)}>
                  Cancel
                </button>
              </div>
            )}
            {line.dev && (
              <div data-variation-dev>
                <DevSlot line={line} acts={acts} />
              </div>
            )}
          </section>
        );
      })}
    </article>
  );
}
