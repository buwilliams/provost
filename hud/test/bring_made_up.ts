// Made-up data for a Product started from a spec or brought in: Thimble, an invented recipe box in an older shape.

import type { AskRow, Bring, PlaceAt } from "../src/api";
import { banner, frame, PRODUCTS, T0 } from "./frame_made_up";
import { ask, productPlace } from "./pages_made_up";

export const WORDS = "It is in the folder ../thimble. Bring it in as it stands, and tell me what is done and what is left.";

export const JUDGED: AskRow = ask(1, {
  kind: "judged",
  question: "NOTES.md has a line with no number. Is it a Feature?",
  default: "It is left out.",
  ran_on_default: true,
  thing: null,
  href: "/p/thimble/needs/ASK-1",
});
export const REMOTE: AskRow = ask(2, { kind: "remote", question: "Thimble is on this machine only. Where is its remote?", default: null, holds: false, his_alone: true, thing: null, href: "/p/thimble/needs/ASK-2" });

export function bring(over: Partial<Bring> = {}): Bring {
  return {
    from: "repository",
    where: "../thimble",
    words: WORDS,
    say: "SAY-1",
    state: "to_vet",
    since_ms: T0,
    reason: null,
    study: { run: "RUN-1", href: "/p/thimble/run/RUN-1", state: "finished" },
    formalize: { run: "RUN-2", href: "/p/thimble/run/RUN-2", state: "finished" },
    brought: { change: 3, commit: "4c1d9e07a2b35f6e8d90c1a2b3c4d5e6f7a8b9c0", short: "4c1d9e0", outcomes: 1, releases: 1, features: 4, tasks: 2, documents: 2 },
    judged_doc: "way/how-it-works-today.md",
    asks: [REMOTE],
    counts: [
      { what: "Features done", its: 3, provosts: 2, differs: true },
      { what: "Features with a number", its: 4, provosts: 4, differs: false },
    ],
    found: [
      { name: "way/working.md", revision: 1, bytes: 446 },
      { name: "way/numbering.md", revision: 1, bytes: 255 },
    ],
    vetted_ms: null,
    one_machine: true,
    branch: "main",
    apart_from: null,
    branch_made: false,
    halted: false,
    halted_from_start: false,
    runs_cents: 0,
    ready: [],
    ...over,
  };
}

/** Thimble's own page, as `place` gives it, with what Provost is doing with it. */
export function thimblePlace(with_: Bring | null, stored = false): PlaceAt<"product"> {
  const base = productPlace({ thing: { id: "thimble", name: "Thimble", text: "A made-up recipe box.", remote: null, main_branch: "main" }, outcomes: [], releases: [], features: [], bring: with_ });
  const record = stored ? banner().record : { ...banner().record, state: "no_remote" as const, pushed_change: null, pushed_ms: null };
  const b = banner({ product: { id: "thimble", name: "Thimble", href: "/p/thimble", paused: false, halted: false, running: 0 }, needs: { open: 1, holding: 0, href: "/p/thimble/needs" }, record });
  return { ...base, frame: frame([PRODUCTS, { stop: "product", id: "thimble", name: "Thimble", href: "/p/thimble" }], { banner: b }) };
}
