// Pictures of the Product's Deploy tab (items 264, 266, 267) in each of its states, against the stand-in kernel:
// at 1440x900, 1100x800 and a phone's width (390x844).
//   npm run build && node dev/deploy-shots.mjs [out folder, default /tmp/provost-shots]
// It writes the pictures and INDEX.md (what each is, and what was measured: content wider than the page, a Section
// header that wrapped). Chromium and playwright-core are found as dev/sections-shots.mjs finds them.
import { spawn } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import path from "node:path";

const HERE = import.meta.dirname;
const OUT = process.argv[2] ?? "/tmp/provost-shots";
const CORE = process.env.PLAYWRIGHT_CORE ?? "playwright-core";
const { chromium } = await import(CORE);

function exe() {
  const d = path.join(process.env.HOME, ".cache/ms-playwright");
  for (const x of fs.readdirSync(d).filter((x) => /^chromium-\d+$/.test(x)).sort().reverse())
    for (const sub of ["chrome-linux/chrome", "chrome-linux64/chrome"]) if (fs.existsSync(path.join(d, x, sub))) return path.join(d, x, sub);
  throw new Error("no chromium");
}
const freePort = () =>
  new Promise((resolve) => {
    const probe = net.createServer().listen(0, "127.0.0.1", () => {
      const n = probe.address().port;
      probe.close(() => resolve(n));
    });
  });
const [port, devPort, varPort] = [await freePort(), await freePort(), await freePort()];
const kernel = spawn(process.execPath, [path.join(HERE, "fake-kernel.mjs")], { env: { ...process.env, FAKE_PORT: String(port), FAKE_DEV_PORT: String(devPort), FAKE_VAR_DEV_PORT: String(varPort), FAKE_DEV_MS: "300" }, stdio: ["ignore", "pipe", "inherit"] });
await new Promise((resolve) => kernel.stdout.on("data", (chunk) => String(chunk).includes("serves the HUD") && resolve()));
const base = "http://127.0.0.1:" + port;
let posted = 0;
const post = async (name, body) => {
  const answer = await fetch(base + "/api/" + name, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "deploy-shots-" + ++posted }, body: JSON.stringify(body) });
  if (!answer.ok) throw new Error(name + ": " + answer.status + " " + (await answer.text()));
};
const dev = async (address) => {
  const answer = await fetch(base + "/dev/" + address, { method: "POST" });
  if (!answer.ok) throw new Error(address + ": " + answer.status + " " + (await answer.text()));
};

fs.mkdirSync(OUT, { recursive: true });
const browser = await chromium.launch({ executablePath: exe() });
const problems = [];
const index = [];
const ALL = [
  [1440, 900],
  [1100, 800],
  [390, 844],
];

async function measure(page) {
  return page.evaluate(() => {
    const found = [];
    const main = document.querySelector("#field .main");
    if (main && main.scrollWidth > main.clientWidth + 1) found.push("the content is wider than the page by " + (main.scrollWidth - main.clientWidth));
    for (const head of document.querySelectorAll("section.sec .sechr")) if (head.getBoundingClientRect().height > 40) found.push('the header of "' + head.closest("section").getAttribute("data-section") + '" wrapped');
    for (const bar of document.querySelectorAll(".bars .bar")) {
      const edge = bar.getBoundingClientRect().right;
      for (const el of bar.querySelectorAll("*")) if (el.getBoundingClientRect().width > 0 && el.getBoundingClientRect().right > edge + 1) found.push(bar.getAttribute("data-bar") + ": " + el.tagName.toLowerCase() + "." + el.className + " runs past the row");
    }
    return { found: [...new Set(found)], marks: [...document.querySelectorAll(".bars .bar")].map((bar) => bar.getAttribute("data-bar") + " " + bar.className.replace("bar ", "")).join(", ") };
  });
}

const openAll = async (page) => {
  for (let i = 0; i < 6; i++) {
    const button = page.locator('section.sec button.secw[aria-expanded="false"]').first();
    if ((await button.count()) === 0) break;
    await button.click();
    await page.waitForTimeout(200);
  }
};

async function shot(name, address, says, opts = {}) {
  for (const [width, height] of opts.sizes ?? ALL) {
    for (const rail of width >= 1000 ? (opts.rails ?? ["folded"]) : ["folded"]) {
      const file = name + "-" + width + (rail === "open" ? "-rail" : "") + ".png";
      const page = await browser.newPage({ viewport: { width, height } });
      page.on("pageerror", (e) => problems.push(file + ": " + e.message));
      await page.addInitScript((folded) => window.localStorage.setItem("provost.talk.folded", folded), rail === "folded" ? "1" : "0");
      await page.goto(base + address);
      await page.waitForSelector("#field .main section.sec");
      await page.waitForTimeout(400);
      if (opts.act) await opts.act(page);
      const measured = await measure(page);
      await page.screenshot({ path: path.join(OUT, file), fullPage: opts.full === true });
      await page.close();
      index.push({ file, address, says, ...measured });
      for (const each of measured.found) problems.push(file + ": " + each);
    }
  }
}

