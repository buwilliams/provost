// Pictures of every level and every tab (items 262, 263): the navigation bar, the Sections, the banner's mark.
// Against the stand-in kernel, at 1440x900 and 1100x800, "You and Provost" folded and open, with the work going,
// paused, and stopped at a reached budget, and a brought-in Product not yet confirmed.
//   npm run build && node dev/sections-shots.mjs [out folder, default /tmp/provost-shots]
// It writes the pictures, INDEX.md (what each is) and checks.json (what it measured of each: a bar that moved when
// the content scrolled, a Section header that wrapped, content wider than the page, a mark cut off by its cell). It prints what it found.
// Chromium is the newest one in the Playwright cache; playwright-core is the one installed, or the one
// PLAYWRIGHT_CORE names. FAKE_KERNEL names another copy of the stand-in kernel. ONLY=<pattern> takes only
// the pictures whose name matches, into the folder given (INDEX.md then lists only those).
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
const port = await new Promise((resolve) => {
  const probe = net.createServer().listen(0, "127.0.0.1", () => {
    const n = probe.address().port;
    probe.close(() => resolve(n));
  });
});
const kernel = spawn(process.execPath, [process.env.FAKE_KERNEL ?? path.join(HERE, "fake-kernel.mjs")], { env: { ...process.env, FAKE_PORT: String(port) }, stdio: ["ignore", "pipe", "inherit"] });
await new Promise((resolve) => kernel.stdout.on("data", (chunk) => String(chunk).includes("serves the HUD") && resolve()));
const base = "http://127.0.0.1:" + port;
let posted = 0;
const post = async (name, body) => {
  const answer = await fetch(base + "/api/" + name, { method: "POST", headers: { "Content-Type": "application/json", "Idempotency-Key": "shots-" + name + "-" + ++posted }, body: JSON.stringify(body) });
  if (!answer.ok) throw new Error(name + ": " + answer.status + " " + (await answer.text()));
};
const dev = (address) => fetch(base + "/dev/" + address, { method: "POST" });

fs.mkdirSync(OUT, { recursive: true });
const browser = await chromium.launch({ executablePath: exe() });
const problems = [];
const index = [];
const checks = {};

const SIZES = [
  [1440, 900],
  [1100, 800],
];

/** What is measured of a page as drawn: see the head of this file. */
async function measure(page) {
  return page.evaluate(async () => {
    const box = (el) => (el ? el.getBoundingClientRect() : null);
    const bar = document.querySelector("#navbar");
    const main = document.querySelector("#field .main");
    const found = [];
    const before = box(bar);
    if (bar && before.height > 40) found.push("the bar is " + Math.round(before.height) + "px high: it wrapped");
    if (bar && bar.scrollWidth > bar.clientWidth + 1) found.push("the bar's content is wider than the bar by " + (bar.scrollWidth - bar.clientWidth));
    for (const head of document.querySelectorAll("section.sec .sechr")) {
      const r = box(head);
      if (r.height > 40) found.push('the header of "' + head.closest("section").getAttribute("data-section") + '" is ' + Math.round(r.height) + "px high: it wrapped");
    }
    if (main) {
      if (main.scrollWidth > main.clientWidth + 1) found.push("the content is wider than the page by " + (main.scrollWidth - main.clientWidth));
      const edge = box(main).right;
      const out = new Set();
      for (const el of main.querySelectorAll("*")) {
        const r = box(el);
        if (r.width > 0 && r.height > 0 && r.right > edge + 1) out.add(el.tagName.toLowerCase() + (el.className && typeof el.className === "string" ? "." + el.className.split(" ").join(".") : ""));
      }
      if (out.size > 0) found.push("past the page's right edge: " + [...out].slice(0, 4).join(", "));
      main.scrollTop = main.scrollHeight;
      await new Promise((r) => requestAnimationFrame(() => r(null)));
      const after = box(bar);
      if (bar && Math.abs(after.top - before.top) > 0.5) found.push("the bar moved by " + (after.top - before.top) + " when the content scrolled");
      main.scrollTop = 0;
      await new Promise((r) => requestAnimationFrame(() => r(null)));
    }
    for (const mark of document.querySelectorAll("a.stopmark")) {
      const cell = mark.closest(".m.need");
      if (cell && box(mark).right > box(cell).right + 0.5) found.push("the mark \"" + mark.textContent + "\" runs past its cell by " + Math.round(box(mark).right - box(cell).right));
    }
    for (const mark of document.querySelectorAll("#banner a.stopmark")) if (mark.scrollWidth > mark.clientWidth + 1) found.push('the mark "' + mark.textContent + '" is cut short');
    // The heading "Needs you" is never the part that gives way to the mark: it is drawn, whole, inside its cell.
    const heading = document.querySelector("#banner .m.need a.nl");
    if (heading) {
      const h = box(heading);
      const row = box(heading.parentElement);
      const cell = box(heading.closest(".m.need"));
      if (h.width < 40 || h.bottom > row.bottom + 2 || h.right > cell.right + 0.5) found.push('the heading "Needs you" is not drawn whole in its cell');
    }
    const banner = box(document.querySelector("#banner"));
    if (banner && banner.height > 110) found.push("the banner is " + Math.round(banner.height) + "px high");
    const marks = [...document.querySelectorAll("#banner a.stopmark")].map((a) => a.textContent);
    return { found, bar: bar ? Math.round(before.height) : null, mark: marks.join(" | "), sections: [...document.querySelectorAll("section.sec")].map((s) => s.getAttribute("data-section") + (s.classList.contains("open") ? "+" : "-")).join(" ") };
  });
}

