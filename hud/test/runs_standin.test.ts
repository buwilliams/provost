// @vitest-environment node
// The stand-in kernel's runs of one thing, over HTTP, as the kernel has them: a Task's, a Feature's (the sessions
// that had a pass over it, ended ones too, the runs of the jobs recorded on it and the terminals opened at it),
// and an Outcome's or a Release's (those of its Features and their Tasks). The Runs tab of each level reads this.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { RunRow } from "../src/api";

const HUD = join(dirname(fileURLToPath(import.meta.url)), "..");
let kernel: ChildProcess;
let base = "";
let keys = 0;

function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const probe = net.createServer();
    probe.on("error", reject);
    probe.listen(0, "127.0.0.1", () => {
      const address = probe.address();
      probe.close(() => (address !== null && typeof address === "object" ? resolve(address.port) : reject(new Error("no port was given"))));
    });
  });
}

beforeAll(async () => {
  const port = await freePort();
  base = "http://127.0.0.1:" + port;
  kernel = await new Promise<ChildProcess>((resolve, reject) => {
    const child = spawn(process.execPath, [join(HUD, "dev", "fake-kernel.mjs")], { env: { ...process.env, FAKE_PORT: String(port) }, stdio: ["ignore", "pipe", "pipe"] });
    let said = "";
    child.stdout!.on("data", (chunk: Buffer) => {
      said += chunk.toString("utf8");
      if (said.includes("serves the HUD")) resolve(child);
    });
    child.stderr!.on("data", (chunk: Buffer) => (said += chunk.toString("utf8")));
    child.on("error", reject);
    child.on("exit", (code) => reject(new Error("the stand-in kernel stopped (" + code + "): " + said)));
  });
});
afterAll(() => {
  kernel?.kill("SIGTERM");
});

type Runs = { frame: unknown; runs: RunRow[]; more: boolean };
type Refused = { error: { code: string; message: string; detail?: { field?: string } } };

async function runs(query: string): Promise<Runs> {
  const answer = await fetch(base + "/api/runs?" + query);
  expect(answer.status, query).toBe(200);
  return (await answer.json()) as Runs;
}
const ids = async (query: string) => (await runs(query)).runs.map((row) => row.id);

async function refused(query: string): Promise<{ status: number; body: Refused }> {
  const answer = await fetch(base + "/api/runs?" + query);
  return { status: answer.status, body: (await answer.json()) as Refused };
}

async function post(path: string, body: object): Promise<number> {
  const answer = await fetch(base + "/api/" + path, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "runs-" + ++keys }, body: JSON.stringify(body) });
  await answer.text();
  return answer.status;
}

describe("the stand-in's runs of one thing, before anything is changed", () => {
  it("a Task's are the run that works it", async () => {
    expect(await ids("product=lantern&thing=TSK-16")).toEqual(["RUN-8"]);
    expect(await ids("product=lantern&thing=TSK-9")).toEqual([]);
  });

  it("a Feature's are the sessions with a pass over it on any line, the run of a job recorded on it, and the terminal opened at it", async () => {
    // RUN-10 is his terminal at FEA-9, RUN-8 works TSK-16 (a job on FEA-9), RUN-7 and RUN-6 (a variation's) have an agent at it.
    expect(await ids("product=lantern&thing=FEA-9")).toEqual(["RUN-10", "RUN-8", "RUN-7", "RUN-6"]);
    expect(await ids("product=lantern&thing=FEA-10")).toEqual(["RUN-7"]);
    expect(await ids("product=lantern&thing=FEA-9&line=1")).toEqual(["RUN-10", "RUN-8", "RUN-7"]);
    expect(await ids("product=lantern&thing=FEA-9&kind=coordinating")).toEqual(["RUN-7", "RUN-6"]);
  });

  it("a Feature's ended runs are listed too: the sessions that had a pass over it", async () => {
    expect(await ids("product=lantern&thing=FEA-8")).toEqual(["RUN-5", "RUN-3"]);
    expect(await ids("product=lantern&thing=FEA-8&state=ended")).toEqual(["RUN-5", "RUN-3"]);
    expect(await ids("product=lantern&thing=FEA-8&state=live")).toEqual([]);
    // The row of an ended session still goes out with no Features: it has no pass open.
    const rows = (await runs("product=lantern&thing=FEA-8")).runs;
    expect(rows.every((row) => row.state === "finished" && (row.features ?? []).length === 0)).toBe(true);
  });

  it("an Outcome's are those of its Features and their Tasks", async () => {
    const place = (await (await fetch(base + "/api/place?product=lantern")).json()) as { page: { features: { id: string; outcome: string | null }[] } };
    const of = place.page.features.filter((feature) => feature.outcome === "OUT-2").map((feature) => feature.id);
    expect(of).toEqual(expect.arrayContaining(["FEA-8", "FEA-9", "FEA-10"]));
    const whole = await ids("product=lantern&thing=OUT-2");
    expect(whole).toEqual(["RUN-10", "RUN-8", "RUN-7", "RUN-6", "RUN-5", "RUN-3"]);
    // One read for the Outcome gives what one read for each of its Features gives together.
    const each = new Set<string>();
    for (const feature of of) for (const id of await ids("product=lantern&thing=" + feature)) each.add(id);
    expect([...each].sort()).toEqual([...whole].sort());
    // An Outcome none of whose Features has had a run has none.
    expect(await ids("product=lantern&thing=OUT-1")).toEqual([]);
  });

  it("a Release's are those of its Features and their Tasks", async () => {
    expect(await ids("product=lantern&thing=REL-2")).toEqual(["RUN-10", "RUN-8", "RUN-7", "RUN-6", "RUN-5", "RUN-3"]);
    expect(await ids("product=lantern&thing=REL-1")).toEqual([]);
    expect(await ids("product=lantern&thing=REL-2&state=live")).toEqual(["RUN-10", "RUN-8", "RUN-7", "RUN-6"]);
  });

  it("the next page of a thing's runs is asked for with before, and more says when there is one", async () => {
    const first = await runs("product=lantern&thing=REL-2&limit=4");
    expect(first.runs.map((row) => row.id)).toEqual(["RUN-10", "RUN-8", "RUN-7", "RUN-6"]);
    expect(first.more).toBe(true);
    const next = await runs("product=lantern&thing=REL-2&limit=4&before=RUN-6");
    expect(next.runs.map((row) => row.id)).toEqual(["RUN-5", "RUN-3"]);
    expect(next.more).toBe(false);
  });

  it("each row is the contract's, whatever thing it was asked for", async () => {
    const whole = (await runs("product=lantern")).runs;
    for (const row of (await runs("product=lantern&thing=OUT-2")).runs) expect(row).toEqual(whole.find((other) => other.id === row.id));
  });

  it("a thing that is not there, and one that is no Outcome, Release, Feature or Task, are refused in the kernel's words", async () => {
    for (const thing of ["OUT-99", "REL-99", "FEA-99", "TSK-99"]) {
      const answer = await refused("product=lantern&thing=" + thing);
      expect(answer.status, thing).toBe(404);
      expect(answer.body.error.code).toBe("not_found");
    }
    const other = await refused("product=lantern&thing=RUN-7");
    expect(other.status).toBe(400);
    expect(other.body.error).toMatchObject({ code: "invalid", message: '"RUN-7" is not an Outcome, a Release, a Feature or a Task', detail: { field: "thing" } });
    const none = await refused("thing=FEA-9");
    expect(none.status).toBe(400);
    expect(none.body.error).toMatchObject({ code: "invalid", detail: { field: "thing" } });
  });

  it("the Product's own runs are as they were", async () => {
    expect(await ids("product=lantern")).toEqual(["RUN-10", "RUN-9", "RUN-8", "RUN-7", "RUN-6", "RUN-5", "RUN-4", "RUN-3", "RUN-2"]);
  });
});

