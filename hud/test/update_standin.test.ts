// @vitest-environment node
// The stand-in kernel can be told that a newer Provost is ready: every frame then carries `update`, as the
// kernel's does, and carries nothing when none is.

import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import net from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";
import type { Frame } from "../src/api";

const HUD = join(dirname(fileURLToPath(import.meta.url)), "..");
let kernel: ChildProcess | null = null;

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

async function start(env: Record<string, string>): Promise<string> {
  const port = await freePort();
  kernel = await new Promise<ChildProcess>((resolve, reject) => {
    const child = spawn(process.execPath, [join(HUD, "dev", "fake-kernel.mjs")], { env: { ...process.env, ...env, FAKE_PORT: String(port) }, stdio: ["ignore", "pipe", "pipe"] });
    let said = "";
    child.stdout!.on("data", (chunk: Buffer) => {
      said += chunk.toString("utf8");
      if (said.includes("serves the HUD")) resolve(child);
    });
    child.stderr!.on("data", (chunk: Buffer) => (said += chunk.toString("utf8")));
    child.on("error", reject);
    child.on("exit", (code) => reject(new Error("the stand-in kernel stopped (" + code + "): " + said)));
  });
  return "http://127.0.0.1:" + port;
}
afterEach(() => {
  kernel?.kill("SIGTERM");
  kernel = null;
});

async function frames(base: string): Promise<Frame[]> {
  const out: Frame[] = [];
  for (const path of ["place", "place?product=lantern", "needs?product=lantern", "measures?product=lantern"]) {
    const answer = await fetch(base + "/api/" + path);
    expect(answer.status, path).toBe(200);
    out.push(((await answer.json()) as { frame: Frame }).frame);
  }
  return out;
}

describe("the stand-in kernel, told a newer Provost is ready", () => {
  it("carries nothing by default: `update` is absent, not null", async () => {
    const base = await start({ FAKE_UPDATE: "" });
    for (const frame of await frames(base)) expect("update" in frame).toBe(false);
  });

  it("carries the version on every frame when started with FAKE_UPDATE", async () => {
    const base = await start({ FAKE_UPDATE: "0.2.0" });
    for (const frame of await frames(base)) expect(frame.update).toBe("0.2.0");
  });

  it("is told while it runs, as the kernel's arrives some seconds after its start, and untold", async () => {
    const base = await start({ FAKE_UPDATE: "" });
    const told = await fetch(base + "/dev/update?version=0.3.1", { method: "POST" });
    expect(await told.json()).toEqual({ update: "0.3.1" });
    for (const frame of await frames(base)) expect(frame.update).toBe("0.3.1");
    expect((await fetch(base + "/dev/update?version=soon", { method: "POST" })).status).toBe(400);
    await fetch(base + "/dev/update", { method: "POST" });
    for (const frame of await frames(base)) expect("update" in frame).toBe(false);
  });
});