const ONLY = process.env.ONLY ? new RegExp(process.env.ONLY) : null;
async function shot(name, address, says, opts = {}) {
  if (ONLY !== null && !ONLY.test(name)) return;
  for (const [width, height] of opts.sizes ?? SIZES) {
    for (const rail of opts.rails ?? ["folded", "open"]) {
      const file = name + "-" + width + "-" + rail + ".png";
      const page = await browser.newPage({ viewport: { width, height } });
      page.on("pageerror", (e) => problems.push(file + ": " + e.message));
      await page.addInitScript((folded) => window.localStorage.setItem("provost.talk.folded", folded), rail === "folded" ? "1" : "0");
      await page.goto(base + address);
      await page.waitForSelector("#field .main > *");
      await page.waitForTimeout(350);
      if (opts.act) await opts.act(page);
      const measured = await measure(page);
      await page.waitForTimeout(100);
      await page.screenshot({ path: path.join(OUT, file) });
      await page.close();
      checks[file] = measured;
      index.push({ file, address, says, width, height, rail, ...measured });
      for (const each of measured.found) problems.push(file + ": " + each);
    }
  }
}
/** Open every Section that is closed, as he would one by one. */
const openAll = async (page) => {
  for (let i = 0; i < 16; i++) {
    const button = page.locator('section.sec button.secw[aria-expanded="false"]').first();
    if ((await button.count()) === 0) break;
    await button.click();
    await page.waitForTimeout(200);
  }
  await page.waitForTimeout(300);
};
const open = (name) => async (page) => {
  const button = page.locator('section.sec[data-section="' + name + '"] button.secw[aria-expanded="false"]');
  if ((await button.count()) > 0) await button.click();
  await page.waitForTimeout(500);
};

