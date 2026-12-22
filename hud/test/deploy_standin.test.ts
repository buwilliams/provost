// @vitest-environment node
// The stand-in kernel's answer to the Deploy tab's read, over HTTP: `place?product=P&deploy=true` adds `page.deploy`
// in the contract's shape, with Lantern showing a pass, a red and a none; another Product shows no check recorded;
// without the flag there is no such key; and POST /dev/bars moves where a line's bars stand.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { Cost, Deploy, PlaceAt } from "../src/api";

const HUD = join(dirname(fileURLToPath(import.meta.url)), "..");
let kernel: ChildProcess;
let base = "";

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
  const [port, devPort] = [await freePort(), await freePort()];
  base = "http://127.0.0.1:" + port;
  kernel = await new Promise<ChildProcess>((resolve, reject) => {
    // With a made-up DEV, so that Lantern's DEV has an address and is behind its newest commit.
    const child = spawn(process.execPath, [join(HUD, "dev", "fake-kernel.mjs")], { env: { ...process.env, FAKE_PORT: String(port), FAKE_DEV_PORT: String(devPort) }, stdio: ["ignore", "pipe", "pipe"] });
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

async function get<T>(path: string, status = 200): Promise<T> {
  const answer = await fetch(base + "/api/" + path);
  expect(answer.status, path).toBe(status);
  return (await answer.json()) as T;
}
const deployOf = async (query: string): Promise<Deploy> => (await get<PlaceAt<"product">>("place?" + query + "&deploy=true")).page.deploy!;
const move = async (query: string): Promise<number> => (await fetch(base + "/dev/bars?" + query, { method: "POST" })).status;

describe("the stand-in kernel's page.deploy", () => {
  it("is given only when the read asks for it, and only for a Product's own page", async () => {
    expect("deploy" in (await get<PlaceAt<"product">>("place?product=lantern")).page).toBe(false);
    expect((await get<{ error: { code: string } }>("place?product=lantern&thing=FEA-9&deploy=true", 400)).error.code).toBe("invalid");
    expect((await get<{ error: { code: string } }>("place?deploy=true", 400)).error.code).toBe("invalid");
  });

  it("gives Lantern its three bars in order, with a pass, a red and a none among its marks", async () => {
    const deploy = await deployOf("product=lantern");
    expect(deploy.line).toEqual({ n: 1, main: true, branch: "main", apart_from: null });
    expect(deploy.bars.map((bar) => [bar.bar, bar.standing, bar.short, bar.own, bar.since, bar.checks.length])).toEqual([
      ["main", "pass", "4f2a91c0", false, 0, 1],
      ["dev", "pass", "9b1d3e5a", false, 1, 3],
      ["prod", "red", "9b1d3e5a", true, 1, 2],
    ]);
    // Every check carries the contract's fields, and `met` is what its own figures say.
    for (const bar of deploy.bars) {
      for (const check of bar.checks) {
        expect(Object.keys(check).sort()).toEqual(["at_ms", "by", "complete", "failed", "id", "kind", "met", "minutes", "name", "not_measured", "outcome", "passed", "speed_kind"]);
        expect(check.met).toBe(check.complete && check.failed === 0 && check.not_measured === 0);
        expect(typeof check.at_ms).toBe("number");
      }
      expect(bar.standing === "pass").toBe(bar.checks.every((check) => check.met));
      expect(bar.at_ms).toBe(Math.max(...bar.checks.map((check) => check.at_ms)));
    }
    // The default words for MAIN and DEV; PROD in Lantern's own, from its way/bars.md, with no "red" line of Provost's.
    expect(deploy.bars.map((bar) => bar.question)).toEqual(["May it join the line?", "May it be put where you look at it?", "May it be released?"]);
    expect(deploy.bars[0]!.red).toBe("It goes back to the agent that made it. Nothing else waits.");
    expect([deploy.bars[2]!.asks, deploy.bars[2]!.red]).toEqual(["Every test, the two speed checks, and the night-mode walk on a phone.", ""]);
    expect(deploy.landed).toMatchObject({ loop: "LOOP-6", feature: "FEA-10", name: "Stop sharing a list", short: "4f2a91c0", no_bar: 0 });
    // MAIN stands on that pass; DEV and PROD on a commit no pass of the stand-in landed. The checks from before the bars are counted.
    expect(deploy.bars.map((bar) => bar.pass?.loop ?? null)).toEqual(["LOOP-6", null, null]);
    expect([deploy.no_bar, deploy.coming]).toEqual([7, []]);
    // DEV serves an older commit than the newest: behind, by the commit it says, since the deploy recorded of it.
    expect(deploy.dev).toMatchObject({ state: "behind", short: "9b1d3e5a", said: null });
    expect(typeof deploy.dev!.since_ms).toBe("number");
    expect(deploy.not_on_dev).toEqual({ commits: 1 });
    // The Product's one live variation: no check was recorded on it.
    expect(deploy.marks).toEqual([2, 3, 4, 5].map((line) => ({ line, main: "none", dev: "none", prod: "none" })));
    // The machines are the rows `cost` gives.
    expect(deploy.machines).toEqual((await get<Cost>("cost?product=lantern")).machines);
    expect(deploy.machines.map((machine) => machine.name)).toEqual(["preview-1", "build-1"]);
  });

  it("gives a variation in view its own bars, and a Product with nothing recorded three bars with no check", async () => {
    const a = await deployOf("product=lantern&line=2");
    expect(a.line).toMatchObject({ n: 2, main: false, apart_from: null });
    expect(a.bars.map((bar) => [bar.standing, bar.checks.length, bar.commit])).toEqual([["none", 0, null], ["none", 0, null], ["none", 0, null]]);
    expect([a.landed, a.dev, a.not_on_dev]).toEqual([null, null, null]);
    const quill = await deployOf("product=quill");
    expect(quill.bars.map((bar) => [bar.bar, bar.standing, bar.own])).toEqual([["main", "none", false], ["dev", "none", false], ["prod", "none", false]]);
    expect([quill.landed, quill.dev, quill.not_on_dev, quill.marks, quill.machines]).toEqual([null, null, null, [], []]);
  });

  it("moves where a line's bars stand by hand, for a picture of each state", async () => {
    expect(await move("product=lantern&line=1&dev=red&prod=none")).toBe(200);
    expect(await move("product=lantern&line=2&main=pass")).toBe(200);
    expect(await move("product=lantern&dev=green")).toBe(400);
    const deploy = await deployOf("product=lantern");
    expect(deploy.bars.map((bar) => bar.standing)).toEqual(["pass", "red", "none"]);
    expect(deploy.bars[1]!.checks.filter((check) => !check.met).map((check) => check.name)).toEqual(["Share a list by its link"]);
    expect([deploy.bars[2]!.checks, deploy.bars[2]!.since, deploy.bars[2]!.short]).toEqual([[], null, null]);
    expect(deploy.marks).toEqual([2, 3, 4, 5].map((line) => ({ line, main: line === 2 ? "pass" : "none", dev: "none", prod: "none" })));
  });
});