describe("the stand-in's runs of one thing, after a run ends", () => {
  it("a session that is halted stays among the runs of the Features it had an agent at, and of their Outcome and Release", async () => {
    expect(await post("halt", { product: "lantern", run: "RUN-7" })).toBe(200);
    expect(await ids("product=lantern&thing=FEA-10")).toEqual(["RUN-7"]);
    expect(await ids("product=lantern&thing=FEA-10&state=live")).toEqual([]);
    expect(await ids("product=lantern&thing=FEA-9&state=ended")).toEqual(["RUN-7"]);
    expect(await ids("product=lantern&thing=OUT-2&state=ended")).toEqual(["RUN-7", "RUN-5", "RUN-3"]);
    expect(await ids("product=lantern&thing=REL-2&state=ended")).toEqual(["RUN-7", "RUN-5", "RUN-3"]);
    const row = (await runs("product=lantern&thing=FEA-10")).runs[0]!;
    expect(row.state).toBe("stopped");
    expect(row.features ?? []).toEqual([]);
  });
});

describe("the stand-in's banner says where the work is stopped (`banner.stopped`), true of the place read", () => {
  type Stopped = { what: string; thing: { id: string } | null; since_ms: number | null; from_start?: boolean; also?: string };
  async function stoppedAt(query: string): Promise<Stopped | null> {
    const answer = await fetch(base + "/api/place?" + query);
    expect(answer.status, query).toBe(200);
    const body = (await answer.json()) as { frame: { banner: { stopped?: Stopped } } };
    return body.frame.banner.stopped ?? null;
  }

  it("nothing while the work goes; a Feature the agents parked, at that Feature alone", async () => {
    expect(await post("resume", { product: "lantern" })).toBe(200);
    expect(await stoppedAt("product=lantern")).toBeNull();
    expect(await stoppedAt("product=lantern&thing=FEA-8")).toBeNull();
    const parked = (await stoppedAt("product=lantern&thing=FEA-12"))!;
    expect([parked.what, parked.thing?.id, parked.since_ms]).toEqual(["parked", "FEA-12", null]);
  });

  it("his pause at every place of the Product, with what else stops that place beside it; gone at his Resume", async () => {
    expect(await post("pause", { product: "lantern" })).toBe(200);
    const paused = (await stoppedAt("product=lantern"))!;
    expect([paused.what, paused.thing, typeof paused.since_ms, paused.also]).toEqual(["paused", null, "number", undefined]);
    expect((await stoppedAt("product=lantern&thing=FEA-12"))!.also).toBe("parked");
    expect(await post("resume", { product: "lantern" })).toBe(200);
    expect(await stoppedAt("product=lantern")).toBeNull();
  });
});