const P = "/p/lantern";
/** The levels: every one and every tab of it. */
const LEVELS = [
  ["products", "/", "Products: every Product, one row each"],
  ["product", P, "Product, its first tab"],
  ["product-outcomes", P + "?tab=outcomes", "Product, Outcomes tab"],
  ["product-releases", P + "?tab=releases", "Product, Releases tab"],
  ["product-features", P + "?tab=features", "Product, Features tab"],
  ["product-runs", P + "?tab=runs", "Product, Runs tab: where a pause is lifted"],
  ["outcome", P + "/o/OUT-2", "Outcome OUT-2, its first tab"],
  ["outcome-features", P + "/o/OUT-2?tab=features", "Outcome, Features tab"],
  ["outcome-runs", P + "/o/OUT-2?tab=runs", "Outcome, Runs tab"],
  ["release", P + "/r/REL-2", "Release REL-2, its first tab"],
  ["release-features", P + "/r/REL-2?tab=features", "Release, Features tab"],
  ["release-runs", P + "/r/REL-2?tab=runs", "Release, Runs tab"],
  ["feature", P + "/f/FEA-9", "Feature FEA-9, its first tab"],
  ["feature-tasks", P + "/f/FEA-9?tab=tasks", "Feature, Tasks tab"],
  ["feature-runs", P + "/f/FEA-9?tab=runs", "Feature, Runs tab"],
  ["task", P + "/t/TSK-9?f=FEA-9", "Task TSK-9, its first tab"],
  ["task-runs", P + "/t/TSK-9?f=FEA-9&tab=runs", "Task, Runs tab"],
];
/** Every other page and every tab of it. */
const REST = [
  ["needs", P + "/needs", "Needs you"],
  ["needs-confirm", P + "/needs?tab=vet", "Needs you, Yours to confirm tab"],
  ["need", P + "/needs/ASK-2", "One ask"],
  ["need-secret", P + "/needs/ASK-4", "One ask, for a secret"],
  ["changed", P + "/changed", "What changed, the product itself"],
  ["changed-management", P + "/changed?tab=management", "What changed, the project management"],
  ["changed-open", P + "/changed?tab=product&change=c-4f2a91c07b3e", "What changed, one change opened to its difference"],
  ["history", P + "/history", "History"],
  ["history-thing", P + "/history?thing=FEA-9", "History of one thing"],
  ["run", P + "/run/RUN-7", "A run, its first tab"],
  ["run-package", P + "/run/RUN-7?tab=package", "A run, Package tab"],
  ["run-commands", P + "/run/RUN-7?tab=commands", "A run, Commands tab"],
  ["measures", P + "/measures", "Measures, Velocity"],
  ["measures-pace", P + "/measures?tab=pace", "Measures, Pace"],
  ["measures-estimate", P + "/measures?tab=estimate", "Measures, Estimate"],
  ["cost", P + "/cost", "Cost, Last figure"],
  ["cost-comes", P + "/cost?tab=comes", "Cost, What it comes to"],
  ["cost-budgets", P + "/cost?tab=budgets", "Cost, Budgets"],
  ["configure", P + "/configure", "Configure, Budget and dates"],
  ["configure-outcomes", P + "/configure?tab=outcomes", "Configure, Outcomes"],
  ["configure-releases", P + "/configure?tab=releases", "Configure, Releases"],
  ["configure-features", P + "/configure?tab=features", "Configure, Features"],
  ["configure-tasks", P + "/configure?tab=tasks", "Configure, Tasks"],
  ["configure-stands", P + "/configure?tab=stands", "Configure, What stands"],
  ["configure-documents", P + "/configure?tab=documents", "Configure, Documents"],
  ["leaving", P + "/leaving", "Can I leave?"],
  ["limits", P + "/limits", "Limits"],
  ["outside", P + "/outside", "From outside"],
  ["report", P + "/report", "Report"],
  ["variations", P + "/variations?of=FEA-9", "Variations of FEA-9, side by side"],
  ["machines", "/machines", "Machines"],
  ["tokens", "/tokens", "Tokens"],
  ["terminals", "/terminals", "Open coding agent sessions"],
];
const WIDE = { sizes: [[1440, 900]], rails: ["folded"] };

