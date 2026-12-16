// @vitest-environment node
// The Variations table uses a single read for the rows and their available actions at each level.
// Exercise the same contract against the stand-in kernel over HTTP.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { Compared, DeletedVariation, DevChanged, DevPreview, DroppedVariation, MadeVariation, MainBack, MainChosen, MainPreview, WindowOpened } from "../src/api";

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
    // The stand-in's "deploying" and "stopping" take 150 ms here.
    const child = spawn(process.execPath, [join(HUD, "dev", "fake-kernel.mjs")], { env: { ...process.env, FAKE_PORT: String(port), FAKE_DEV_MS: "150" }, stdio: ["ignore", "pipe", "pipe"] });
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

async function get<T>(path: string): Promise<T> {
  const answer = await fetch(base + "/api/" + path);
  expect(answer.status, path).toBe(200);
  return (await answer.json()) as T;
}

type Refused = { error: { code: string; message: string; detail?: { field?: string; reason?: string; lines?: number[]; line?: number } } };

async function post<T>(path: string, body: object): Promise<{ status: number; body: T; refused: Refused }> {
  const answer = await fetch(base + "/api/" + path, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "variations-" + ++keys }, body: JSON.stringify(body) });
  const read = JSON.parse(await answer.text());
  return { status: answer.status, body: read as T, refused: read as Refused };
}

const compare = (of: string | null, line?: number) => get<Compared>("place?product=lantern&compare=true" + (of !== null ? "&thing=" + of : "") + (line !== undefined ? "&line=" + line : ""));
const column = (data: Compared, n: number) => data.compare.columns.find((c) => c.line.n === n)!;
const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));

describe("the stand-in kernel's Variations read", () => {
  it("returns the Product base first, the figures for each line and links to lower levels", async () => {
    const data = await compare(null);
    expect(data.stop).toBe("product");
    expect(data.compare.of).toEqual({ kind: "product", id: "lantern", name: "Lantern", href: "/p/lantern" });
    expect(data.compare.level).toBe("product");
    expect(data.compare.columns.map((c) => c.line.n)).toEqual(data.page.lines.map((l) => l.n));
    expect(data.compare.columns.map((c) => [c.line.n, c.tries, c.can_choose])).toEqual([[1, null, false], [2, "Try the reading list as a week planner.", true]]);
    const [main, a] = data.compare.columns;
    expect(main!.differs).toBeNull();
    expect(main!.standing.level === "product" && main!.standing.velocity.value !== null).toBe(true);
    expect(a!.standing.level === "product" && a!.standing.velocity.value === null && a!.standing.pace.last === null && a!.standing.estimate.date === null).toBe(true);
    expect(data.compare.below.map((b) => [b.thing.id, b.variations, b.on_dev, b.href])).toEqual([
      ["OUT-3", 1, 0, "/p/lantern/variations?of=OUT-3"],
      ["FEA-9", 2, 1, "/p/lantern/variations?of=FEA-9"],
    ]);
  });

  it("an Outcome and a Feature: that level's figures, what differs with its links in that line, and the landed one kept", async () => {
    const out = await compare("OUT-3");
    expect(out.compare.level).toBe("outcome");
    expect(out.compare.columns.map((c) => c.standing)).toEqual([
      { level: "outcome", features_done: 0, features_total: 3, achieved: false, test: "none" },
      { level: "outcome", features_done: 1, features_total: 3, achieved: false, test: "none" },
    ]);
    expect(column(out, 3).differs!.things.map((t) => t.href)).toEqual(["/p/lantern/f/FEA-11?v=3", "/p/lantern/f/FEA-12?v=3"]);

    const fea = await compare("FEA-9");
    expect(fea.compare.level).toBe("feature");
    expect(fea.compare.below).toEqual([]);
    expect(fea.compare.columns.map((c) => [c.line.letter, c.line.dev.state, c.standing.level === "feature" ? c.standing.tasks_own : null])).toEqual([[null, "no_dev", 0], ["A", "on_dev", 1], ["B", "not_on_dev", 1]]);
    expect(column(fea, 5).differs!.commits).toBeNull();

    const landed = await compare("FEA-11");
    expect(column(landed, 6).line.state).toBe("landed");
    expect([column(landed, 6).can_choose, column(landed, 6).can_undo, column(landed, 6).can_delete]).toEqual([false, true, false]);
  });

  it("keeps a Feature's actions and links scoped to the selected Product line", async () => {
    const own = await compare("FEA-9", 4);
    expect(own.compare.columns.map(({ line }) => [line.n, line.in_view, line.href])).toEqual([
      [1, false, "/p/lantern/f/FEA-9"],
      [4, true, "/p/lantern/f/FEA-9?v=4"],
      [5, false, "/p/lantern/f/FEA-9?v=5"],
    ]);
    const other = await compare("FEA-9", 2);
    expect(other.compare.columns).toHaveLength(1);
    expect(column(other, 2)).toMatchObject({
      line: { href: "/p/lantern/f/FEA-9?v=2", in_view: true, of: { kind: "product" } },
      can_choose: false, can_bring_back: false, can_delete: false,
    });
  });

  it.each(["REL-2", "TSK-8"])("refuses comparison at %s", async (thing) => {
    const answer = await fetch(base + "/api/place?product=lantern&thing=" + thing + "&compare=true");
    expect(answer.status).toBe(400);
    expect(((await answer.json()) as Refused).error.detail).toEqual({ field: "compare" });
  });
});

