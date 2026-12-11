// Made-up answers for the tests of the Product's Deploy tab: where the three bars of the made-up Lantern stand.
// Nothing here is real, and no check was ever run for it.

import type { BarCheck, BarMark, BarName, Deploy, DeployBar, DeployPass } from "../src/api";
import { T0 } from "./frame_made_up";

export const NEWEST = "4f2a91c07b3e5d6a7b8c9d0e1f2a3b4c5d6e7f80";
export const SERVED = "9b1d3e5a7c2044d1a0c6f3b2e8d7a5c4b3a29180";
/** A time of the same day as the frame's now (12:00): drawn as a time of day. */
export const today = (hour: number, minute: number): number => T0 - 12 * 3600000 + hour * 3600000 + minute * 60000;

const WORDS: Record<BarName, { question: string; asks: string; red: string }> = {
  main: { question: "May it join the line?", asks: "The change builds with the line, the product still starts, and the checks written for this change pass.", red: "It goes back to the agent that made it. Nothing else waits." },
  dev: { question: "May it be put where you look at it?", asks: "The main thing each Outcome is for can still be done by a person, start to finish. Small faults do not fail it.", red: "It is not put on DEV; where there is a DEV, it keeps what it serves. The failure is a Task." },
  prod: { question: "May it be released?", asks: "Everything the Product checks, run whole on one commit, passes, with its speed checks where it has them.", red: "The failures are Tasks. Only the Release waits; the work does not." },
};

export function barCheck(n: number, over: Partial<BarCheck> = {}): BarCheck {
  const check = { id: "CHK-" + n, name: "the whole suite", kind: "full" as const, speed_kind: null, outcome: null, complete: true, met: true, passed: 212, failed: 0, not_measured: 0, minutes: null, by: "the session", at_ms: today(9, 18), ...over };
  return { ...check, met: over.met ?? (check.complete && check.failed === 0 && check.not_measured === 0) };
}

/** Lantern's newest landed pass: what MAIN was last asked of. */
export const LANDED: DeployPass = { loop: "LOOP-6", feature: "FEA-9", name: "Invite a reader by name", commit: NEWEST, short: "4f2a91c0", at_ms: T0 - 20 * 3600000 - 120000, no_bar: 0 };
/** The pass that landed the commit Lantern's DEV serves. */
export const SERVED_PASS: DeployPass = { loop: "LOOP-5", feature: "FEA-8", name: "Share a list by its link", commit: SERVED, short: "9b1d3e5a", at_ms: T0 - 30 * 3600000, no_bar: 0 };

/** A bar with no check recorded against it, in Provost's default words, unless said otherwise. */
export function bar(name: BarName, standing: BarMark = "none", over: Partial<DeployBar> = {}): DeployBar {
  return { bar: name, ...WORDS[name], own: false, standing, commit: null, short: null, at_ms: null, checks: [], since: null, ...over };
}

/** A Product on which nothing is recorded: three bars with no check, nothing landed, no DEV address, no variation, no machine. */
export function emptyDeploy(over: Partial<Deploy> = {}): Deploy {
  return { line: { n: 1, main: true, branch: "main", apart_from: null }, bars: [bar("main"), bar("dev"), bar("prod")], landed: null, dev: null, not_on_dev: null, marks: [], machines: [], ...over };
}

/** Lantern's main line: MAIN passes, DEV passes on the commit DEV serves, PROD is red in its own words; DEV is one commit behind. */
export function lanternDeploy(over: Partial<Deploy> = {}): Deploy {
  const jobs = [
    barCheck(11, { name: "Read a list with no connection", kind: "step", outcome: "OUT-3", passed: 2 }),
    barCheck(10, { name: "Share a list by its link", kind: "step", outcome: "OUT-2", passed: 3, at_ms: today(9, 16) }),
    barCheck(9, { name: "Add a book and mark it read", kind: "step", outcome: "OUT-1", passed: 4, at_ms: today(9, 14) }),
  ];
  return emptyDeploy({
    bars: [
      bar("main", "pass", { commit: NEWEST, short: "4f2a91c0", at_ms: T0 - 20 * 3600000, checks: [barCheck(8, { by: "builder", minutes: 4, at_ms: T0 - 20 * 3600000 })], pass: LANDED, since: 0 }),
      bar("dev", "pass", { commit: SERVED, short: "9b1d3e5a", at_ms: today(9, 18), checks: jobs, since: 1 }),
      bar("prod", "red", {
        asks: "Every test, the two speed checks, and the night-mode walk on a phone.",
        red: "",
        own: true,
        commit: SERVED,
        short: "9b1d3e5a",
        at_ms: today(10, 40),
        checks: [barCheck(14, { name: "Screens under a second", kind: "speed", speed_kind: "screens", passed: 16, failed: 4, at_ms: today(10, 40) }), barCheck(13, { name: "Everything Lantern checks", passed: 209, failed: 3, minutes: 38, at_ms: today(10, 38) })],
        since: 1,
      }),
    ],
    landed: LANDED,
    coming: [],
    no_bar: 7,
    dev: { state: "behind", address: "https://lantern-dev.test/", commit: SERVED, short: "9b1d3e5a", asked_ms: today(11, 59), said: null, since_ms: today(9, 20), pass: null, asked: true },
    not_on_dev: { commits: 1 },
    marks: [{ line: 2, main: "pass", dev: "none", prod: "none" }],
    machines: [
      { name: "preview-1", what: "serves the pages for the DEV jobs", host: "made-up-host", up: true, hour_cents: 9, from_ms: T0 - 2 * 86400000 - 3 * 3600000, to_ms: null, cents: 459, claimed: true },
      { name: "build-1", what: "builds and runs the whole check", host: "made-up-host", up: false, hour_cents: 42, from_ms: null, to_ms: T0 - 86400000 + 2 * 3600000, cents: 252, claimed: true },
    ],
    ...over,
  });
}