try {
  // The work going: every level, every tab, every other page.
  for (const [name, address, says] of LEVELS) await shot(name + "-going", address, says + "; the work going");
  for (const [name, address, says] of REST) await shot(name, address, says);
  await shot("product-variation-a", P + "?v=2", "Product, its own variation A in view (line 2)");
  // Opened, as he would: a document whole, the other documents, every Section of a page.
  await shot("product-vision-open", P, "Product, its Vision opened: the document whole, at the page's width", { ...WIDE, act: open("vision") });
  await shot("product-other-documents-open", P, "Product, Other documents opened", { ...WIDE, act: open("other-documents") });
  await shot("product-other-document-chosen", P, "Product, Other documents opened and one chosen: the document whole under its row", {
    ...WIDE,
    act: async (page) => {
      await open("other-documents")(page);
      await page.locator(".docs .vd button.vdw").first().click();
      await page.waitForTimeout(500);
    },
  });
  await shot("outcome-no-document", P + "/o/OUT-3", "An Outcome with no document: one Section saying so, not a blank screen", WIDE);
  await shot("products-needs-open", "/", "Products, with Needs you opened", { ...WIDE, act: open("needs") });
  for (const [name, address, says] of [...LEVELS, ...REST]) await shot(name + "-all-open", address, says + "; every Section opened", { ...WIDE, act: openAll });
  await shot("menu", P, "The Menu, with where the record is stored up to at its foot", { ...WIDE, act: async (page) => page.click("#where .menub") });

  // Paused by him.
  await post("pause", { product: "lantern" });
  for (const [name, address, says] of LEVELS) await shot(name + "-paused", address, says + "; paused by him");
  await post("resume", { product: "lantern" });

  // Stopped at a reached budget: the Product's own, set under what is spent.
  await post("change", { product: "lantern", thing: "lantern", cap_cents: 60000 });
  for (const [name, address, says] of LEVELS) await shot(name + "-budget", address, says + "; stopped at a reached budget");
  await shot("leaving-budget", P + "/leaving", "Leaving, stopped at a reached budget: where the work stands as figures", WIDE);
  await shot("product-budget-1280", P, "Product, stopped at a reached budget, at 1280 wide", { sizes: [[1280, 800]], rails: ["folded", "open"] });
  await shot("product-budget-landing", P + "#budget", "Product, where the banner's mark lands: its Budget", WIDE);
  await post("change", { product: "lantern", thing: "lantern", cap_cents: 300000 });

  // A record that takes no change.
  await dev("record?product=lantern");
  await shot("needs-record-moved", P + "/needs", "Needs you, with a record moved by another hand", WIDE);
  await shot("history-record-moved", P + "/history#record", "History, where the record's mark lands", WIDE);

  // The made-up Thimble is brought in, and what Provost made of it comes back for him to confirm.
  await post("make", { kind: "product", bring_in: true, words: "Bring in ../thimble and keep its numbering." });
  await dev("bring?product=thimble&state=studying");
  await shot("brought-studying", "/p/thimble/brought", "What Provost made of it, while it is studying", WIDE);
  await dev("bring?product=thimble&state=to_vet");
  await shot("product-to-confirm", "/p/thimble", "Product tab of a brought-in Product not yet confirmed");
  await shot("brought", "/p/thimble/brought", "What Provost made of it, his to confirm");
  await shot("brought-all-open", "/p/thimble/brought", "What Provost made of it; every Section opened", { ...WIDE, act: openAll });
  await shot("needs-confirm-thimble", "/p/thimble/needs?tab=vet", "Needs you, Yours to confirm, with one to confirm", WIDE);
  await shot("needs-thimble", "/p/thimble/needs", "Needs you of a Product with nothing asked and one thing to confirm: it is on the list", WIDE);
  await shot("products-to-confirm", "/", "Products, with one brought in and not yet confirmed", WIDE);
} finally {
  await browser.close();
  kernel.kill("SIGTERM");
}

const lines = ["# Pictures of items 262 and 263", "", "Taken by `hud/dev/sections-shots.mjs` against the stand-in kernel (made-up Products: Lantern, Thimble, Quill).", "Name: page, tab, state, width, and whether \"You and Provost\" is folded or open. 1440 is 1440x900; 1100 is 1100x800.", "", "| Picture | Address | What it shows | Banner mark | Sections (+ open, - closed) | Measured |", "|---|---|---|---|---|---|"];
for (const row of index) lines.push("| " + [row.file, "`" + row.address + "`", row.says + "; " + row.width + "x" + row.height + ", rail " + row.rail, row.mark || "none", row.sections || "none", row.found.join("; ") || "nothing wrong"].join(" | ") + " |");
fs.writeFileSync(path.join(OUT, "INDEX.md"), lines.join("\n") + "\n");
fs.writeFileSync(path.join(OUT, "checks.json"), JSON.stringify(checks, null, 1));
console.log(index.length + " pictures in " + OUT);
console.log(problems.length === 0 ? "nothing found" : problems.join("\n"));
