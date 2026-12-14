// @vitest-environment node
// The stand-in kernel's making and configuring, over HTTP: the contract's shapes for `configure`, a thing made from
// his words alone, and each plain edit, so the walk and a photograph see what the real kernel will give.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { Configure, Conversation, MadeBelow, PlaceAt } from "../src/api";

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

async function get<T>(path: string): Promise<T> {
  const answer = await fetch(base + "/api/" + path);
  expect(answer.status, path).toBe(200);
  return (await answer.json()) as T;
}

async function post<T>(path: string, body: object): Promise<{ status: number; body: T; text: string }> {
  const answer = await fetch(base + "/api/" + path, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "make-" + ++keys }, body: JSON.stringify(body) });
  const text = await answer.text();
  return { status: answer.status, body: JSON.parse(text) as T, text };
}

type Refused = { error: { code: string; message: string; detail?: { field?: string } } };
const configure = () => get<Configure>("configure?product=lantern");
const WORDS = "A reader can lend a book to a friend.\nIt comes back after two weeks.";

describe("the stand-in kernel, asked to configure", () => {
  it("gives every row with its revision, the budget, what stands, the standard, the secrets' names and the DEV address", async () => {
    const c = await configure();
    expect(c.product).toEqual({ id: "lantern", name: "Lantern", text: expect.any(String), remote: "/scratch/lantern.git", main_branch: "main", agent: null, agent_command: null, agent_model: null, billing: "metered", rev: 1 });
    expect(c.agent_profile).toBe("claude");
    expect(c.profiles?.map((item) => item.command)).toEqual(["claude", "codex"]);
    expect(c.agent).toEqual({ name: "claude", shown: "Claude Code", command: "claude", default: true, command_default: true, differs: [], cost_about: false });
    expect(c.agents!.map((tool) => [tool.name, tool.shown, tool.command, tool.differs.length, tool.cost_about])).toEqual([["claude", "Claude Code", "claude", 0, false], ["codex", "Codex", "codex", 5, true]]);
    expect(c.frame.agent).toEqual({ name: "claude", shown: "Claude Code", cost_about: false });
    expect([c.budget.cap_cents, c.budget.capped, c.budget.starts, c.budget.due, c.budget.spent.total_cents]).toEqual([100000, ["REL-2"], "2026-03-01", "2026-04-10", 69950]);
    expect([c.outcomes.length, c.releases.length, c.features.length, c.tasks.length]).toEqual([3, 4, 14, 16]);
    for (const row of [...c.outcomes, ...c.releases, ...c.features, ...c.tasks]) expect([row.id, row.rev, typeof row.href]).toEqual([row.id, 1, "string"]);
    expect(c.tasks[0]!.features).toEqual(["FEA-13"]);
    expect(c.stands.map((row) => [row.id, row.state, row.words?.text])).toEqual([["STD-1", "stands", "From now on, never ship a red button."]]);
    expect([c.lifted, c.standard, c.secrets, c.dev]).toEqual([[], { loop_minutes: 60 }, [], { address: null, commit_at: null }]);
    expect(c.frame.path.map((crumb) => crumb.stop)).toEqual(["products", "product"]);
    expect((await fetch(base + "/api/configure?product=nothing")).status).toBe(404);
  });

  it("copies the profile into this Product and keeps its settings when that profile is deleted", async () => {
    const target = { product: "quill", thing: "quill" };
    const read = () => get<Configure>("configure?product=quill");
    const { body: { profile } } = await post<{ profile: { id: string } }>("agent/save", { name: "Review", command: '"/tools with spaces/codex" --model gpt-test' });
    expect((await post("change", { ...target, billing: "subscription" })).status).toBe(200);
    const rev = (await read()).product.rev;
    expect((await post("change", { ...target, rev, agent_profile: profile.id })).status).toBe(200);
    const picked = await read();
    expect(picked.agent_profile).toBe(profile.id);
    expect(picked.product).toMatchObject({ agent: "codex", agent_command: "/tools with spaces/codex", agent_model: "gpt-test", billing: "subscription" });
    expect((await configure()).agent_profile).toBe("claude");
    expect((await post("agent/delete", { id: profile.id })).status).toBe(200);
    expect((await read()).agent_profile).toBeNull();
    expect((await post("change", { ...target, agent_profile: profile.id })).status).toBe(404);
    expect((await read()).product).toEqual(picked.product);
    expect((await post("change", { ...target, agent_profile: "claude" })).status).toBe(200);
    expect((await read()).product).toMatchObject({ agent: "claude", agent_command: null, agent_model: null, billing: "subscription" });
  });

  it("sets a Product's coding agent and its command, refuses a tool it cannot start in the kernel's words, and goes back to the default", async () => {
    // Quill, so that Lantern's revisions stay as the other tests read them.
    const read = () => get<Configure>("configure?product=quill");
    const picked = await post("change", { product: "quill", thing: "quill", agent: "codex" });
    expect(picked.status).toBe(200);
    let c = await read();
    expect([c.product.agent, c.product.agent_command, c.agent!.shown, c.agent!.command, c.agent!.default, c.agent!.command_default, c.agent!.cost_about, c.agent!.differs.length]).toEqual(["codex", null, "Codex", "codex", false, true, true, 5]);
    expect(c.frame.agent).toEqual({ name: "codex", shown: "Codex", cost_about: true });
    // Every page of the Product carries it; the glance, where no one Product is in view, carries none.
    expect((await get<PlaceAt<"product">>("place?product=quill")).frame.agent?.shown).toBe("Codex");
    expect((await get<PlaceAt<"products">>("place")).frame.agent).toBeNull();
    expect((await post("change", { product: "quill", thing: "quill", agent_command: "/opt/tools/codex" })).status).toBe(200);
    c = await read();
    expect([c.product.agent_command, c.agent!.command, c.agent!.command_default]).toEqual(["/opt/tools/codex", "/opt/tools/codex", false]);
    // Another tool named empties the command kept: one tool's program is never started with another's words.
    expect((await post("change", { product: "quill", thing: "quill", agent: "claude" })).status).toBe(200);
    c = await read();
    expect([c.product.agent, c.product.agent_command, c.agent!.command, c.agent!.default]).toEqual(["claude", null, "claude", false]);
    const unknown = await post<Refused>("change", { product: "quill", thing: "quill", agent: "pebbler" });
    expect([unknown.status, unknown.body.error.detail?.field, unknown.body.error.message]).toEqual([400, "agent", "\"pebbler\" is not a coding agent Provost can start; it can start: claude, codex"]);
    const lines = await post<Refused>("change", { product: "quill", thing: "quill", agent_command: "a\nb" });
    expect([lines.status, lines.body.error.detail?.field]).toEqual([400, "agent_command"]);
    expect((await post("change", { product: "quill", thing: "quill", clear: ["agent"] })).status).toBe(200);
    c = await read();
    expect([c.product.agent, c.product.agent_command, c.agent!.default, c.agent!.command_default, c.frame.agent?.shown]).toEqual([null, null, true, true, "Claude Code"]);
  });

  it("makes an Outcome, a Release, a Feature and a Task from his words alone: named by their first line, kept at the new thing", async () => {
    const outcome = await post<MadeBelow>("make", { kind: "outcome", product: "lantern", words: WORDS });
    expect([outcome.status, outcome.body.kind, outcome.body.id, outcome.body.say]).toEqual([200, "outcome", "OUT-4", expect.stringMatching(/^SAY-\d+$/)]);
    const release = await post<MadeBelow>("make", { kind: "release", product: "lantern", words: "Lending.\nBy the end of April." });
    expect(release.body.id).toBe("REL-5");
    const feature = await post<MadeBelow>("make", { kind: "feature", product: "lantern", words: WORDS, outcome: "OUT-4", release: "REL-5" });
    expect(feature.body.id).toBe("FEA-15");
    const task = await post<MadeBelow>("make", { kind: "task", product: "lantern", words: "Put the newest page first in the list, not second.", features: ["FEA-15"] });
    expect(task.body.id).toBe("TSK-17");

    const product = await get<PlaceAt<"product">>("place?product=lantern");
    expect(product.page.outcomes.find((row) => row.id === "OUT-4")).toMatchObject({ name: "A reader can lend a book to a friend.", features_total: 1, href: "/p/lantern/o/OUT-4" });
    expect(product.page.releases.find((row) => row.id === "REL-5")).toMatchObject({ name: "Lending.", state: "open", starts: null, due: null, cap_cents: null });
    const at = await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-15");
    expect([at.page.thing.status, at.page.outcome?.id, at.page.release?.id, at.page.tasks.map((row) => row.id)]).toEqual(["planned", "OUT-4", "REL-5", ["TSK-17"]]);
    expect((await get<PlaceAt<"task">>("place?product=lantern&thing=TSK-17")).page.thing.text).toBe("Put the newest page first in the list, not second.");

    const said = await get<Conversation>("conversation?product=lantern&thing=OUT-4");
    expect(said.says.map((say) => [say.id, say.text, say.level.id, say.turn.state])).toEqual([[outcome.body.say, WORDS, "OUT-4", "none"]]);
  });

  it("tells Features as agents work them: who is at work, the passes with the Tasks each made, and a parked one set building again", async () => {
    // FEA-9: the line's session has an agent at it, in an open pass; an earlier pass landed having made two Tasks.
    const at = await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-9");
    expect(at.page.runs.map((run) => [run.id, run.kind, run.features?.map((feature) => feature.id)])).toEqual([["RUN-7", "coordinating", ["FEA-9", "FEA-10"]]]);
    expect(at.page.passes.map((pass) => [pass.id, pass.landed_ms !== null, pass.tasks_made, pass.tasks_open])).toEqual([["LOOP-5", true, 2, 2], ["LOOP-8", false, 1, 1]]);
    expect([at.page.thing.tasks_open, at.page.tasks.filter((row) => row.open).map((row) => row.id)]).toEqual([4, ["TSK-8", "TSK-9", "TSK-10", "TSK-12"]]);
    // What was a finding is a Task: a closed one finished, one accepted as a limit dropped, the text kept.
    const sorted = await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-13");
    expect(sorted.page.passes.map((pass) => pass.tasks_made)).toEqual([1, 0]);
    expect((await get<PlaceAt<"task">>("place?product=lantern&thing=TSK-14")).page.thing).toMatchObject({ state: "dropped", open: false, text: "Search does not find a title by a word in the middle of it." });
    expect("findings" in at.page).toBe(false);

    // FEA-12 was parked by its agent, which said why in one Task; nothing starts it again by itself.
    const parked = await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-12");
    expect([parked.page.thing.status, parked.page.tasks.map((row) => [row.id, row.open, row.loop]), parked.page.runs]).toEqual(["parked", [["TSK-15", true, "LOOP-7"]], []]);
    const product = await get<PlaceAt<"product">>("place?product=lantern");
    expect([product.page.work.parked_features, product.page.work.parked.map((feature) => feature.id), product.page.work.owed.his]).toEqual([1, ["FEA-12"], 1]);
    // He sets it building again: the line then owes it. Only a parked Feature is set so.
    expect((await post("change", { product: "lantern", thing: "FEA-12", state: "building" })).status).toBe(200);
    expect((await get<PlaceAt<"product">>("place?product=lantern")).page.work.parked_features).toBe(0);
    expect((await get<PlaceAt<"feature">>("place?product=lantern&thing=FEA-12")).page.thing.status).toBe("building");
    expect((await post<Refused>("change", { product: "lantern", thing: "FEA-12", state: "building" })).body.error.detail?.field).toBe("state");
  });

  it("refuses a thing with no words and no name, an unknown parent, and an unknown kind", async () => {
    const empty = await post<Refused>("make", { kind: "feature", product: "lantern", words: "  \n " });
    expect([empty.status, empty.body.error.code, empty.body.error.detail?.field]).toEqual([400, "invalid", "name"]);
    expect((await post<Refused>("make", { kind: "feature", product: "lantern", words: "x", outcome: "OUT-99" })).status).toBe(404);
    expect((await post<Refused>("make", { kind: "batch", product: "lantern", words: "x" })).status).toBe(400);
  });

  it("changes a name and words with the revision read, and refuses an older one as stale", async () => {
    const before = (await configure()).features.find((row) => row.id === "FEA-9")!;
    const first = await post<{ kind: string; id: string }>("change", { product: "lantern", thing: "FEA-9", name: "Invite a reader", text: "By name, not by e-mail.", rev: before.rev });
    expect([first.status, first.body.kind, first.body.id]).toEqual([200, "feature", "FEA-9"]);
    const after = (await configure()).features.find((row) => row.id === "FEA-9")!;
    expect([after.name, after.rev]).toEqual(["Invite a reader", before.rev + 1]);
    const stale = await post<Refused>("change", { product: "lantern", thing: "FEA-9", name: "Again", rev: before.rev });
    expect([stale.status, stale.body.error.code]).toEqual([409, "stale"]);
    const bad = await post<Refused>("change", { product: "lantern", thing: "FEA-9", cap_cents: 100 });
    expect([bad.status, bad.body.error.detail?.field]).toEqual([400, "cap_cents"]);
  });

  it("takes a Release's cap by change and its date by give, each moving its revision on", async () => {
    const before = (await configure()).releases.find((row) => row.id === "REL-3")!;
    expect((await post("change", { product: "lantern", thing: "REL-3", cap_cents: 120000, rev: before.rev })).status).toBe(200);
    expect((await post("give", { product: "lantern", what: "date", release: "REL-3", due: "2026-05-01" })).status).toBe(200);
    const after = (await configure()).releases.find((row) => row.id === "REL-3")!;
    expect([after.cap_cents, after.due, after.rev]).toEqual([120000, "2026-05-01", before.rev + 2]);
    expect((await post("change", { product: "lantern", thing: "REL-3", clear: ["cap_cents"], rev: after.rev })).status).toBe(200);
    expect((await configure()).releases.find((row) => row.id === "REL-3")!.cap_cents).toBeNull();
  });

  it("moves a Feature to another Outcome and out of its Release, and the counts follow", async () => {
    const c = await configure();
    const outcomeWas = c.outcomes.find((row) => row.id === "OUT-3")!.features_total;
    const moved = await post<{ thing: { outcome: string | null; release: string | null } }>("move", { product: "lantern", thing: "FEA-10", outcome: "OUT-3", clear: ["release"], rev: 1 });
    expect([moved.status, moved.body.thing.outcome, moved.body.thing.release]).toEqual([200, "OUT-3", null]);
    expect((await configure()).outcomes.find((row) => row.id === "OUT-3")!.features_total).toBe(outcomeWas + 1);
    expect((await post<Refused>("move", { product: "lantern", thing: "FEA-10", outcome: "OUT-1", rev: 1 })).body.error.code).toBe("stale");
  });

  it("sets a thing aside: it is kept, as dropped; a second time is stale; a Release with Features is refused", async () => {
    expect((await post("drop", { product: "lantern", thing: "TSK-10" })).status).toBe(200);
    expect((await configure()).tasks.find((row) => row.id === "TSK-10")!.state).toBe("dropped");
    expect((await post<Refused>("drop", { product: "lantern", thing: "TSK-10" })).body.error.code).toBe("stale");
    expect((await post<Refused>("drop", { product: "lantern", thing: "REL-2" })).status).toBe(400);
  });

  it("takes his standard, the DEV address, and what stands changed and lifted, and shows each in configure", async () => {
    expect((await post("standard", { product: "lantern", loop_minutes: 45 })).status).toBe(200);
    expect((await post<Refused>("standard", { product: "lantern", loop_minutes: 0 })).status).toBe(400);
    expect((await post<Refused>("change", { product: "lantern", thing: "lantern", dev_address: "not an address" })).body.error.detail?.field).toBe("dev_address");
    expect((await post("change", { product: "lantern", thing: "lantern", dev_address: "http://127.0.0.1:8792", rev: 1 })).status).toBe(200);
    expect((await post("standing", { product: "lantern", id: "STD-1", text: "Never ship a red button or a red link." })).status).toBe(200);
    let c = await configure();
    expect([c.standard.loop_minutes, c.dev, c.product.rev, c.stands[0]!.text]).toEqual([45, { address: "http://127.0.0.1:8792", commit_at: "/version" }, 2, "Never ship a red button or a red link."]);
    expect(c.frame.banner?.pace.standard_minutes).toBe(45);
    expect((await post("standing", { product: "lantern", id: "STD-1", lift: true })).status).toBe(200);
    expect((await post("change", { product: "lantern", thing: "lantern", clear: ["dev_address"], rev: 2 })).status).toBe(200);
    c = await configure();
    expect([c.stands, c.lifted.map((row) => [row.id, row.state]), c.dev]).toEqual([[], [["STD-1", "lifted"]], { address: null, commit_at: null }]);
  });

  it("keeps a budget of the Product's own: told on the banner, changed and taken off by `change`, and it stops the work when it is the nearer and spent", async () => {
    type Place = PlaceAt<"product">;
    const place = () => get<Place>("place?product=lantern");
    // Lantern as the fixture has it: $3,000.00 of its own, $699.50 spent; REL-2's budget has less room, so that is the nearer.
    let at = await place();
    expect(at.frame.banner?.product_cap).toEqual({ cap_cents: 300000, room_cents: 230050, nearest: false });
    expect(at.page.work.short).toBeNull();
    // Lowered under what is spent: it is the nearer, it is reached, and the work's sentence names the Product.
    expect((await post("change", { product: "lantern", thing: "lantern", cap_cents: 60000 })).status).toBe(200);
    at = await place();
    expect(at.frame.banner?.product_cap).toEqual({ cap_cents: 60000, room_cents: -9950, nearest: true });
    expect(at.page.work.short).toEqual({ what: "product_cap", release: null, product: { id: "lantern", name: "Lantern", href: "/p/lantern" } });
    // Not whole cents: refused.
    const refused = await post<Refused>("change", { product: "lantern", thing: "lantern", cap_cents: 12.5 });
    expect([refused.status, refused.body.error.detail?.field]).toEqual([400, "cap_cents"]);
    // Taken off: none of its own, and nothing is stopped by it.
    expect((await post("change", { product: "lantern", thing: "lantern", clear: ["cap_cents"] })).status).toBe(200);
    at = await place();
    expect(at.frame.banner?.product_cap).toBeUndefined();
    expect(at.page.work.short).toBeNull();
  });

  it("names a secret given and holds its value nowhere", async () => {
    const given = await post("give", { product: "lantern", what: "secret", name: "MAIL_KEY", value: "not-a-real-key-123" });
    expect(given.status).toBe(200);
    expect(given.text).not.toContain("not-a-real-key-123");
    const answer = await fetch(base + "/api/configure?product=lantern");
    const text = await answer.text();
    expect(text).not.toContain("not-a-real-key-123");
    expect((JSON.parse(text) as Configure).secrets.map((row) => row.name)).toEqual(["MAIL_KEY"]);
  });

  it("makes a new Product with his first words kept at it, and an empty configure for it", async () => {
    const made = await post<{ product: { id: string; href: string }; say: string | null }>("make", { kind: "product", name: "Quire", words: "A made-up notebook.\nOne page a day." });
    expect([made.status, made.body.product.href, made.body.say]).toEqual([200, "/p/quire", "SAY-1"]);
    const said = await get<Conversation>("conversation?product=quire");
    expect(said.says.map((say) => [say.text, say.level.id])).toEqual([["A made-up notebook.\nOne page a day.", "quire"]]);
    const c = await get<Configure>("configure?product=quire");
    expect([c.outcomes, c.releases, c.features, c.tasks, c.stands, c.budget.cap_cents]).toEqual([[], [], [], [], [], null]);
  });
});