describe("the stand-in kernel: his control of a variation's DEV", () => {
  it("shows the sizes with their prices and the room first, and writes nothing", async () => {
    const before = (await compare("FEA-9")).frame.change;
    const preview = (await post<DevPreview>("dev", { product: "lantern", variation: 5, preview: true })).body;
    expect(preview.preview).toBe(true);
    expect(preview.forms.map((f) => [f.name, f.month_cents, f.hour_cents, f.leaves_out])).toEqual([["like the main DEV", 6000, 9, "nothing"], ["small, sample data", 2400, 4, "your own data"]]);
    expect(preview.room).toEqual({ cap: { release: "REL-2", cap_cents: 100000, room_cents: 62050 }, enough: true });
    expect(preview.last_loop_cents).toBe(2310);
    expect(preview.refused).toBeNull();
    expect(preview.note).toContain("The host's bill is the truth.");
    expect((await compare("FEA-9")).frame.change).toBe(before);
    expect((await post<DevPreview>("dev", { product: "lantern", variation: 1, preview: true })).body.refused!.reason).toBe("main_line");
  });

  it("needs a size where there are sizes, then reads putting, on DEV, stopping, and not on DEV again", async () => {
    const none = await post<DevChanged>("dev", { product: "lantern", variation: 5 });
    expect([none.status, none.refused.error.detail]).toEqual([400, { field: "form", reason: "pick_one" }]);
    const wrong = await post<DevChanged>("dev", { product: "lantern", variation: 5, form: "huge" });
    expect(wrong.refused.error.detail).toEqual({ field: "form", reason: "no_such_form" });
    expect((await post<DevChanged>("dev", { product: "lantern", variation: 1, form: "small, sample data" })).refused.error.detail).toEqual({ field: "variation", reason: "main_line" });

    const put = (await post<DevChanged>("dev", { product: "lantern", variation: 5, form: "small, sample data" })).body;
    expect([put.line.dev.state, put.line.dev.form, put.line.dev.month_cents, put.line.dev.his]).toEqual(["putting", "small, sample data", 2400, true]);
    expect(put.line.dev.owed).not.toBeNull();
    expect((await post<DevChanged>("dev", { product: "lantern", variation: 5, form: "small, sample data" })).refused.error.detail).toEqual({ field: "variation", reason: "already" });
    // The window does not open on a line that is not up yet.
    expect((await post<WindowOpened>("window/open", { product: "lantern", line: 5 })).refused.error.detail).toEqual({ field: "line", reason: "not_on_dev" });

    await wait(400);
    const up = column(await compare("FEA-9"), 5).line.dev;
    expect([up.state, up.address !== null, up.owed]).toEqual(["on_dev", true, null]);
    expect((await post<WindowOpened>("window/open", { product: "lantern", line: 5 })).body.address).toContain(up.address!);

    const off = (await post<DevChanged>("dev", { product: "lantern", variation: 5, off: true })).body;
    expect(off.line.dev.state).toBe("stopping");
    await wait(400);
    expect(column(await compare("FEA-9"), 5).line.dev.state).toBe("not_on_dev");
    expect((await post<DevChanged>("dev", { product: "lantern", variation: 5, off: true })).refused.error.detail).toEqual({ field: "variation", reason: "not_on_dev" });
  });

  it("'Stop it' while agents are putting it there returns it to not on DEV at once", async () => {
    await post<DevChanged>("dev", { product: "lantern", variation: 5, form: "like the main DEV" });
    const stopped = (await post<DevChanged>("dev", { product: "lantern", variation: 5, off: true })).body;
    expect(stopped.line.dev.state).toBe("not_on_dev");
    await wait(400);
    expect(column(await compare("FEA-9"), 5).line.dev.state).toBe("not_on_dev");
  });
});