const L = "/p/lantern?tab=deploy";
try {
  await shot("lantern", L, "Lantern, the main line: MAIN pass, DEV pass, PROD red; DEV behind; variation A not on DEV", { rails: ["folded", "open"] });
  await shot("lantern-all-open", L, "The same with Machines and What each bar asks opened", { act: openAll, full: true });
  await shot("lantern-asks", L, "After a press on DEV's \"asks\": the third Section opened", { sizes: [[1440, 900]], act: async (page) => (await page.locator('.bar[data-bar="dev"] a.asks').click(), await page.waitForTimeout(500)) });
  // In a short window PROD's words are below the edge until the press goes to them, not only to the Section's heading.
  await shot("lantern-asks-prod-short", L, "After a press on PROD's \"asks\" in a window 700 high: PROD's own words are in view", { sizes: [[1440, 700]], act: async (page) => (await page.locator('.bar[data-bar="prod"] a.asks').click(), await page.waitForTimeout(500)) });
  await dev("bars?product=lantern&line=1&coming=red");
  await shot("lantern-coming-red", L, "A pass at work turned back at MAIN: it is what is coming up, and MAIN's mark is still the last pass that joined");
  await dev("bars?product=lantern&line=1&coming=none");
  await shot("lantern-put", L + "&put=2", "Put variation A on DEV: the sizes and their prices first");
  await shot("lantern-a-in-view", "/p/lantern?v=2&tab=deploy", "Variation A in view: the three bars are its own (no check recorded)");

  await dev("bars?product=lantern&line=1&dev=red&prod=none");
  await shot("lantern-dev-red", L, "DEV red (one job did not pass), PROD with no check recorded");
  await dev("bars?product=lantern&line=1&main=red&dev=pass&prod=pass");
  await shot("lantern-main-red", L, "MAIN red, DEV pass, PROD pass");
  await dev("bars?product=lantern&line=1&main=none&dev=none&prod=none");
  await shot("lantern-none", L, "No check recorded against any bar, with a DEV and a landing: what is known is still said");
  await dev("bars?product=lantern&line=1&main=pass&dev=pass&prod=red");

  // His decision: variation A is put on DEV; the stand-in's agents take a moment, then it is up.
  await dev("bars?product=lantern&line=2&main=pass&dev=pass");
  await post("dev", { product: "lantern", variation: 2, form: "small, sample data" });
  await shot("lantern-a-putting", L, "Variation A being put on DEV at his word", { sizes: [[1440, 900]] });
  await new Promise((r) => setTimeout(r, 1500));
  await shot("lantern-a-on-dev", L, "Variation A on DEV, with its own marks: see it, choose it, take it off");
  await shot("lantern-a-on-dev-in-view", "/p/lantern?v=2&tab=deploy", "Variation A in view, on DEV");

  await shot("quill-empty", "/p/quill?tab=deploy", "Quill: no check recorded against any bar, nothing landed, no DEV address, no variations, no machines");
  await shot("quill-empty-all-open", "/p/quill?tab=deploy", "Quill, every Section opened", { act: openAll, full: true });
  // The frame is no narrower than 928px (from before this work), so at a phone's width it is cut off. The tab's own
  // narrow layout is drawn by the width it is given: pictured alone, with the frame's rail and its minimum taken off
  // in the picture only.
  const alone = async (page) => (await page.addStyleTag({ content: "#app{min-width:0!important;grid-template-columns:0 minmax(0,1fr) 0!important}#rail{display:none!important}#field .main{padding-left:10px!important;padding-right:10px!important}#navbar{padding:0 10px!important}" }), await page.waitForTimeout(300));
  const PHONE = { sizes: [[390, 844]], full: true };
  await shot("alone-quill-empty", "/p/quill?tab=deploy", "The tab alone at 390 (the frame's rail and minimum width taken off in the picture only): Quill, empty", { ...PHONE, act: alone });
  await shot("alone-lantern-a-on-dev", L, "The tab alone at 390 (as above): Lantern, variation A on DEV", { ...PHONE, act: async (page) => (await alone(page), await openAll(page)) });
  await dev("bars?product=lantern&line=1&main=pass&dev=pass&prod=red&silent=1");
  await shot("lantern-dev-silent", L, "DEV did not answer");
  await dev("bars?product=lantern&line=1&beside=main");
  await shot("lantern-beside", L, "Worked on a branch beside the repository's own main", { sizes: [[1440, 900]] });
  await dev("bars?product=lantern&line=1&beside=");
  await shot("cost-machines-old-address", "/p/lantern/cost?tab=machines", "The Cost page's old Machines address: it goes straight to the Deploy tab's Machines", { sizes: [[1440, 900]] });
} finally {
  await browser.close();
  kernel.kill("SIGTERM");
}

const lines = ["# Pictures of the Deploy tab", "", "Taken by `hud/dev/deploy-shots.mjs` against the stand-in kernel (made-up Products: Lantern, Quill). The number is the width; `-rail`: \"You and Provost\" open.", "", "| Picture | Address | What it shows | Bars | Measured |", "|---|---|---|---|---|"];
for (const row of index) lines.push("| " + [row.file, "`" + row.address + "`", row.says, row.marks, row.found.join("; ") || "nothing wrong"].join(" | ") + " |");
fs.writeFileSync(path.join(OUT, "INDEX.md"), lines.join("\n") + "\n");
console.log(index.length + " pictures in " + OUT);
console.log(problems.length === 0 ? "nothing found" : problems.join("\n"));
