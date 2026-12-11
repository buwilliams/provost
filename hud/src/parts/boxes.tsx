// Plain boxes for his limits: each shows the figure that stands, and a press posts only the boxes he changed.
// The boxes refuse nothing themselves: what he typed goes to the kernel, and the kernel's refusal is shown at the box it names.

import { useState } from "preact/hooks";
import { ApiError, change } from "../api";
import type { Cents } from "../api";

export interface Refused {
  words: string;
  /** The field the kernel's refusal names, when it names one. */
  field: string | null;
}

export function refusalOf(error: unknown): Refused {
  if (error instanceof ApiError) {
    const field = error.detail["field"];
    return { words: error.message, field: typeof field === "string" ? field : null };
  }
  return { words: error instanceof Error ? error.message : String(error), field: null };
}

/** Whole cents as dollars for a box: "5.00". */
export function dollars(cents: Cents): string {
  return (cents / 100).toFixed(2);
}

/** What he typed as a whole number; anything else goes to the kernel as he typed it, for the kernel to refuse. */
export function asNumber(text: string): number | string {
  const t = text.trim();
  return /^\d+$/.test(t) && Number.isSafeInteger(Number(t)) ? Number(t) : t;
}

/** What he typed in dollars as whole cents ("5", "5.5", "1,000.25"); anything else goes to the kernel as he typed it. */
export function asCents(text: string): number | string {
  const t = text.trim();
  const found = /^\$?\s*(\d{1,3}(?:,\d{3})+|\d+)(?:\.(\d{1,2}))?$/.exec(t);
  if (found === null) return t;
  const cents = Number(found[1]!.replace(/,/g, "")) * 100 + Number((found[2] ?? "").padEnd(2, "0"));
  return Number.isSafeInteger(cents) ? cents : t;
}

export interface Box {
  /** The field of the command's body this box gives. */
  field: string;
  label: string;
  /** The figure that stands, as the box shows it. */
  was: string;
  /** After the box: "minutes", "MB". */
  unit?: string;
  /** Before the box: "$". */
  lead?: string;
  read: (text: string) => number | string;
}

/**
 * A row of boxes and one button. A press posts `base` with the fields he changed and no other; with none changed it posts nothing.
 * A box he has not touched follows the figure that stands, so a change made elsewhere is seen and is not sent back as his.
 */
export function Boxes(props: { command: string; base: Record<string, unknown>; boxes: Box[]; button: string; again: () => void; disabled?: boolean }) {
  const [typed, setTyped] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<Refused | null>(null);

  const changed: Record<string, number | string> = {};
  for (const box of props.boxes) {
    const text = typed[box.field];
    if (text === undefined || text.trim() === "") continue;
    const value = box.read(text);
    if (value !== box.read(box.was)) changed[box.field] = value;
  }
  const any = Object.keys(changed).length > 0;

  async function submit(event: Event): Promise<void> {
    event.preventDefault();
    if (busy || !any) return;
    setBusy(true);
    setRefused(null);
    try {
      await change<object>(props.command, { ...props.base, ...changed });
      setTyped({});
      props.again();
    } catch (error) {
      if (error instanceof ApiError && error.code === "not_signed_in") return;
      // The kernel names the field of the command; he is shown the box's own label in its place.
      const refusal = refusalOf(error);
      const box = props.boxes.find((one) => one.field === refusal.field);
      setRefused(box !== undefined ? { ...refusal, words: refusal.words.split('"' + box.field + '"').join(box.label) } : refusal);
    } finally {
      setBusy(false);
    }
  }

  return (
    <form class="boxes" onSubmit={(e) => void submit(e)} noValidate>
      <div class="row">
        {props.boxes.map((box) => (
          <label key={box.field}>
            <span>{box.label}</span>
            {box.lead}
            <input
              class={"in" + (refused?.field === box.field ? " bad" : "")}
              type="text"
              inputMode="decimal"
              name={box.field}
              aria-label={box.label}
              aria-invalid={refused?.field === box.field}
              value={typed[box.field] ?? box.was}
              disabled={props.disabled}
              onInput={(e) => setTyped({ ...typed, [box.field]: e.currentTarget.value })}
            />
            {box.unit !== undefined && <i>{box.unit}</i>}
          </label>
        ))}
        <button class="btn sm" type="submit" disabled={busy || !any || props.disabled}>
          {props.button}
        </button>
      </div>
      {refused !== null && (
        <p class="err" role="alert">
          {refused.words}
        </p>
      )}
    </form>
  );
}
