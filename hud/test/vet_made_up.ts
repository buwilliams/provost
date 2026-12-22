// Made-up changes for the tests of what changed and of the window on DEV. Nothing here names a real product.

import type { ChangeRow, Changed, Dev, ThingLink } from "../src/api";
import { frame, LANTERN, PRODUCTS, T0 } from "./frame_made_up";

export const FEA8_LINK: ThingLink = { kind: "feature", id: "FEA-8", name: "Comments on a shared book", href: "/p/lantern/f/FEA-8" };
export const FEA9_LINK: ThingLink = { kind: "feature", id: "FEA-9", name: "Invite a reader by name", href: "/p/lantern/f/FEA-9" };
export const TSK7_LINK: ThingLink = { kind: "task", id: "TSK-7", name: "Show who wrote a comment", href: "/p/lantern/t/TSK-7" };
export const REL2_LINK: ThingLink = { kind: "release", id: "REL-2", name: "Shelves", href: "/p/lantern/r/REL-2" };

export const NO_DEV: Dev = { state: "no_dev", address: null, commit: null, short: null, asked_ms: null, said: null };
export const BEHIND: Dev = { state: "behind", address: "http://dev.test:8792", commit: "9b1d3e5a7c2044d1a0c6f3b2e8d7a5c4b3a29180", short: "9b1d3e5", asked_ms: T0, said: null };

/** A commit on the landing branch: seen and not vetted unless said otherwise. */
export function commit(hex: string, over: Partial<ChangeRow> = {}): ChangeRow {
  return {
    id: "c-" + hex,
    kind: "commit",
    at_ms: T0 - 3600000,
    title: "Commit " + hex,
    by: "builder",
    run: "RUN-5",
    run_href: "/p/lantern/run/RUN-5",
    features: [FEA8_LINK],
    tasks: [TSK7_LINK],
    thing: null,
    commit: { name: hex.padEnd(40, "0"), short: hex.slice(0, 7) },
    doc: null,
    moved: [],
    dev: "on_dev",
    seen_ms: T0 - 60000,
    vetted_ms: null,
    has_difference: true,
    href: "/p/lantern/changed?change=c-" + hex,
    variation: null,
    ...over,
  };
}

/** A change to the structure or to a document: under "The project management". */
export function managed(id: string, over: Partial<ChangeRow> = {}): ChangeRow {
  return {
    id,
    kind: id.startsWith("d-") ? "document" : "thing",
    at_ms: T0 - 7200000,
    title: id.startsWith("d-") ? "features/FEA-9/spec.md" : "Shelves",
    by: "Provost",
    run: null,
    run_href: null,
    features: id.startsWith("d-") ? [FEA9_LINK] : [],
    tasks: [],
    thing: id.startsWith("d-") ? FEA9_LINK : REL2_LINK,
    commit: null,
    doc: id.startsWith("d-") ? { name: "features/FEA-9/spec.md", revision: 3 } : null,
    moved: id.startsWith("d-") ? [] : [{ field: "due", from: "2026-03-27", to: "2026-03-30" }],
    dev: null,
    seen_ms: T0 - 60000,
    vetted_ms: null,
    has_difference: id.startsWith("d-"),
    href: "/p/lantern/changed?change=" + id,
    variation: null,
    ...over,
  };
}

export function changedRead(product: ChangeRow[], management: ChangeRow[], over: Partial<Changed> = {}): Changed {
  const all = [...product, ...management];
  return {
    frame: frame([PRODUCTS, LANTERN], { dev: over.dev ?? NO_DEV }),
    line: 1,
    counts: { total: all.length, not_seen: all.filter((row) => row.seen_ms === null).length, not_vetted: all.filter((row) => row.vetted_ms === null).length },
    dev: NO_DEV,
    groups: [
      { key: "product", changes: product },
      { key: "management", changes: management },
    ],
    ...over,
  };
}