describe("the stand-in kernel: choosing, undo, setting aside, bringing back, deleting", () => {
  it("a Feature's variation: the preview names what is set aside and comes off DEV; chosen, not yet landed; undo brings the other back", async () => {
    const preview = (await post<MainPreview>("main", { product: "lantern", variation: 5, preview: true })).body;
    expect([preview.level, preview.at_once, preview.landings_not_in_it, preview.dev]).toEqual(["feature", false, null, "unchanged"]);
    expect(preview.sets_aside.map((l) => [l.n, l.letter, l.of!.id])).toEqual([[4, "A", "FEA-9"]]);
    expect(preview.comes_off_dev.map((l) => l.n)).toEqual([4]);
    expect(column(await compare("FEA-9"), 4).line.state).toBe("live");

    const chosen = (await post<MainChosen>("main", { product: "lantern", variation: 5 })).body;
    expect([chosen.level, chosen.at_once, chosen.line.chosen!.state, chosen.line.main]).toEqual(["feature", false, "not_landed", false]);
    expect(chosen.task!.href).toBe("/p/lantern/t/" + chosen.task!.id);
    expect(chosen.line.chosen!.task_href).toBe(chosen.task!.href);
    expect(chosen.set_aside.map((l) => l.n)).toEqual([4]);
    expect(chosen.came_off_dev.map((l) => l.n)).toEqual([4]);
    const after = await compare("FEA-9");
    expect([column(after, 4).line.state, column(after, 4).line.dev.state, column(after, 4).can_bring_back, column(after, 5).can_undo, column(after, 5).can_choose]).toEqual(["set_aside", "not_on_dev", true, true, false]);

    const back = (await post<MainBack>("main", { product: "lantern", variation: 5, back: true })).body;
    expect([back.line.chosen, back.brought_back.map((l) => l.n), back.task]).toEqual([null, [4], null]);
    // What the choice took off DEV stays off.
    expect(column(await compare("FEA-9"), 4).line.dev.state).toBe("not_on_dev");
    expect((await post<MainBack>("main", { product: "lantern", variation: 5, back: true })).refused.error.detail).toEqual({ field: "variation", reason: "not_chosen" });
  });

  it("undoing a landed one makes the Task that undoes it", async () => {
    const back = (await post<MainBack>("main", { product: "lantern", variation: 6, back: true })).body;
    expect(back.line.chosen!.state).toBe("undoing");
    expect(back.task).not.toBeNull();
  });

  it("set aside, brought back, and deleted only with its letter typed", async () => {
    const made = (await post<MadeVariation>("make", { kind: "variation", product: "lantern", of: "FEA-9", words: "Try cards." })).body;
    const n = made.thing.n;
    expect((await post<DeletedVariation>("delete", { product: "lantern", variation: n, name: made.thing.letter! })).refused.error.detail).toEqual({ field: "variation", reason: "not_set_aside" });
    const dropped = (await post<DroppedVariation>("drop", { product: "lantern", variation: n })).body;
    expect([dropped.line.state, dropped.set_aside.map((l) => l.n)]).toEqual(["set_aside", [n]]);
    expect((await post<DroppedVariation>("drop", { product: "lantern", variation: 1 })).refused.error.detail).toEqual({ field: "variation", reason: "main_line" });
    const back = (await post<{ line: { state: string; dev: { state: string } } }>("change", { product: "lantern", variation: n, state: "live" })).body;
    expect([back.line.state, back.line.dev.state]).toEqual(["live", "not_on_dev"]);
    expect((await post("change", { product: "lantern", variation: n, state: "live" })).refused.error.detail).toEqual({ field: "variation", reason: "not_set_aside" });
    await post("drop", { product: "lantern", variation: n });
    expect((await post<DeletedVariation>("delete", { product: "lantern", variation: n, name: "wrong" })).refused.error.detail).toEqual({ field: "name" });
    const deleted = (await post<DeletedVariation>("delete", { product: "lantern", variation: n, name: made.thing.letter! })).body;
    expect([deleted.deleted, deleted.variation, deleted.branch]).toEqual([true, n, "removed"]);
    expect((await compare("FEA-9")).compare.columns.some((c) => c.line.n === n)).toBe(false);
  });

  it("the Product's variation: the main line at once, the earlier one and what was made from it set aside; undo puts it back", async () => {
    const preview = (await post<MainPreview>("main", { product: "lantern", variation: 2, preview: true })).body;
    expect([preview.level, preview.at_once, preview.landings_not_in_it, preview.dev]).toEqual(["product", true, 0, "no_dev"]);
    expect(preview.sets_aside.map((l) => l.n)).toContain(1);
    const chosen = (await post<MainChosen>("main", { product: "lantern", variation: 2 })).body;
    expect([chosen.at_once, chosen.line.main, chosen.task]).toEqual([true, true, null]);
    const after = await compare(null);
    expect(after.compare.columns.map((c) => [c.line.n, c.line.main, c.line.state])).toEqual([[2, true, "live"], [1, false, "set_aside"]]);
    expect(after.compare.columns[0]!.can_undo).toBe(true);
    expect((await post<MainChosen>("main", { product: "lantern", variation: 2 })).refused.error.detail).toEqual({ field: "variation", reason: "main_line" });
    const back = (await post<MainBack>("main", { product: "lantern", variation: 2, back: true })).body;
    expect(back.brought_back.map((l) => l.n)).toContain(1);
    expect((await compare(null)).compare.columns.map((c) => [c.line.n, c.line.main])).toEqual([[1, true], [2, false]]);
  });
});
