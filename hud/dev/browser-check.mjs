// A check in a real browser, against a running kernel: he signs in by the page's own form, every
// view is photographed, he signs out by the Menu's form, and (given a setup link) sets a password
// by that page's form. It is here because a form posted by curl proves nothing about a browser:
// what a browser sends as a form's Origin depends on the headers the kernel answers with.
//
//   node dev/browser-check.mjs <origin> <password> <folder for the photographs> [name=/address ...] [--setup <link> <new password>]
//
// The frame it walks is the one of items 247 to 251: every level's page is its tabs (links, ?tab=), the one Menu
// in the top bar holds what a page can do and where it leads, "You and Provost" is folded away until its toggle in
// the top bar is pressed, and the breadcrumb is links going back. So a control that was on the page is pressed in
// the Menu here, and the right rail is opened by its toggle before its box is used.
//
// A view named "terminal" (terminal=/p/<product>, or a Feature's or Task's address) is more than a photograph:
// "Open Claude Code here" is pressed in that page's Menu, a made-up word is typed into the terminal key by key, the
// word is waited for on the terminal's screen, and it is photographed at 1440 wide, at a phone's width, and
// again after a reload (the same session, drawn again from what the kernel holds). The session is then ended
// by the page's own End. The word reaches whatever program the kernel runs there and is never sent as a prompt:
// Enter is not pressed.
//
// A view named "window" (window=/p/<product>, a Product whose line has a DEV address) is the window on DEV: the
// "See it on DEV" is looked for in the page's Menu, the kernel is asked for the window's one-time address as that button asks,
// and the tab goes there. On the product's own page the code must be gone from the address, Provost's frame must be
// there with what changed on the screen and its numbered marks; a thing is pointed at (the click must not reach the
// product), words are sent from the box, and the window is folded (the product then works as itself). It is
// photographed open, after pointing and speaking, and folded.
//
// A view named "flip" (flip=/p/<product>/f/<feature>?v=<n>, n a variation that is on DEV) is the window's flip: the
// window is opened over that variation's DEV, must name it and show a line not on DEV as no button; the main line
// is pressed in its switch, and the tab must arrive on the main line's DEV with the window open there.
//
// A view named "use" (use=/p/<product>/f/<feature>, a Feature of a Product whose turns are played by the stand-in
// agent) is the step used as he would, by the pages' own controls: his words typed in the right rail and sent with
// Enter, Provost's reply waited for and taken back; a default kept and a secret given on what needs him; a change
// ticked as vetted, opened to git's difference, and all marked seen; what stands changed and lifted; a Task made
// from his words; a paste given from outside; a new Product made at the glance. Each is checked on the page and
// in what the kernel then answers, and the made-up secret's value is looked for in every page it could reach.
//
// A view named "use6" (use6=/p/<product>, a Product with variations) is step 6 used the same way: the Variations
// line opened and a variation started from made-up words; "Compare side by side" followed; the confirm of a line
// that is not on DEV opened and closed with "Not now", nothing pressed (the kernel is then asked that the line is
// still not on DEV); and, on the Product of the glance that is his to confirm, "It reads right" pressed. It says
// at the end what it did: the variation it started and the confirming stay in that kernel's record.
//
// A view named "last" (last=/p/<product>, the demonstration's Lantern) is what the last pass added, used by the
// pages' own controls: the glance saying whose work is held; Pause and Resume in the Product's Menu; a stop below
// him pressed in the rail; the mic's notice opened and declined; a text file given with his words; the Documents
// tab, one document opened, edited and saved; "Delete <name>…" opened to what the kernel says would go, and
// cancelled; the Product's machines on its cost page; the record's notices at the head of history; a token's line of
// work; a run's model; and Leaving. It changes that kernel's record (the words, the file, the edit) and says so.
//
// A view named "focus" (focus=/p/<product>, the demonstration's Lantern or any Product with an Outcome, a Release, a
// Feature, a Task and a run) is one focus per screen, walked: the top bar in its order with no clock; each level's
// tabs, by their links, with the address, the breadcrumb and a reload following; what left the pages found in the
// Menu, by place, and not on the page; the Runs tab of an Outcome, a Release, a Feature and a Task against what the
// kernel answers; the Product tab's Budget and the Release's "Budget and dates", opened and cancelled; the
// breadcrumb of every address in the plan's table, each part before the last pressed; and the frame at 1440, 1100
// and 390 wide. Every level and tab is photographed. It writes nothing to the kernel's record; the fold of the
// rail is left as the browser check's own browser kept it.
// Any other name (variations=/p/<product>/variations, feature=/p/<product>/variations?of=FEA-9,
// brought=/p/<product>/brought, ...) is that address photographed inside the frame.
//
// Chrome is taken from $CHROME, else from Playwright's cache. Node 22 or newer (WebSocket, fetch).
// It exits 0 when every step went as it should, 1 otherwise, saying which did not.

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";

const words = process.argv.slice(2);
const setupAt = words.indexOf("--setup");
const setup = setupAt >= 0 ? { link: words[setupAt + 1], password: words[setupAt + 2] } : null;
const [origin, password, out, ...views] = setupAt >= 0 ? words.slice(0, setupAt) : words;
if (!origin || !password || !out || (setup && (!setup.link || !setup.password))) {
  console.error("usage: node dev/browser-check.mjs <origin> <password> <folder> [name=/address ...] [--setup <link> <new password>]");
  process.exit(2);
}

function chromePath() {
  if (process.env.CHROME) return process.env.CHROME;
  const cache = join(homedir(), ".cache", "ms-playwright");
  if (existsSync(cache)) {
    for (const folder of readdirSync(cache).filter((name) => name.startsWith("chromium-")).sort().reverse()) {
      const found = join(cache, folder, "chrome-linux64", "chrome");
      if (existsSync(found)) return found;
    }
  }
  return null;
}

const chrome = chromePath();
if (chrome === null) {
  console.error("browser-check: no Chrome was found; set CHROME to its path");
  process.exit(2);
}

mkdirSync(out, { recursive: true });
const profile = mkdtempSync(join(tmpdir(), "provost-browser-check."));
const port = 9300 + Math.floor(Math.random() * 300);
const child = spawn(chrome, ["--headless", "--no-sandbox", "--disable-gpu", "--hide-scrollbars", "--window-size=1440,900", "--remote-debugging-port=" + port, "--user-data-dir=" + profile, "about:blank"], { stdio: "ignore" });
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const failures = [];
const said = [];

function check(what, ok, found) {
  console.log((ok ? "ok    " : "WRONG ") + what + (ok ? "" : ": " + found));
  if (!ok) failures.push(what);
}

try {
  let target;
  for (let i = 0; i < 50 && !target; i++) {
    await sleep(200);
    try {
      target = (await (await fetch("http://127.0.0.1:" + port + "/json")).json()).find((t) => t.type === "page");
    } catch {
      // Chrome is still starting.
    }
  }
  if (!target) throw new Error("Chrome did not start");
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done) => socket.addEventListener("open", done));
  let id = 0;
  const waiting = new Map();
  // The pages a tab holds, each with its own place to run a check in: the top page, and Provost's frame inside a DEV page.
  let contexts = [];
  socket.addEventListener("message", (message) => {
    const data = JSON.parse(message.data);
    if (data.method === "Runtime.executionContextCreated") contexts.push(data.params.context);
    else if (data.method === "Runtime.executionContextsCleared") contexts = [];
    else if (data.method === "Runtime.executionContextDestroyed") contexts = contexts.filter((c) => c.id !== data.params.executionContextId);
    if (data.id && waiting.has(data.id)) {
      waiting.get(data.id)(data);
      waiting.delete(data.id);
    } else if (data.method === "Runtime.exceptionThrown" || (data.method === "Runtime.consoleAPICalled" && data.params.type === "error") || (data.method === "Log.entryAdded" && data.params.entry.level === "error")) {
      // A browser asks for a site's icon by itself; Provost has none, and that is not a fault of a page.
      // And the walk of one focus asks for a Feature that is not there, to see the breadcrumb of "Not found".
      if (!JSON.stringify(data.params).includes("/favicon.ico") && !JSON.stringify(data.params).includes("FEA-999999")) said.push(JSON.stringify(data.params).slice(0, 500));
    }
  });
  const send = (method, params = {}) =>
    new Promise((done) => {
      const n = ++id;
      waiting.set(n, done);
      socket.send(JSON.stringify({ id: n, method, params }));
    });
  const evaluate = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result?.result?.value;
  const address = () => evaluate("location.pathname + location.search");
  const text = () => evaluate("document.body ? document.body.innerText : ''");
  const go = async (path) => {
    await send("Page.navigate", { url: path.startsWith("http") ? path : origin + path });
    await sleep(1800);
  };
  const photograph = async (name) => {
    const shot = await send("Page.captureScreenshot", { format: "png" });
    writeFileSync(join(out, name + ".png"), Buffer.from(shot.result.data, "base64"));
    writeFileSync(join(out, name + ".txt"), (await text()) ?? "");
  };
  /** Types into a field as he would and sends the form it is in, as the browser itself sends it. */
  const fill = (fields) =>
    evaluate(
      "(() => { const fields = " +
        JSON.stringify(fields) +
        "; let form = null; for (const [id, value] of Object.entries(fields)) { const box = document.getElementById(id); if (!box) return 'no field ' + id; box.value = value; form = box.form; } form.requestSubmit(); return 'sent'; })()",
    );

  const until = async (expression, ms = 10000) => {
    for (let waited = 0; waited < ms; waited += 200) {
      if (await evaluate(expression)) return true;
      await sleep(200);
    }
    return false;
  };
  /** The one Menu, opened by its button in the top bar; true once it is drawn. */
  const openMenu = async () => {
    if (await evaluate("document.getElementById('menu') !== null")) return true;
    await evaluate("document.querySelector('#where .menub')?.click()");
    return until("document.getElementById('menu') !== null", 3000);
  };
  const closeMenu = async () => {
    if (await evaluate("document.getElementById('menu') !== null")) await evaluate("document.querySelector('#where .menub')?.click()");
    await until("document.getElementById('menu') === null", 2000);
  };
  /** Presses a control of the Menu, opening it first; false when the Menu has none such. */
  const pressInMenu = async (selector) => {
    await openMenu();
    return (await evaluate("(() => { const b = document.querySelector(" + JSON.stringify("#menu " + selector) + "); if (!b || b.disabled) return false; b.click(); return true; })()")) === true;
  };
  /** "You and Provost", folded away until he opens it: opened by its toggle in the top bar, where it is not open. */
  const openRail = async () => {
    await until("document.querySelector('#where .t-fold') !== null", 4000);
    await evaluate("(() => { const f = document.querySelector('#where .t-fold'); if (f && f.getAttribute('aria-expanded') === 'false') f.click(); })()");
    return until("document.querySelector('#talk textarea') !== null && document.querySelector('#talk textarea').getClientRects().length > 0", 4000);
  };
  const screenText = "(document.querySelector('.termbox .xterm-rows')?.innerText ?? '').replaceAll('\\u00a0', ' ')";

  /** His terminal, opened by the page's own button, typed into, seen, photographed, found again, ended. */
  const terminal = async (name, path) => {
    await go(path);
    check("Open Claude Code here is not on the page at " + path + " itself", (await evaluate("document.querySelector('.main button.openclaude') === null")) === true, "");
    const pressed = await pressInMenu("button.openclaude");
    check("the Menu at " + path + " has Open Claude Code here", pressed === true, (await evaluate("document.getElementById('menu')?.innerText ?? 'no Menu'"))?.slice(0, 300));
    const opened = await until("location.pathname.includes('/terminal/')");
    check("pressing it goes to a terminal's own address", opened, (await address()) + " | " + ((await text()) ?? "").slice(-300));
    if (!opened) return;
    const at = await address();
    const live = await until("document.querySelector('.termfoot .lv:not(.off)') !== null && document.querySelector('.termbox .xterm-rows') !== null");
    check("the terminal is drawn by xterm and its stream is live", live, ((await text()) ?? "").slice(-300));
    const word = "lantern" + "abcdefghij"[Math.floor(Math.random() * 10)] + "word";
    await evaluate("document.querySelector('.termbox textarea')?.focus()");
    for (const letter of word) {
      const key = { key: letter, code: "Key" + letter.toUpperCase(), windowsVirtualKeyCode: letter.toUpperCase().charCodeAt(0) };
      await send("Input.dispatchKeyEvent", { type: "keyDown", text: letter, ...key });
      await send("Input.dispatchKeyEvent", { type: "keyUp", ...key });
    }
    const seen = await until(screenText + ".includes(" + JSON.stringify(word) + ")");
    check("a word typed key by key comes back on the terminal's screen", seen, await evaluate(screenText));
    await photograph(name);
    await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 2, mobile: true });
    await sleep(900);
    await photograph(name + "-phone");
    await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
    await go(at);
    const again = await until(screenText + ".includes(" + JSON.stringify(word) + ")");
    check("a reload at the same address finds the same session, drawn again", again, await evaluate(screenText));
    await photograph(name + "-again");
    await evaluate("document.querySelector('.termpage button.end')?.click()");
    const ended = await until("document.querySelector('.termfoot .ended') !== null");
    check("End ends the session and the page says so", ended, ((await text()) ?? "").slice(-300));
    await photograph(name + "-ended");
  };

  /** The window on DEV, over the product's own page: opened, pointed with, spoken through, folded. */
  const windowOnDev = async (name, path) => {
    await go(path);
    check("the Menu at " + path + " has See it on DEV", (await openMenu()) && (await evaluate("document.querySelector('#menu button.seedev') !== null")) === true, (await evaluate("document.getElementById('menu')?.innerText ?? 'no Menu'"))?.slice(0, 300));
    await closeMenu();
    const product = path.split("/")[2];
    const opened = await evaluate(
      "fetch('/api/window/open', { method: 'POST', headers: { 'Content-Type': 'application/json', 'Idempotency-Key': crypto.randomUUID() }, body: JSON.stringify({ product: " + JSON.stringify(product) + " }) }).then((r) => r.json()).then((b) => b.address ?? JSON.stringify(b))",
    );
    check("the kernel gives the window's address on DEV, carrying a one-time code", typeof opened === "string" && opened.includes("#provost="), opened);
    if (typeof opened !== "string" || !opened.includes("#provost=")) return;
    await send("Page.navigate", { url: opened });
    const framed = await until("document.getElementById('provost-window-frame') !== null && document.getElementById('provost-window-frame').getBoundingClientRect().width > 300", 8000);
    check("the product's page on DEV holds Provost's frame, open", framed, ((await text()) ?? "").slice(0, 200));
    check("the code is gone from the address", (await evaluate("location.hash")) === "", await evaluate("location.href"));
    const inFrame = async (expression) => {
      const context = contexts.find((c) => c.origin === new URL(origin).origin && c.auxData?.isDefault && c.auxData?.type !== "worker");
      if (!context) return undefined;
      return (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true, contextId: context.id })).result?.result?.value;
    };
    const frameUntil = async (expression, ms = 8000) => {
      for (let waited = 0; waited < ms; waited += 200) {
        if (await inFrame(expression)) return true;
        await sleep(200);
      }
      return false;
    };
    const frameText = () => inFrame("document.body.innerText");
    check("the window draws the breadcrumb, the Product's one line and what changed on this screen, and none of the banner's figures (item 258)", await frameUntil("/on DEV/.test(document.body.innerText) && /changed on this screen/i.test(document.body.innerText) && document.querySelector('.wstrip a.sj') !== null && !/velocity|estimate for completion/i.test(document.body.innerText) && document.querySelector('.wstrip .m') === null"), await frameText());
    check("the product's page carries the numbered marks", await until("document.querySelectorAll('[data-provost-dot]').length > 0", 4000), await evaluate("document.querySelectorAll('[data-provost-dot]').length"));
    await photograph(name);
    writeFileSync(join(out, name + "-frame.txt"), (await frameText()) ?? "");

    // He points at the product's button: the click is taken as pointing and does not reach the product.
    await inFrame("document.querySelector('button.pt').click()");
    await sleep(400);
    const spot = await evaluate("(() => { const b = document.querySelector('[data-provost-label], button'); const r = b.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2, was: document.body.innerText }; })()");
    for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: spot.x, y: spot.y, button: type === "mouseMoved" ? "none" : "left", clickCount: type === "mouseMoved" ? 0 : 1 });
    check("About follows the thing pointed at", await frameUntil("/picked by you|selected for you/.test(document.querySelector('.lvb')?.innerText ?? '') && !/this screen/.test(document.querySelector('.lvb .l2')?.innerText ?? '')"), await inFrame("document.querySelector('.lvb')?.innerText"));
    check("the click that pointed did not reach the product", (await evaluate("document.body.innerText")) === spot.was, await evaluate("document.body.innerText"));
    const words = "Put the newest page first in the list, not second.";
    await inFrame("(() => { const box = document.querySelector('.sayrow textarea'); box.value = " + JSON.stringify(words) + "; box.dispatchEvent(new InputEvent('input', { bubbles: true })); box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); })()");
    check("his words, sent from the window, are in its conversation with what he pointed at", await frameUntil("document.querySelector('.wt').innerText.includes(" + JSON.stringify(words) + ") && /pointing at/.test(document.querySelector('.wt').innerText)"), await inFrame("document.querySelector('.wt').innerText"));
    await sleep(1500);
    const mark = await inFrame("document.querySelector('.lvb .l1')?.innerText ?? ''");
    await photograph(name + "-pointed");

    // Folded, the product works as itself.
    await inFrame("[...document.querySelectorAll('button.fold')].pop().click()");
    const folded = await until("document.getElementById('provost-window-frame').getBoundingClientRect().height <= 40 && document.querySelectorAll('[data-provost-dot]').length === 0", 4000);
    check("folded, the frame is a small tab and no mark stays on the product", folded, await evaluate("JSON.stringify(document.getElementById('provost-window-frame').getBoundingClientRect())"));
    for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: spot.x, y: spot.y, button: "left", clickCount: 1 });
    await sleep(300);
    check("folded, a click reaches the product", (await evaluate("document.body.innerText")) !== spot.was, await evaluate("document.body.innerText"));
    await photograph(name + "-folded");

    // Back in the HUD, the kernel's own record of those words: about the thing he pointed at, with what he pointed at kept.
    await go(path);
    const kept = ((await evaluate("fetch(" + JSON.stringify("/api/conversation?product=" + product) + ").then((r) => r.json())")).says ?? []).filter((s) => s.text === words && s.from === "window").pop();
    check("the kernel keeps those words about the thing pointed at, not about the Product", kept != null && kept.pointed != null && typeof kept.pointed.mark === "string" && String(mark).includes(kept.pointed.mark) && kept.level?.id === kept.pointed.mark && (kept.replies ?? []).some((r) => r.placed?.kind === "task"), JSON.stringify({ about: kept?.about, level: kept?.level, pointed: kept?.pointed, shown: mark }).slice(0, 500));
  };

  /**
   * The flip in the window on DEV. `path` is a thing's page with a variation that is on DEV in view
   * (flip=/p/lantern/f/FEA-9?v=4): the window is opened over that variation's DEV, must name it, must show a line
   * that is not on DEV as no button, and a press on the main line must take the tab to the main line's DEV with
   * the window open there, naming the main line.
   */
  const flipOnDev = async (name, path) => {
    await go(path);
    const product = path.split("/")[2];
    const line = Number(new URL(path, origin).searchParams.get("v"));
    const opened = await evaluate(
      "fetch('/api/window/open', { method: 'POST', headers: { 'Content-Type': 'application/json', 'Idempotency-Key': crypto.randomUUID() }, body: JSON.stringify({ product: " + JSON.stringify(product) + ", line: " + JSON.stringify(line) + " }) }).then((r) => r.json()).then((b) => b.address ?? JSON.stringify(b))",
    );
    check("the kernel gives the window's address on the variation's DEV", typeof opened === "string" && opened.includes("#provost="), opened);
    if (typeof opened !== "string" || !opened.includes("#provost=")) return;
    const first = new URL(opened).origin;
    await send("Page.navigate", { url: opened });
    const frameIn = async (expression) => {
      const context = contexts.filter((c) => c.origin === new URL(origin).origin && c.auxData?.isDefault && c.auxData?.type !== "worker").pop();
      if (!context) return undefined;
      return (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true, contextId: context.id })).result?.result?.value;
    };
    const frameUntil = async (expression, ms = 8000) => {
      for (let waited = 0; waited < ms; waited += 200) {
        if (await frameIn(expression)) return true;
        await sleep(200);
      }
      return false;
    };
    check("the window over the variation's DEV names the variation", await frameUntil("/variation [A-Z]/.test(document.body.innerText) && document.querySelector('.wv .lt') !== null"), await frameIn("document.body.innerText.slice(0, 300)"));
    check("its own line is marked, and a line not on DEV is no button", (await frameIn("document.querySelector('.wv .lt .on') !== null && document.querySelector('.wv .lt .off') !== null && document.querySelector('.wv .lt button.off') === null")) === true, await frameIn("document.querySelector('.wv')?.innerHTML"));
    await photograph(name);
    await frameIn("document.querySelector('.wv .lt button').click()");
    const moved = await until("location.origin !== " + JSON.stringify(first) + " && location.hash === '' && document.getElementById('provost-window-frame') !== null", 10000);
    check("a press on a line that is on DEV takes the tab to that line's DEV, the code gone from the address", moved, await evaluate("location.href"));
    check("the window is open there and names the main line", await frameUntil("/main line/.test(document.body.innerText) && document.querySelector('.wv .lt .on') !== null"), await frameIn("document.body.innerText.slice(0, 300)"));
    await photograph(name + "-flipped");
  };

  /** The step used as he would, by the pages' own controls. `path` is a Feature's page. */
  const useIt = async (name, path) => {
    const product = path.split("/")[2];
    const feature = path.split("/").pop();
    const base = "/p/" + product;
    const api = (at) => evaluate("fetch(" + JSON.stringify(at) + ").then((r) => r.json())");
    const has = (words) => evaluate("document.body.innerText.includes(" + JSON.stringify(words) + ")");
    /** Presses the first button or link that reads exactly so, inside `within` when given. */
    const press = (label, within = "body") =>
      evaluate("(() => { const all = [...document.querySelectorAll(" + JSON.stringify(within) + ")].flatMap((box) => [...box.querySelectorAll('button, a')]); const found = all.find((b) => b.innerText.trim() === " + JSON.stringify(label) + " && !b.disabled); if (!found) return false; found.click(); return true; })()");
    /** Types into the box with that label, as a keyboard would: the page hears an input. */
    const type = (label, value) =>
      evaluate(
        "(() => { const box = document.querySelector('[aria-label=" + JSON.stringify(label).replaceAll("'", "\\'") + "]'); if (!box) return false; const proto = box instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype; Object.getOwnPropertyDescriptor(proto, 'value').set.call(box, " +
          JSON.stringify(value) +
          "); box.dispatchEvent(new InputEvent('input', { bubbles: true })); return true; })()",
      );
    const enter = (label) => evaluate("document.querySelector('[aria-label=" + JSON.stringify(label) + "]').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))");

    // His words, in the right rail of the Feature's page: kept, answered by a turn, placed, and taken back.
    await go(path);
    check("'You and Provost' opens by its toggle in the top bar", await openRail(), await evaluate("document.querySelector('#where .right')?.innerText"));
    const words = "Show the page's title in bold.\nNothing else on the list changes.";
    check("the right rail has the box", (await type("Ask or tell Provost", words)) === true, ((await text()) ?? "").slice(-200));
    await enter("Ask or tell Provost");
    check("his words are in the rail as he wrote them, both lines", await until("[...document.querySelectorAll('.rail-r, aside, body')].some((b) => b.innerText.includes(" + JSON.stringify(words) + "))"), ((await text()) ?? "").slice(-400));
    const said = await api("/api/conversation?product=" + product + "&thing=" + feature);
    const mine = (said.says ?? []).find((s) => s.text === words);
    check("the kernel kept them word for word, at the Feature", mine !== undefined && mine.level.id === feature, JSON.stringify((said.says ?? []).map((s) => s.text)));
    const answered = await until("(() => { const all = [...document.querySelectorAll('.pv')]; const last = all[all.length - 1]; return !!last && [...last.querySelectorAll('button')].some((b) => b.innerText.trim() === 'take it back') && /TSK-[0-9]+/.test(last.innerText); })()", 30000);
    check("Provost's reply arrives without a reload, with what it made and 'take it back'", answered, ((await text()) ?? "").slice(-500));
    await photograph(name + "-said");
    await evaluate("(() => { const all = [...document.querySelectorAll('.pv')]; [...all[all.length - 1].querySelectorAll('button')].find((b) => b.innerText.trim() === 'take it back').click(); })()");
    const back = await until("/Put back|Left as it is|was left|put back/i.test(document.body.innerText)", 10000);
    check("'take it back' says what was put back or what was left, and why", back, ((await text()) ?? "").slice(-500));
    await photograph(name + "-taken-back");

    // A Task from his words alone, at the head of the list on the Feature's Tasks tab.
    await go(path + (path.includes("?") ? "&" : "?") + "tab=tasks");
    check("the Feature's Tasks tab has '+ New Task'", (await press("+ New Task")) === true, "");
    const taskWords = "A made-up Task from the browser check";
    await type("In your words", taskWords);
    await evaluate("document.querySelector('form.nf.new').requestSubmit()");
    check("the new Task is in the Feature's list", await until("[...document.querySelectorAll('table, .card')].some((b) => b.innerText.includes(" + JSON.stringify(taskWords) + ") && !b.querySelector('form.nf.new'))", 8000), ((await text()) ?? "").slice(0, 600));

    // What needs him: a default kept, a secret given.
    await go(base + "/needs");
    const before = await api("/api/needs?product=" + product);
    await photograph(name + "-needs");
    if ((before.vet?.defaults ?? []).length > 0) {
      // What ran on a default is on the page's other tab, "Yours to confirm" (item 258; the word is of item 262).
      await go(base + "/needs?tab=vet");
      await photograph(name + "-needs-vet");
      await press("Keep");
      const kept = await until("true", 1500) && (await api("/api/needs?product=" + product)).vet.defaults.length === before.vet.defaults.length - 1;
      check("'Keep' on a choice that ran on its default takes it off the list, and the banner's number does not move", kept && (await api("/api/needs?product=" + product)).frame.banner.needs.holding === before.frame.banner.needs.holding, JSON.stringify((await api("/api/needs?product=" + product)).vet));
    }
    const key = (before.asks ?? []).find((a) => a.gives === "secret" && a.state === "open");
    if (key) {
      const value = "not-a-real-key-" + Math.floor(Math.random() * 1e9);
      await go(key.href);
      await photograph(name + "-need");
      check("the ask's page has the secret's box", (await type("The secret's value", value)) === true, ((await text()) ?? "").slice(0, 400));
      await evaluate("document.querySelector('form.give.secret').requestSubmit()");
      check("the secret given, he is back at the list", await until("location.pathname.endsWith('/needs')", 8000), await address());
      const after = await api("/api/needs?product=" + product);
      check("the ask is settled and the banner follows", after.frame.banner.needs.holding === before.frame.banner.needs.holding - 1 && !after.asks.some((a) => a.id === key.id), JSON.stringify(after.frame.banner.needs));
      let found = [];
      for (const at of ["/api/needs?product=" + product + "&ask=" + key.id, "/api/configure?product=" + product, "/api/history?product=" + product, "/api/conversation?product=" + product, "/api/changed?product=" + product]) {
        if (JSON.stringify(await api(at)).includes(value)) found.push(at);
      }
      await go(base + "/configure?tab=stands");
      if (((await text()) ?? "").includes(value)) found.push("the Configure page");
      check("the secret's value is in no read and on no page, and its name is listed under Configure", found.length === 0 && (await has(key.secret_name)), found.join(", ") + " | " + ((await text()) ?? "").slice(-300));
    }

    // What stands: its words changed, then lifted.
    await go(base + "/configure?tab=stands");
    const stands = (await api("/api/configure?product=" + product)).stands ?? [];
    if (stands.length > 0) {
      const row = stands[0];
      await press("Change", ".card");
      await type("Words of " + row.id, row.text + " Ever.");
      await press("Save", ".card");
      check("what stands, changed by him, reads so on the page and in the kernel", (await until("document.body.innerText.includes(" + JSON.stringify(row.text + " Ever.") + ")", 6000)) && (await api("/api/configure?product=" + product)).stands[0].text === row.text + " Ever.", ((await text()) ?? "").slice(200, 700));
      await photograph(name + "-stands");
    }

    // Budget and dates: a Release's cap changed in its row.
    await go(base + "/configure");
    const cfg = await api("/api/configure?product=" + product);
    const rel = cfg.releases.find((r) => r.state === "open" && r.cap_cents !== null);
    if (rel) {
      await evaluate("(() => { const row = [...document.querySelectorAll('tr')].find((r) => r.innerText.trim().startsWith(" + JSON.stringify(rel.id) + ")); [...row.querySelectorAll('button, a')].find((b) => b.innerText.trim() === 'Change').click(); })()");
      const dollars = (rel.cap_cents + 100) / 100;
      await type("Budget of " + rel.id + ", in dollars", String(dollars));
      await press("Save");
      // The kernel is asked until the save has landed: asked at once, it may still answer the figure as it was.
      let moved = false;
      for (let waited = 0; waited < 6000 && !moved; waited += 250) {
        moved = (await api("/api/configure?product=" + product)).releases.find((r) => r.id === rel.id).cap_cents === rel.cap_cents + 100;
        if (!moved) await sleep(250);
      }
      check("a Release's cap, changed in its row under Configure, is the kernel's figure", moved, JSON.stringify((await api("/api/configure?product=" + product)).releases.find((r) => r.id === rel.id)) + " | " + ((await text()) ?? "").slice(200, 900));
    }

    // The same on the Product tab, where he looks for it (item 250): "Change" on an open Release's row of Budget.
    await go(base);
    const row = ((await api("/api/place?product=" + product)).page?.releases ?? []).find((r) => r.state === "open" && r.cap_cents !== null);
    check("the Product tab lists each open Release's budget", (await until("document.querySelector('.card.budget .bud') !== null", 6000)) === true, ((await text()) ?? "").slice(0, 600));
    if (row) {
      await evaluate("(() => { const bud = [...document.querySelectorAll('.card.budget .bud')].find((b) => b.querySelector('a.n')?.innerText.trim().startsWith(" + JSON.stringify(row.id) + ")); bud?.querySelector('button.go.change')?.click(); })()");
      const formed = await until("document.querySelector('.card.budget form.given') !== null", 4000);
      await photograph(name + "-budget");
      await evaluate("(() => { const box = document.querySelector('.card.budget form.given input[inputmode=decimal]'); if (!box) return; Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(box, " + JSON.stringify(String((row.cap_cents + 200) / 100)) + "); box.dispatchEvent(new InputEvent('input', { bubbles: true })); })()");
      await evaluate("document.querySelector('.card.budget form.given')?.requestSubmit()");
      let now = null;
      for (let waited = 0; waited < 6000 && now !== row.cap_cents + 200; waited += 500) {
        await sleep(500);
        now = ((await api("/api/place?product=" + product)).page?.releases ?? []).find((r) => r.id === row.id)?.cap_cents ?? null;
      }
      check("a Release's budget, changed on the Product tab, is the kernel's figure", formed && now === row.cap_cents + 200, JSON.stringify({ was: row.cap_cents, now }) + " | " + ((await text()) ?? "").slice(200, 900));
    }

    // What changed: one ticked as vetted, one opened to its difference, the rest marked seen.
    await go(base + "/changed");
    const was = (await api("/api/changed?product=" + product)).counts;
    await photograph(name + "-changed");
    if (was.not_vetted > 0) {
      await evaluate("document.querySelector('button.vet:not(.on)').click()");
      await sleep(1500);
      const now = (await api("/api/changed?product=" + product)).counts;
      // The work goes on while he looks, so new changes may have come: the count of vetted ones is what his tick moves.
      // A change seen and vetted folds away under 'more you have seen', so the page's own sentence is read, not the tick.
      check("a tick on 'vetted' is the kernel's: one more vetted", now.total - now.not_vetted === was.total - was.not_vetted + 1 && /confirmed by you/.test((await text()) ?? ""), JSON.stringify(was) + " then " + JSON.stringify(now) + " | " + ((await text()) ?? "").slice(200, 500));
      await press("Open ›");
      // What the kernel answers for the change he opened is what the page shows: git's difference, or, for a commit
      // that changed no file, the kernel's one sentence. Never an empty box.
      await until("new URLSearchParams(location.search).get('change') !== null", 4000);
      const opened = await evaluate("new URLSearchParams(location.search).get('change')");
      const answered = (await api("/api/changed?product=" + product + "&change=" + encodeURIComponent(opened))).difference ?? { kind: "", text: "" };
      const shown = answered.kind === "none" && answered.text.trim() !== ""
        ? await until("document.querySelector('li.open') !== null && document.querySelector('li.open').innerText.includes(" + JSON.stringify(answered.text) + ")", 6000)
        : answered.text.trim() !== "" && (await until("document.querySelector('pre, .diff') !== null && /^[+@-]/m.test(document.querySelector('pre, .diff').innerText)", 6000));
      check("'Open' shows git's difference in place, or the kernel's sentence that there is none", shown, JSON.stringify(answered).slice(0, 300) + " | " + ((await text()) ?? "").slice(200, 900));
      await photograph(name + "-difference");
      if (await press("Mark all as seen")) {
        await sleep(1500);
        check("'Mark all as seen' leaves none not seen", (await api("/api/changed?product=" + product)).counts.not_seen === 0, JSON.stringify((await api("/api/changed?product=" + product)).counts));
      }
    }

    // From outside: a paste, kept word for word and listed.
    await go(base + "/outside");
    const paste = "Feedback from a reader:\nThe list is hard to read at night.";
    await type("What came from outside", paste);
    await evaluate("document.querySelector('form.drop.out').requestSubmit()");
    const outside = (await until("document.body.innerText.includes('The list is hard to read at night.') && !document.querySelector('form.drop.out textarea').value", 8000)) && ((await api("/api/conversation?product=" + product + "&outside=true")).says ?? []).some((s) => s.text === paste);
    check("a paste from outside is kept word for word and listed", outside, ((await text()) ?? "").slice(200, 900));
    await sleep(2500);
    await photograph(name + "-outside");

    // A new Product, from the glance: his words alone, its name their first line.
    await go("/");
    await press("+ New Product");
    const made = "Quill " + Math.floor(Math.random() * 1e6);
    await type("Your words, or a spec you paste", made + "\nA made-up notebook.\nIt keeps one page a day.");
    await photograph(name + "-new-product");
    await evaluate("document.querySelector('form.newp').requestSubmit()");
    const landed = await until("/^\\/p\\/quill[^/]*\\/brought$/.test(location.pathname)", 15000);
    check("a new Product is made from his words alone, and he lands on what Provost is doing with it", landed && (await has(made)), (await address()) + " | " + ((await text()) ?? "").slice(0, 300));
    if (landed) {
      const id = (await address()).split("/")[2];
      const first = (await api("/api/conversation?product=" + id)).says ?? [];
      check("the new Product's first words are kept", first.length >= 1 && first[0].text.startsWith(made), JSON.stringify(first.map((s) => s.text)));
      await photograph(name + "-product-made");
    }
  };

  /**
   * Step 6 used as he would, by the pages' own controls. `path` is a Product's page (use6=/p/lantern): a variation
   * started from his words in the Variations line, the side-by-side view opened, the confirm of a line that is not
   * on DEV opened and closed without pressing, and "It reads right" pressed on a Product that is his to confirm.
   */
  const useSix = async (name, path) => {
    const product = path.split("/")[2];
    const api = (at) => evaluate("fetch(" + JSON.stringify(at) + ").then((r) => r.json())");
    const linesOf = async () => (await api("/api/place?product=" + product)).page?.lines ?? [];
    const did = [];

    // The Variations line of the Product, and a variation started from his words alone.
    await go(path);
    check("the navigation bar of the Product's page holds its variations", (await evaluate("document.querySelector('#navbar .lines') !== null")) === true, ((await text()) ?? "").slice(0, 300));
    const before = await linesOf();
    await evaluate("document.querySelector('#navbar button.newvar')?.click()");
    const formOpen = await until("document.querySelector('form.newv textarea') !== null", 4000);
    check("'+ New variation' opens one box in place", formOpen, ((await text()) ?? "").slice(0, 300));
    const words = "Try the list as cards, " + Math.floor(Math.random() * 1e6) + ".";
    await evaluate(
      "(() => { const box = document.querySelector('form.newv textarea'); if (!box) return false; Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set.call(box, " + JSON.stringify(words) + "); box.dispatchEvent(new InputEvent('input', { bubbles: true })); return true; })()",
    );
    await sleep(200);
    await photograph(name + "-new-variation");
    await evaluate("document.querySelector('form.newv').requestSubmit()");
    let started = null;
    for (let waited = 0; waited < 15000 && started === null; waited += 500) {
      await sleep(500);
      started = (await linesOf()).find((line) => line.words === words) ?? null;
    }
    check("a variation is started from his words, kept exactly, and is not on DEV", started !== null && started.dev.state === "not_on_dev" && (await linesOf()).length === before.length + 1, JSON.stringify(started) + " | " + ((await text()) ?? "").slice(0, 300));
    if (started !== null) did.push("started variation " + started.letter + " of " + product + " (line " + started.n + ") from the words: " + words);
    await go(path);
    await photograph(name + "-variations-line");

    // Side by side, by the line's own link.
    const compared = await evaluate("(() => { const a = document.querySelector('#navbar a.compare'); if (!a) return false; a.click(); return true; })()");
    const atCompare = compared === true && (await until("location.pathname === " + JSON.stringify("/p/" + product + "/variations") + " && document.querySelector('table.cmp, .cmp') !== null", 8000));
    check("'Compare side by side' opens the side-by-side view", atCompare, (await address()) + " | " + ((await text()) ?? "").slice(0, 300));
    await sleep(600);
    await photograph(name + "-side-by-side");
    if (atCompare) did.push("opened the side-by-side view of " + product);

    // The confirm of a line that is not on DEV: opened, read, and closed without pressing.
    const opened = await evaluate("(() => { const a = document.querySelector('a.vact.put'); if (!a) return false; a.click(); return true; })()");
    const confirm = opened === true && (await until("/[?&]put=[0-9]+/.test(location.search) && document.querySelector('.vdp.put') !== null", 8000));
    check("'Put it on DEV…' on a line not on DEV opens the confirm, at an address with put=", confirm, (await address()) + " | " + ((await text()) ?? "").slice(0, 300));
    if (confirm) {
      const put = Number(/[?&]put=([0-9]+)/.exec(await address())[1]);
      await until("document.querySelector('.vdp.put .doput, .vdp.put .err, .vdp.put .refused') !== null || /price not known/i.test(document.querySelector('.vdp.put').innerText)", 6000);
      await photograph(name + "-confirm");
      writeFileSync(join(out, name + "-confirm-words.txt"), (await evaluate("document.querySelector('.vdp.put').innerText")) ?? "");
      await evaluate("document.querySelector('.vdp.put a.notnow').click()");
      const closed = await until("!/[?&]put=/.test(location.search) && document.querySelector('.vdp.put') === null", 6000);
      const line = (await linesOf()).find((row) => row.n === put) ?? (await api("/api/place?product=" + product + "&line=" + put)).frame?.in_view;
      check("'Not now' closes the confirm, and nothing was put on DEV", closed && line?.dev?.state === "not_on_dev", (await address()) + " | " + JSON.stringify(line?.dev));
      if (closed) did.push("opened the confirm that puts line " + put + " on DEV and closed it with 'Not now', pressing nothing: it still reads " + line?.dev?.state);
    }

    // A Product that is his to confirm: what Provost made of it, and "It reads right".
    const waiting = ((await api("/api/place")).page?.products ?? []).find((row) => row.bring?.state === "to_vet") ?? null;
    check("a Product on the glance is his to confirm", waiting !== null, JSON.stringify(((await api("/api/place")).page?.products ?? []).map((row) => [row.id, row.bring?.state ?? null])));
    if (waiting !== null) {
      await go("/");
      check("its row on the glance says so and links what Provost made of it", (await evaluate("[...document.querySelectorAll('.main a.toconfirm')].some((a) => a.getAttribute('href') === " + JSON.stringify(waiting.bring.href) + " && a.innerText.includes('to confirm'))")) === true, ((await text()) ?? "").slice(0, 400));
      await go(waiting.bring.href);
      const drawn = await until("document.querySelector('.brought[data-state=to_vet] button.right') !== null", 8000);
      check("the page says what Provost made of it, for him to vet", drawn && (await evaluate("document.body.innerText.includes('What Provost made of')")) === true, ((await text()) ?? "").slice(0, 400));
      await photograph(name + "-brought");
      await evaluate("document.querySelector('.brought button.right')?.click()");
      const vetted = await until("document.querySelector('.brought[data-state=vetted] button.unvet') !== null", 10000);
      const bring = (await api("/api/place?product=" + waiting.id)).page?.bring;
      check("'It reads right' is kept by the kernel as vetted", vetted && bring?.state === "vetted" && bring?.vetted_ms != null, JSON.stringify({ state: bring?.state, vetted_ms: bring?.vetted_ms }) + " | " + ((await text()) ?? "").slice(-300));
      await photograph(name + "-vetted");
      if (vetted) did.push("pressed 'It reads right' on " + waiting.name + ": the kernel reads vetted");
    }
    console.log("use6 did, and left so: " + (did.length === 0 ? "nothing" : did.join("; ")) + ".");
  };

  /** What the last pass added, used as he would by the pages' own controls. */
  const useLast = async (name, path) => {
    const product = path.split("/")[2];
    const base = "/p/" + product;
    const api = (at) => evaluate("fetch(" + JSON.stringify(at) + ").then((r) => r.json())");
    const has = (words) => evaluate("document.body.innerText.includes(" + JSON.stringify(words) + ")");
    const press = (label, within = "body") =>
      evaluate("(() => { const all = [...document.querySelectorAll(" + JSON.stringify(within) + ")].flatMap((box) => [...box.querySelectorAll('button, a')]); const found = all.find((b) => b.innerText.trim() === " + JSON.stringify(label) + " && !b.disabled); if (!found) return false; found.click(); return true; })()");
    const did = [];

    // The glance: each Product's work, with nothing that waits for his press.
    const glance = (await api("/api/place")).page;
    const row = (glance?.products ?? []).find((p) => p.id === product);
    await go("/");
    await photograph(name + "-glance");
    check("the glance carries each Product's work, and what it owes", row?.work !== undefined && typeof row.work.owed?.ready === "number", JSON.stringify(row?.work));
    check("nothing on the glance asks him to wake the work", (await evaluate("/Wake the work|waits to be woken/.test(document.body.innerText)")) === false, ((await text()) ?? "").slice(0, 400));

    // Pause is offered with nothing running; Resume lifts it.
    await go(path);
    const pausedNow = async () => (await api("/api/place?product=" + product)).frame?.banner?.product?.paused;
    const menuText = () => evaluate("document.getElementById('menu')?.innerText ?? 'no Menu'");
    check("Pause is not on the page itself: it is in the Menu, under what is here", (await evaluate("document.querySelector('.main button.go.pause') === null")) === true && (await openMenu()) && (await until("document.querySelector('#menu .grp.here button.go.pause') !== null", 6000)) === true, await menuText());
    await photograph(name + "-product");
    await pressInMenu("button.go.pause");
    let paused = false;
    for (let waited = 0; waited < 8000 && !paused; waited += 400) {
      await sleep(400);
      paused = (await pausedNow()) === true;
    }
    check("Pause is kept by the kernel, and the Menu closes on it", paused && (await until("document.getElementById('menu') === null", 3000)), await menuText());
    check("the Menu then offers Resume in its place", (await openMenu()) && (await until("document.querySelector('#menu button.go.resume') !== null && document.querySelector('#menu button.go.pause') === null", 6000)), await menuText());
    await pressInMenu("button.go.resume");
    let resumed = false;
    for (let waited = 0; waited < 8000 && !resumed; waited += 400) {
      await sleep(400);
      resumed = (await pausedNow()) === false;
    }
    check("Resume lifts it", resumed && (await openMenu()) && (await until("document.querySelector('#menu button.go.pause') !== null", 6000)), await menuText());
    await closeMenu();
    if (paused && resumed) did.push("paused " + product + " and resumed it");

    // The Product's other documents, folded on its Product tab.
    const folded = await evaluate("(() => { const b = document.querySelector('section.sec[data-section=other-documents] button.secw'); if (!b) return false; if (b.getAttribute('aria-expanded') !== 'true') b.click(); return true; })()");
    check("the Product's page offers its other documents, read only when pressed", folded === true && (await until("document.querySelector('.docs .vd') !== null", 6000)), ((await text()) ?? "").slice(0, 300));

    // A stop below him in the rail is a link, and takes him there.
    await go(path);
    const below = await evaluate("(() => { const here = document.querySelector('#rail li[aria-current=step], aside li[aria-current=step]'); let li = here ? here.nextElementSibling : null; while (li) { const a = li.querySelector('a.s'); if (a && a.getAttribute('href')) { const to = a.getAttribute('href'); a.click(); return to; } li = li.nextElementSibling; } return null; })()");
    const went = below !== null && (await until("location.pathname + location.search === " + JSON.stringify(below), 6000));
    check("a stop below where he stands is pressed in the rail, and he is there", went, below + " | " + (await address()));
    if (went) did.push("pressed the stop below the Product in the rail: " + below);

    // The mic: before the first use it says where the sound goes; declined, nothing listens.
    await go(path);
    check("'You and Provost' opens by its toggle in the top bar", await openRail(), await evaluate("document.querySelector('#where .right')?.innerText"));
    const mic = await evaluate("document.querySelector('.sayrow button.mic') !== null");
    if (mic) {
      await evaluate("document.querySelector('.sayrow button.mic').click()");
      const told = await until("[...document.querySelectorAll('p.speech')].some((p) => p.innerText.includes('Google'))", 4000);
      check("the mic says, before it listens, that Chrome sends the sound to Google", told, ((await text()) ?? "").slice(-400));
      await photograph(name + "-mic");
      await press("Not now", "#talk, aside");
      check("'Not now' leaves it not listening", (await evaluate("document.querySelector('.sayrow button.mic.on') === null")) === true, "");
    } else {
      console.log("note  this Chrome has no speech recognition: the mic is not drawn, as built");
    }

    // A text file given with his words: kept whole as a document, named on the row of his words.
    const doc = (await send("DOM.getDocument", {})).result?.root;
    const input = (await send("DOM.querySelector", { nodeId: doc.nodeId, selector: ".givefile input[type=file]" })).result?.nodeId;
    const given = join(out, "given-notes.md");
    const fileWords = "Here are my notes on the list, " + Math.floor(Math.random() * 1e6) + ".";
    writeFileSync(given, "# Notes on the list\n\nThe newest page reads best first.\n");
    check("the talk box offers to give a file with his words", !!input, ((await text()) ?? "").slice(-300));
    if (input) {
      await send("DOM.setFileInputFiles", { nodeId: input, files: [given] });
      check("the file he picked is named, and waits for his words", await until("(document.querySelector('.givefile')?.innerText ?? '').includes('given-notes.md')", 4000), ((await text()) ?? "").slice(-300));
      await evaluate("(() => { const box = document.querySelector('[aria-label=\"Ask or tell Provost\"]'); Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set.call(box, " + JSON.stringify(fileWords) + "); box.dispatchEvent(new InputEvent('input', { bubbles: true })); box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })); })()");
      let mine = null;
      for (let waited = 0; waited < 10000 && !mine; waited += 500) {
        await sleep(500);
        mine = ((await api("/api/conversation?product=" + product)).says ?? []).find((s) => s.text === fileWords) ?? null;
      }
      check("the kernel kept the file whole, as a document named with his words", mine?.file != null && mine.file.name.endsWith("/given-notes.md"), JSON.stringify(mine?.file ?? null));
      check("the row of his words names the file", await until("[...document.querySelectorAll('.me .meta.file')].some((m) => m.innerText.includes('given-notes.md'))", 6000), ((await text()) ?? "").slice(-400));
      await photograph(name + "-file-given");
      if (mine?.file) did.push("gave the file " + mine.file.name + " with words");
    }

    // The Documents tab: every document of the line; one opened, edited and saved as his.
    await go(base + "/configure?tab=documents");
    const listed = await until("document.querySelectorAll('.docs .vd').length > 0", 8000);
    check("Configure's Documents tab lists the Product's documents", listed, ((await text()) ?? "").slice(0, 400));
    const docName = await evaluate("(() => { const all = [...document.querySelectorAll('.docs .vd')]; const one = all.find((d) => d.dataset.doc.startsWith('way/')) ?? all.find((d) => !d.dataset.doc.startsWith('given/')) ?? all[0]; if (!one) return null; one.querySelector('button.vdw').click(); return one.dataset.doc; })()");
    await until("document.querySelector('.docs .vd.open button.docedit') !== null", 8000);
    await photograph(name + "-documents");
    const before = docName ? await api("/api/spec/read?product=" + product + "&name=" + encodeURIComponent(docName)) : null;
    await evaluate("document.querySelector('.docs .vd.open button.docedit')?.click()");
    const editing = await until("document.querySelector('form.docform textarea') !== null", 4000);
    const added = "\nEdited in the browser check, " + Math.floor(Math.random() * 1e6) + ".\n";
    await evaluate("(() => { const box = document.querySelector('form.docform textarea'); if (!box) return; Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set.call(box, box.value + " + JSON.stringify(added) + "); box.dispatchEvent(new InputEvent('input', { bubbles: true })); })()");
    await sleep(200);
    await photograph(name + "-document-edit");
    await evaluate("document.querySelector('form.docform')?.requestSubmit()");
    let after = null;
    for (let waited = 0; waited < 10000 && docName; waited += 500) {
      await sleep(500);
      after = await api("/api/spec/read?product=" + product + "&name=" + encodeURIComponent(docName));
      if (after?.doc?.revision > (before?.doc?.revision ?? 0)) break;
    }
    check("'Edit' and 'Save' write the document at once, as his, one revision on", editing && after?.doc?.revision === (before?.doc?.revision ?? 0) + 1 && (after?.text ?? "").endsWith(added), JSON.stringify({ doc: docName, before: before?.doc?.revision, after: after?.doc?.revision }) + " | " + ((await text()) ?? "").slice(-300));
    if (after?.doc?.revision > (before?.doc?.revision ?? 0)) did.push("edited the document " + docName + " (now revision " + after.doc.revision + ")");

    // Delete: what the kernel says would go is read first; cancelled, nothing is gone.
    await go(base + "/configure");
    const asked = await evaluate("(() => { const b = document.querySelector('p.del button.delete'); if (!b) return false; b.click(); return true; })()");
    const told = asked === true && (await until("document.querySelector('form.del ul.delwhat.told') !== null", 8000));
    check("'Delete …' says first what the kernel would remove and keep, and asks for the name typed", told && (await evaluate("document.querySelector('form.del input.in') !== null && [...document.querySelectorAll('form.del button')].find((b) => b.innerText.trim() === 'Delete it').disabled")) === true, ((await text()) ?? "").slice(-600));
    await photograph(name + "-delete");
    await press("Cancel", "form.del");
    check("'Cancel' deletes nothing", (await api("/api/place?product=" + product)).page?.thing?.id === product, "");

    // Its machines, with their prices and what they cost, where its cost is shown: a tab of the cost figure's page.
    await go(base + "/cost?tab=machines");
    const machines = (await api("/api/cost?product=" + product)).machines ?? [];
    check("the cost page lists the Product's machines as the kernel gives them", machines.length === 0 ? (await has("No machine has been recorded for it.")) === true : (await evaluate("document.querySelectorAll('table.pmach tbody tr').length")) === machines.length && (await has(machines[0].name)) === true, JSON.stringify(machines) + " | " + ((await text()) ?? "").slice(-400));
    await photograph(name + "-cost");

    // The record: what Provost did or found unasked, at the head of history.
    await go(base + "/history");
    const record = (await api("/api/history?product=" + product)).record;
    check("history carries what Provost noticed about the record", record !== undefined && (record.said.length === 0 ? (await evaluate("document.querySelector('.card.recsaid') === null")) === true : (await evaluate("document.querySelectorAll('.card.recsaid ul.noticed li').length")) === record.said.length), JSON.stringify(record) + " | " + ((await text()) ?? "").slice(0, 300));
    await photograph(name + "-history");

    // A reply that changed something links the record as it took effect.
    const reply = ((await api("/api/conversation?product=" + product)).says ?? []).flatMap((s) => s.replies).find((r) => (r.did ?? []).length > 0);
    if (reply) {
      const at = Math.max(...reply.did.map((d) => d.change));
      await go(base + "/history?change=" + at);
      check("history opened at a change marks that row", (await until("document.querySelector('table.hist tr.at') !== null", 6000)) && (await evaluate("document.querySelector('table.hist tr.at td.id').innerText.trim()")) === String(at), ((await text()) ?? "").slice(0, 300));
      await photograph(name + "-took-effect");
    }

    // A token may be made for any live line.
    await go("/tokens");
    const lines = ((await api("/api/tokens")).lines ?? []).find((p) => p.product === product)?.lines ?? [];
    // The list is the page; the form that makes a token opens in place from the head of the list.
    check("the Tokens page is the list, with '+ Make a token' at its head opening the form in place", (await evaluate("document.querySelector('form.tk') === null")) === true && (await evaluate("(() => { const b = document.querySelector('.card.toks .h2r button.make'); if (!b) return false; b.click(); return true; })()")) === true && (await until("document.querySelector('.card.toks form.tk') !== null", 4000)), ((await text()) ?? "").slice(0, 300));
    await evaluate("(() => { const pick = document.querySelector('select[aria-label=Product]'); if (!pick) return; pick.value = " + JSON.stringify(product) + "; pick.dispatchEvent(new Event('change', { bubbles: true })); })()");
    await sleep(300);
    const offered = await evaluate("[...document.querySelectorAll('select[aria-label=\"Line\"] option')].length");
    check("the Tokens page offers the Product's live lines (" + lines.length + ")", lines.length <= 1 ? (await has("the main line; it has no variation now")) === true : offered === lines.length, offered + " | " + JSON.stringify(lines.map((l) => l.n)));
    await photograph(name + "-tokens");

    // A run names its model once the tool has started.
    const run = ((await api("/api/runs?product=" + product + "&limit=200")).runs ?? []).find((r) => r.model);
    check("a run's row names its model", run !== undefined, "no run of " + product + " carries a model");
    if (run) {
      await go(run.href);
      check("the run's page says its model", (await until("document.querySelector('dd.model') !== null", 6000)) && (await evaluate("document.querySelector('dd.model').innerText.trim()")) === run.model, ((await text()) ?? "").slice(0, 400));
      await photograph(name + "-run");
    }

    // Leaving: Pause, what bounds the spend, and the machines that are up.
    await go(base + "/leaving");
    const leaving = await api("/api/leaving?product=" + product);
    check("Leaving offers Pause and says the machines that are up", (await until("document.querySelector('h1.verdict') !== null", 6000)) && ((leaving.machines_up ?? []).length === 0 || (await has(leaving.machines_up[0])) === true) && (leaving.unbounded !== true || (await has("No limit is set")) === true), JSON.stringify({ unbounded: leaving.unbounded, machines_up: leaving.machines_up }) + " | " + ((await text()) ?? "").slice(0, 300));
    await photograph(name + "-leaving");

    // A Product's variation with no loop of its own says "no figures yet" in every cell and on its measures page.
    const variation = ((await api("/api/place?product=" + product)).page?.lines ?? []).find((l) => !l.main && l.state === "live" && (l.of === null || l.of?.kind === "product"));
    if (variation) {
      await go(base + "/measures?v=" + variation.n);
      const m = await api("/api/measures?product=" + product + "&line=" + variation.n);
      check("a Product's variation with no loop of its own has no figures, in the banner and on its measures page alike", m.no_figures_yet !== true || ((await evaluate("[...document.querySelectorAll('#banner .m .mv')].filter((c) => c.innerText.trim() === 'no figures yet').length")) === 3 && m.velocities.every((v) => v.value === null)), JSON.stringify({ no_figures_yet: m.no_figures_yet }) + " | " + ((await text()) ?? "").slice(0, 300));
      await photograph(name + "-variation-measures");
    }
    console.log("last did, and left so: " + (did.length === 0 ? "nothing" : did.join("; ")) + ".");
  };

  /**
   * One focus per screen (items 247 to 251), walked by the pages' own links. `path` is a Product's page. It reads
   * the kernel for an Outcome, a Release, a Feature, a Task and a run of that Product, and walks: the top bar, the
   * tabs of every level, the one Menu by place, the Runs tabs, the budget, the breadcrumb of every address, and
   * the frame at three widths. It opens forms and cancels them, and writes nothing to the record.
   */
  const oneFocus = async (name, path) => {
    const product = path.split("/")[2].split("?")[0];
    const base = "/p/" + product;
    const api = (at) => evaluate("fetch(" + JSON.stringify(at) + ").then((r) => r.json())");
    const notes = [];
    const note = (words) => {
      notes.push(words);
      console.log("note  " + words);
    };
    const wide = "document.documentElement.scrollWidth > innerWidth && getComputedStyle(document.body).overflowX !== 'hidden'";
    const crumbsNow = () => evaluate("[...document.querySelectorAll('#where nav.crumbs a')].map((a) => a.innerText.replace(/\\s+/g, ' ').trim())");
    const same = (a, b) => Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every((x, i) => x === b[i]);
    const endsWith = (all, tail) => Array.isArray(all) && all.length >= tail.length && same(all.slice(all.length - tail.length), tail);
    /** To an address, waited for until its page and its breadcrumb are drawn. */
    const to = async (at) => {
      await send("Page.navigate", { url: origin + at });
      await until("document.readyState === 'complete' && document.querySelectorAll('#where nav.crumbs a').length > 0 && (document.querySelector('.main')?.innerText ?? '').trim() !== ''", 8000);
      await sleep(350);
    };
    const tabsNow = () => evaluate("[...document.querySelectorAll('#navbar [role=tablist] a[role=tab]')].map((a) => ({ label: a.firstChild.textContent.trim(), on: a.getAttribute('aria-selected') === 'true', href: a.getAttribute('href') }))");
    const menuWords = () => evaluate("(() => { const m = document.getElementById('menu'); if (!m) return null; const of = (g) => g ? [...g.querySelectorAll('[role=menuitem], button')].map((e) => e.innerText.replace(/\\s+/g, ' ').trim()).filter((t) => t !== '') : null; return { heads: [...m.querySelectorAll('.grp .gh')].map((h) => h.textContent.replace(/\\s+/g, ' ').trim()), here: of(m.querySelector('.grp.here')), product: of(m.querySelector('.grp.product')), provost: of(m.querySelector('.grp.provost')), zone: m.querySelector('p.zone:not(.record)')?.innerText ?? null }; })()");
    const inMenu = (selector) => evaluate("document.querySelector(" + JSON.stringify("#menu " + selector) + ") !== null");
    const onPage = (selector) => evaluate("document.querySelector(" + JSON.stringify(".main " + selector) + ") !== null");

    // ---- what there is to walk, as the kernel gives it
    const place = await api("/api/place?product=" + product);
    const page = place.page ?? {};
    const productName = page.thing?.name ?? product;
    const P = ["Products", productName];
    const feature = (page.features ?? []).find((f) => f.outcome && f.release && f.tasks_total > 0 && f.status === "building") ?? (page.features ?? []).find((f) => f.outcome && f.release && f.tasks_total > 0) ?? (page.features ?? [])[0] ?? null;
    const outcome = (page.outcomes ?? []).find((o) => o.id === feature?.outcome) ?? (page.outcomes ?? [])[0] ?? null;
    const release = (page.releases ?? []).find((r) => r.id === feature?.release) ?? (page.releases ?? [])[0] ?? null;
    const featurePage = feature ? await api("/api/place?product=" + product + "&thing=" + feature.id) : null;
    const task = (featurePage?.page?.tasks ?? [])[0] ?? null;
    const taskPath = task ? ((await api("/api/place?product=" + product + "&thing=" + task.id)).frame?.path ?? []).map((c) => (c.stop === "products" || c.stop === "product" ? c.name : (c.id ?? c.name))) : null;
    const run = (page.runs ?? [])[0] ?? null;
    const session = (page.terminals ?? [])[0] ?? null;
    check("the Product has an Outcome, a Release, a Feature and a Task to walk", outcome !== null && release !== null && feature !== null && task !== null, JSON.stringify({ outcome: outcome?.id, release: release?.id, feature: feature?.id, task: task?.id }));
    if (outcome === null || release === null || feature === null || task === null) return;
    const F = feature.outcome && feature.release ? [...P, feature.outcome, feature.release, feature.id] : null;
    const LEVELS = [
      { level: "product", id: productName, href: base, crumbs: P, tabs: [["product", "Product"], ["outcomes", "Outcomes"], ["releases", "Releases"], ["features", "Features"], ["runs", "Runs"]] },
      { level: "outcome", id: outcome.id, href: outcome.href, crumbs: [...P, outcome.id], tabs: [["outcome", "Outcome"], ["features", "Features"], ["runs", "Runs"]] },
      { level: "release", id: release.id, href: release.href, crumbs: [...P, release.id], tabs: [["release", "Release"], ["features", "Features"], ["runs", "Runs"]] },
      { level: "feature", id: feature.id, href: feature.href, crumbs: F, tabs: [["feature", "Feature"], ["tasks", "Tasks"], ["runs", "Runs"]] },
      { level: "task", id: task.id, href: task.href, crumbs: taskPath, tabs: [["task", "Task"], ["runs", "Runs"]] },
    ];

    // The fold of "You and Provost" is put back at the end as it was found.
    await to(base);
    const keptFold = await evaluate("localStorage.getItem('provost.talk.folded')");
    await evaluate("localStorage.setItem('provost.talk.folded', '1')");

    // ---- the top bar, in its order: the mark, You are at, the breadcrumb, the notices, the toggle, the Menu last
    await to(base);
    const bar = await evaluate("(() => { const w = document.getElementById('where'); const r = (s) => { const e = w.querySelector(s); return e ? Math.round(e.getBoundingClientRect().left) : null; }; const menu = w.querySelector('.menub').getBoundingClientRect(); return { mark: r('a.mark'), lbl: r('.lbl'), crumbs: r('nav.crumbs'), fold: r('.t-fold'), menu: Math.round(menu.left), last: [...w.querySelectorAll('a, button, .standin, .notlive')].every((e) => e.getBoundingClientRect().right <= menu.right + 1), clock: w.querySelector('.clock') !== null, text: w.innerText.replace(/\\s+/g, ' '), markTo: w.querySelector('a.mark').getAttribute('href') }; })()");
    check("the top bar is the mark, You are at, the breadcrumb, the toggle of You and Provost, and the Menu last", bar.mark !== null && bar.mark < bar.lbl && bar.lbl < bar.crumbs && bar.crumbs < bar.fold && bar.fold < bar.menu && bar.last === true && bar.markTo === "/", JSON.stringify(bar));
    check("the date and time are gone from the top bar, and nothing follows a bar", bar.clock === false && !/\d\d:\d\d/.test(bar.text) && !bar.text.includes("|"), bar.text);
    check("with nothing chosen 'You and Provost' is folded away: it takes no room, and its one toggle is in the top bar", (await evaluate("(() => { const t = document.getElementById('talk'); const f = document.querySelectorAll('.t-fold'); return (t === null || t.getBoundingClientRect().width === 0) && f.length === 1 && f[0].closest('#where') !== null && f[0].getAttribute('aria-expanded') === 'false' && f[0].innerText.includes('You and Provost'); })()")) === true, await evaluate("document.querySelector('#where .right')?.innerHTML"));

    // ---- Products: one list, no tabs
    await to("/");
    check("Products has no tabs", (await tabsNow()).length === 0 && same(await crumbsNow(), ["Products"]), JSON.stringify(await tabsNow()));
    check("a Product's row at Products no longer carries Configure or Variations", (await evaluate("[...document.querySelectorAll('.main a')].some((a) => /^(Configure|Variations)$/.test(a.innerText.trim()))")) === false, ((await text()) ?? "").slice(0, 500));
    await photograph(name + "-products");

    // ---- the tabs of every level: links, the address, the breadcrumb, a reload
    for (const at of LEVELS) {
      await to(at.href);
      let tabs = await tabsNow();
      check("the " + at.level + " " + at.id + " has the tabs " + at.tabs.map((t) => t[1]).join(", ") + ", the first on view", same(tabs.map((t) => t.label), at.tabs.map((t) => t[1])) && tabs[0].on && tabs.filter((t) => t.on).length === 1, JSON.stringify(tabs));
      if (at.crumbs !== null) check("its breadcrumb is " + at.crumbs.join(" › "), same(await crumbsNow(), at.crumbs), JSON.stringify(await crumbsNow()));
      else note("the breadcrumb of " + at.id + " was not checked part by part: the Feature has no Outcome and Release both");
      // Items 262 and 263: the tabs are in the frame's bar under the banner, not in the content; no status sentence and no line under the banner; the content is the title, then Sections.
      check("the tabs are in the bar under the banner, and the content is the title and then Sections, with no status sentence", (await evaluate("(() => { const bar = document.querySelector('#navbar'); const banner = document.querySelector('#banner'); const field = document.querySelector('#field'); return !!bar && !!banner && !!field && bar.getBoundingClientRect().top >= banner.getBoundingClientRect().bottom - 1 && bar.getBoundingClientRect().bottom <= field.getBoundingClientRect().top + 1 && document.querySelector('.main [role=tablist]') === null && document.querySelector('.main .pbar') === null && document.querySelector('#banner .rec') === null && document.querySelector('.main section.sec') !== null; })()")) === true, await evaluate("document.querySelector('.main')?.innerHTML.slice(0, 400)"));
      await photograph(name + "-" + at.level + "-" + at.tabs[0][0]);
      for (const [key, label] of at.tabs.slice(1)) {
        await evaluate("[...document.querySelectorAll('#navbar [role=tablist] a[role=tab]')].find((a) => a.firstChild.textContent.trim() === " + JSON.stringify(label) + ")?.click()");
        const want = at.href + (at.href.includes("?") ? "&" : "?") + "tab=" + key;
        const went = await until("location.pathname + location.search === " + JSON.stringify(want), 5000);
        await sleep(450);
        tabs = await tabsNow();
        check("the tab " + label + " of " + at.id + " is a link to " + want + ", and is then the one on view", went && tabs.filter((t) => t.on).length === 1 && tabs.find((t) => t.on)?.label === label, (await address()) + " " + JSON.stringify(tabs));
        if (at.crumbs !== null) check("the breadcrumb then ends in " + label + ", where he is", same(await crumbsNow(), [...at.crumbs, label]) && (await evaluate("(() => { const all = document.querySelectorAll('#where nav.crumbs a'); const last = all[all.length - 1]; return last.classList.contains('here') && last.getAttribute('aria-current') === 'page'; })()")) === true, JSON.stringify(await crumbsNow()));
        check("the browser tab's title is still the place, not the tab", !(await evaluate("document.title")).startsWith(label + " "), await evaluate("document.title"));
        await photograph(name + "-" + at.level + "-" + key);
        await to(want);
        tabs = await tabsNow();
        check("a reload at " + want + " shows the same tab", tabs.find((t) => t.on)?.label === label, JSON.stringify(tabs));
      }
      await evaluate("document.querySelector('#navbar [role=tablist] a[role=tab]')?.click()");
      check("the first tab of " + at.id + " has no ?tab= in its address", await until("location.pathname + location.search === " + JSON.stringify(at.href), 5000), await address());
      await to(at.href + (at.href.includes("?") ? "&" : "?") + "tab=no-such-tab");
      tabs = await tabsNow();
      check("an unknown ?tab= at " + at.id + " opens the first tab", tabs[0]?.on === true, JSON.stringify(tabs));
    }

    // A variation in view is kept by the tabs and by every part of the breadcrumb.
    const variation = (page.lines ?? []).find((l) => !l.main && l.state === "live");
    if (variation) {
      await to(base + "?v=" + variation.n);
      await evaluate("[...document.querySelectorAll('#navbar [role=tablist] a[role=tab]')].find((a) => a.firstChild.textContent.trim() === 'Runs')?.click()");
      const kept = await until("new URLSearchParams(location.search).get('v') === " + JSON.stringify(String(variation.n)) + " && new URLSearchParams(location.search).get('tab') === 'runs'", 5000);
      await sleep(400);
      check("with variation " + variation.letter + " in view a tab keeps ?v=, and so does every part of the breadcrumb under the Product", kept && (await evaluate("[...document.querySelectorAll('#where nav.crumbs a')].filter((a) => a.getAttribute('href').startsWith('/p/')).every((a) => new URLSearchParams(a.getAttribute('href').split('?')[1] ?? '').get('v') === " + JSON.stringify(String(variation.n)) + ")")) === true, (await address()) + " " + (await evaluate("JSON.stringify([...document.querySelectorAll('#where nav.crumbs a')].map((a) => a.getAttribute('href')))")));
      await to(base + "?v=" + variation.n);
      check("the Product tab says which variation is selected, in the Section 'This variation'", (await evaluate("document.querySelector('.main section.sec[data-section=this-variation]') !== null")) === true, ((await text()) ?? "").slice(0, 600));
      await photograph(name + "-product-variation");
    } else note("this Product has no live variation: ?v= on the tabs and the breadcrumb was not walked");
    await to(base);
    check("on the main line the bar's switch says so", (await evaluate("/Main line/.test(document.querySelector('#navbar .lines')?.innerText ?? '')")) === true || (page.lines ?? []).length <= 1, ((await text()) ?? "").slice(0, 600));

    // Zoom in follows the tab on view.
    if ((page.releases ?? []).length > 0) {
      await evaluate("sessionStorage.clear()");
      await to(base + "?tab=releases");
      const into = await evaluate("document.querySelector('#rail a#zin')?.getAttribute('href') ?? null");
      check("on the Releases tab, Zoom in goes to the first Release", into !== null && into.split("?")[0] === page.releases[0].href.split("?")[0], into);
    }

    // ---- the one Menu, by place
    const HERE = {
      product: { history: "History of " + productName, claude: true, needs: true },
      outcome: { history: "History of " + outcome.id, claude: false, needs: true },
      release: { history: "History of " + release.id, claude: false, needs: true },
      feature: { history: "History of " + feature.id, claude: true, needs: true },
      task: { history: "History of " + task.id, claude: true, needs: false },
    };
    for (const at of LEVELS) {
      await to(at.href);
      const placed = await api("/api/place?product=" + product + (at.level === "product" ? "" : "&thing=" + at.id));
      const frame = placed.frame ?? {};
      check("the Menu opens at " + at.id, await openMenu(), "");
      const m = (await menuWords()) ?? { heads: [], here: null, product: null, provost: null, zone: null };
      const want = HERE[at.level];
      check("the Menu at " + at.id + " has three groups: Here, headed with the place; " + productName + "; Provost", same(m.heads, ["Here \u00b7 " + at.id, productName, "Provost"]), JSON.stringify(m.heads));
      check("Here has " + want.history + (want.claude ? " and Open Claude Code here" : ", and no Open Claude Code here"), (m.here ?? []).includes(want.history) && (await inMenu(".grp.here button.openclaude")) === want.claude, JSON.stringify(m.here));
      // What needs him here is the count at this place: the whole Product's at the Product, the thing's own below it.
      const needs = at.level === "product" ? (frame.banner?.needs?.open ?? 0) : (placed.page?.thing?.needs ?? 0);
      const changed = frame.changed?.total ?? 0;
      check("Here says what needs him here when something does (" + needs + "), and what changed here when something has (" + changed + ")", (await inMenu(".grp.here a.needs-here")) === (want.needs && needs > 0) && (await inMenu(".grp.here a.changed-here")) === changed > 0, JSON.stringify(m.here));
      for (const words of ["Budget and dates", "Configure", "Limits", "The measures", "Cost figure", "The report", "From outside", "Variations, side by side", "Leaving"]) {
        if (!(m.product ?? []).includes(words)) check("the Product's group at " + at.id + " has " + words, false, JSON.stringify(m.product));
      }
      const once = (first) => [...(m.here ?? []), ...(m.product ?? [])].filter((t) => t.startsWith(first)).length;
      if (at.level === "product") check("at the Product itself, History, what needs him and what changed are each in the Menu once", once("History") === 1 && once("What needs you") + once("Needs you here") === 1 && once("What changed") + once("Changed here") === 1, JSON.stringify([m.here, m.product]));
      else check("below the Product, the Product's own needs, changes and History are in its group", (m.product ?? []).includes("What needs you") && (m.product ?? []).includes("What changed") && (m.product ?? []).includes("History"), JSON.stringify(m.product));
      check("Provost's group is Coding agent sessions, Machines, Tokens and Sign out, then the zone the times are in", same(m.provost, ["Coding agent sessions", "Machines", "Tokens", "Sign out"]) && /^Times are in /.test(m.zone ?? "") && (m.zone ?? "").includes(frame.zone ?? "\u0000"), JSON.stringify([m.provost, m.zone]));
      if (at.level === "product") {
        check("Pause or Resume is in the Menu at the Product, and a DEV address there gives See it on DEV", ((await inMenu(".grp.here button.go.pause")) || (await inMenu(".grp.here button.go.resume"))) && (!frame.dev?.address || (await inMenu(".grp.here button.seedev"))), JSON.stringify(m.here));
      }
      if (at.level === "release") check("Budget and dates is in the Menu at the Release, under Here", (m.here ?? []).includes("Budget and dates"), JSON.stringify(m.here));
      check("no line of the Menu at " + at.id + " is dim or says to open a Product first", (await evaluate("!/Open a Product first/.test(document.getElementById('menu').innerText) && document.querySelector('#menu [aria-disabled=true], #menu .off, #menu [disabled]') === null")) === true, await evaluate("document.getElementById('menu').innerText"));
      const fits = await evaluate("(() => { const m = document.getElementById('menu'); const r = m.getBoundingClientRect(); return { top: Math.round(r.top), bottom: Math.round(r.bottom), left: Math.round(r.left), right: Math.round(r.right), scrolls: m.scrollHeight > m.clientHeight + 1, height: innerHeight, width: innerWidth }; })()");
      check("the Menu at " + at.id + " fits a window 900 high without scrolling inside itself", fits.bottom <= fits.height && fits.top >= 0 && fits.left >= 0 && fits.right <= fits.width && fits.scrolls === false, JSON.stringify(fits));
      await photograph(name + "-menu-" + at.level);
      await closeMenu();
      check("what left the page of " + at.id + " for the Menu is not on the page too", !(await onPage("button.openclaude")) && !(await onPage("button.seedev")) && !(await onPage("button.go.pause")) && !(await onPage("button.go.resume")) && !(await onPage("button.go.haltall")) && !(await onPage("button.go.haltmany")) && !(await onPage("a.needs-here")) && !(await onPage("a.changed-here")) && !(await onPage(".pbar a.history")), ((await text()) ?? "").slice(0, 400));
    }
    await to("/");
    await openMenu();
    const glance = (await menuWords()) ?? { heads: [] };
    check("at Products the Menu has no Product's group, and Provost's is there", !glance.heads.includes(productName) && glance.heads[glance.heads.length - 1] === "Provost", JSON.stringify(glance.heads));
    await photograph(name + "-menu-products");
    await send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    check("Esc closes the Menu", await until("document.getElementById('menu') === null", 2000), "");
    await openMenu();
    const outside = await evaluate("(() => { const r = document.querySelector('.main').getBoundingClientRect(); const m = document.getElementById('menu').getBoundingClientRect(); return { x: Math.round(Math.min(r.left + 40, m.left - 40)), y: Math.round(m.bottom - 20) }; })()");
    for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: outside.x, y: outside.y, button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: type === "mouseMoved" ? 0 : 1 });
    check("a click outside closes the Menu", await until("document.getElementById('menu') === null", 2000), "");
    await to(base);
    await openMenu();
    await evaluate("[...document.querySelectorAll('#menu .grp.product a[role=menuitem]')].find((a) => a.innerText.trim() === 'Limits')?.click()");
    check("a link of the Menu goes there and closes it", (await until("location.pathname === " + JSON.stringify(base + "/limits"), 5000)) && (await until("document.getElementById('menu') === null", 2000)), await address());

    // ---- the Runs tabs, against what the kernel answers for each thing
    await to(base + "?tab=runs");
    check("the Product's Runs tab holds its runs" + (session ? ", and the open Claude Code sessions" : ""), (await until("document.querySelector('.main section.sec[data-section=runs] .runs') !== null", 5000)) && (!session || (await onPage("section.sec[data-section=sessions]"))), ((await text()) ?? "").slice(0, 400));
    for (const at of LEVELS.slice(1)) {
      const answer = await api("/api/runs?product=" + product + "&thing=" + at.id);
      await to(at.href + (at.href.includes("?") ? "&" : "?") + "tab=runs");
      await until("document.querySelector('.main .runs.bare:not(.sessions), .main .card.runs:not(.sessions)') !== null && !/Reading/.test(document.querySelector('.main .runs.bare:not(.sessions), .main .card.runs:not(.sessions)').innerText)", 6000);
      const shown = await evaluate("[...new Set([...document.querySelectorAll('.main .runs:not(.sessions) td.id')].map((td) => (/RUN-\\d+/.exec(td.innerText) ?? [''])[0]).filter((id) => id !== ''))]");
      const card = (await evaluate("document.querySelector('.main .runs.bare:not(.sessions), .main .card.runs:not(.sessions)')?.innerText ?? ''")) ?? "";
      if (!Array.isArray(answer.runs)) check("the kernel answers for the runs of the " + at.level + " " + at.id, false, JSON.stringify(answer).slice(0, 300) + " | " + card.slice(0, 300));
      else if (answer.runs.length === 0) check("the Runs tab of " + at.id + " says nothing has run for it, as the kernel answers", card.includes("Nothing has run for " + at.id + " yet."), card.slice(0, 300));
      else check("the Runs tab of the " + at.level + " " + at.id + " lists the runs the kernel answers (" + answer.runs.map((r) => r.id).join(", ") + ")", same(shown, answer.runs.map((r) => r.id)), JSON.stringify(shown) + " | " + card.slice(0, 300));
    }

    // ---- the budget (item 250): on the Product tab, by the Menu, and on the Release
    const open = (page.releases ?? []).filter((r) => r.state === "open");
    const readOnly = place.frame?.banner?.record?.read_only === true;
    await to(base);
    check("the Product tab's Budget lists each open Release (" + open.length + ")", (await evaluate("document.querySelectorAll('.main #budget .bud').length")) === open.length && (open.length > 0 || (await evaluate("document.querySelector('.main #budget').innerText.includes('This Product has no open Release.')")) === true), await evaluate("document.querySelector('.main #budget')?.innerText"));
    // The Product's own budget (item 258) is the first row, above the Releases': what the banner's answer holds.
    const own = place.frame?.banner?.product_cap ?? null;
    const ownRow = await evaluate("(() => { const card = document.querySelector('.main #budget'); const row = card?.querySelector('.budown'); const first = card?.querySelector('.budown, .bud'); return row ? { text: row.innerText.replace(/\\s+/g, ' ').trim(), first: first === row, act: row.querySelector('button.go.change')?.innerText.trim() ?? null } : null; })()");
    const dollars = (cents) => "$" + (cents / 100).toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
    check("the Product's own budget is the first row of the Budget part (" + (own ? "of " + dollars(own.cap_cents) : "none set") + ")", ownRow !== null && ownRow.first === true && (own ? ownRow.text.includes("of " + dollars(own.cap_cents)) : ownRow.text.includes("no budget of its own")) && (readOnly ? ownRow.act === null : ownRow.act === (own ? "Change" : "Set one")), JSON.stringify(ownRow));
    if (ownRow !== null && !readOnly) {
      await evaluate("document.querySelector('.main #budget .budown button.go.change')?.click()");
      const formed = await until("document.querySelector('.main #budget form.given.own') !== null", 4000);
      const boxes = await evaluate("document.querySelectorAll('.main #budget form.given.own input').length");
      await photograph(name + "-budget-own-form");
      await evaluate("[...document.querySelectorAll('.main #budget form.given.own button')].find((b) => b.innerText.trim() === 'Cancel')?.click()");
      check("its 'Change' (or 'Set one') opens one box in place, and Cancel closes it with nothing sent", formed && boxes === 1 && (await until("document.querySelector('.main #budget form.given') === null", 3000)), await evaluate("document.querySelector('.main #budget')?.innerText"));
    }
    if (open.length > 0 && !readOnly) {
      await evaluate("document.querySelector('.main #budget .bud button.go.change')?.click()");
      const formed = await until("document.querySelector('.main #budget form.given') !== null", 4000);
      await photograph(name + "-budget-form");
      await evaluate("[...document.querySelectorAll('.main #budget form.given button')].find((b) => b.innerText.trim() === 'Cancel')?.click()");
      check("'Change' opens the dates and the budget in place, and Cancel closes them with nothing sent", formed && (await until("document.querySelector('.main #budget form.given') === null", 3000)), await evaluate("document.querySelector('.main #budget')?.innerText"));
    } else if (readOnly) check("with the record read-only the Budget offers no change", (await onPage(".card.budget button.go.change")) === false, "");
    await to(base + "?tab=runs");
    await openMenu();
    await evaluate("[...document.querySelectorAll('#menu .grp.product a[role=menuitem]')].find((a) => a.innerText.trim() === 'Budget and dates')?.click()");
    check("'Budget and dates' in the Menu leads from any tab to the Product tab's Budget, in sight", (await until("location.pathname === " + JSON.stringify(base) + " && new URLSearchParams(location.search).get('tab') === null && document.querySelector('.main #budget') !== null", 5000)) && (await until("(() => { const r = document.querySelector('.main #budget').getBoundingClientRect(); return r.top >= 0 && r.top < innerHeight; })()", 3000)), (await address()) + " " + (await evaluate("JSON.stringify(document.querySelector('.main #budget')?.getBoundingClientRect())")));
    const openRelease = open[0] ?? null;
    if (openRelease && !readOnly) {
      await to(openRelease.href);
      check("an open Release's own tab has Budget and dates as its one act", (await onPage(".budact button.go.budget")) === true, ((await text()) ?? "").slice(0, 500));
      await evaluate("document.querySelector('.main .budact button.go.budget')?.click()");
      const formed = await until("document.querySelector('.main .budact form.given') !== null", 4000);
      await photograph(name + "-release-budget-form");
      await evaluate("[...document.querySelectorAll('.main .budact form.given button')].find((b) => b.innerText.trim() === 'Cancel')?.click()");
      check("it opens the form in place, and Cancel closes it", formed && (await until("document.querySelector('.main .budact form.given') === null", 3000)), "");
      await to(openRelease.href + "?tab=features");
      await openMenu();
      await evaluate("[...document.querySelectorAll('#menu .grp.here a[role=menuitem]')].find((a) => a.innerText.trim() === 'Budget and dates')?.click()");
      check("'Budget and dates' under Here at the Release leads to its Release tab with the form open", (await until("location.pathname === " + JSON.stringify(openRelease.href.split("?")[0]) + " && document.querySelector('.main .budact form.given') !== null", 5000)) === true, await address());
    }
    const shut = (page.releases ?? []).find((r) => r.state !== "open");
    if (shut) {
      await to(shut.href);
      check("a Release that is not open (" + shut.id + ", " + shut.state + ") offers no Budget and dates on its tab", (await onPage("button.go.budget")) === false, ((await text()) ?? "").slice(0, 400));
    } else note("this Product has no Release that is not open: Budget and dates on a met Release was not looked at");

    // ---- the breadcrumb of every address: what it reads, and each part before the last pressed
    const asks = (await api("/api/needs?product=" + product)).asks ?? [];
    const brought = (((await api("/api/place")).page?.products ?? []).find((row) => row.bring?.href) ?? null);
    const ROUTES = [
      ["/", ["Products"]],
      [base, P],
      ...LEVELS[0].tabs.slice(1).map(([key, label]) => [base + "?tab=" + key, [...P, label]]),
      [outcome.href, [...P, outcome.id]],
      [outcome.href + "?tab=features", [...P, outcome.id, "Features"]],
      [outcome.href + "?tab=runs", [...P, outcome.id, "Runs"]],
      [release.href, [...P, release.id]],
      [release.href + "?tab=features", [...P, release.id, "Features"]],
      [release.href + "?tab=runs", [...P, release.id, "Runs"]],
      ...(F ? [[feature.href, F], [feature.href + "?tab=tasks", [...F, "Tasks"]], [feature.href + "?tab=runs", [...F, "Runs"]]] : []),
      [task.href, taskPath],
      [task.href + "?tab=runs", [...taskPath, "Runs"]],
      ...(run ? [[run.href, [...P, "Runs", run.id]], [run.href + (run.href.includes("?") ? "&" : "?") + "tab=package", [...P, "Runs", run.id, "Package"]], [run.href + (run.href.includes("?") ? "&" : "?") + "tab=commands", [...P, "Runs", run.id, "Commands"]]] : []),
      ...(session ? [[session.href, [...P, "Runs", session.id]]] : []),
      [base + "/needs", [...P, "Needs"]],
      [base + "/needs?tab=vet", [...P, "Needs", "Yours to confirm"]],
      ...(asks.length > 0 ? [[asks[0].href, [...P, "Needs", asks[0].id]]] : []),
      [base + "/changed", [...P, "Changed"]],
      [base + "/changed?tab=management", [...P, "Changed", "The project management"]],
      [base + "/changed?thing=" + feature.id, [feature.id, "Changed"], "under"],
      [base + "/changed?thing=" + feature.id + "&tab=management", [feature.id, "Changed", "The project management"], "under"],
      [base + "/history", [...P, "History"]],
      [base + "/history?thing=" + feature.id, [feature.id, "History"], "under"],
      [base + "/variations", [...P, "Variations"]],
      [base + "/variations?of=" + feature.id, [feature.id, "Variations"], "under"],
      [base + "/configure", [...P, "Configure"]],
      [base + "/configure?tab=releases", [...P, "Configure", "Releases"]],
      [base + "/outside", [...P, "From outside"]],
      [base + "/measures", [...P, "Measures"]],
      [base + "/measures?tab=pace", [...P, "Measures", "Pace"]],
      [base + "/measures?tab=estimate", [...P, "Measures", "Estimate"]],
      [base + "/cost", [...P, "Cost figure"]],
      [base + "/cost?tab=comes", [...P, "Cost figure", "What it comes to"]],
      [base + "/cost?tab=budgets", [...P, "Cost figure", "Budgets"]],
      [base + "/report", [...P, "Report"]],
      [base + "/leaving", [...P, "Leaving"]],
      [base + "/limits", [...P, "Limits"]],
      ...(brought ? [[brought.bring.href, ["Products", brought.name, "What Provost made of it"]]] : []),
      ["/tokens", ["Products", "Tokens"]],
      ["/machines", ["Products", "Machines"]],
      ["/terminals", ["Products", "Coding agent sessions"]],
      [base + "/f/FEA-999999", [...P, "Not found"]],
    ];
    if (!run) note("this Product has no run: a run's breadcrumb was not walked");
    if (!session) note("this Product has no open Claude Code session: a session's breadcrumb was not walked");
    if (asks.length === 0) note("nothing needs him in this Product: the breadcrumb of one thing that needs him was not walked");
    if (!brought) note("no Product was brought in: the breadcrumb of what Provost made of it was not walked");
    for (const [at, want, how] of ROUTES) {
      await to(at);
      const parts = await evaluate("[...document.querySelectorAll('#where nav.crumbs a')].map((a) => ({ label: a.innerText.replace(/\\s+/g, ' ').trim(), href: a.getAttribute('href'), here: a.classList.contains('here'), title: a.getAttribute('title') }))");
      const labels = parts.map((part) => part.label);
      // A page about one thing hangs under that thing, below the Product; how the thing is reached is the kernel's path.
      const reads = how === "under" ? same(labels.slice(0, 2), P) && endsWith(labels, want) : same(labels, want);
      check("at " + at + " the breadcrumb reads " + (how === "under" ? P.join(" › ") + " › … › " : "") + want.join(" › "), reads && parts.every((part, i) => part.here === (i === parts.length - 1)) && (await evaluate("!document.getElementById('where').innerText.includes('|')")) === true, JSON.stringify(labels));
      for (let i = 0; i < parts.length - 1; i++) {
        if (i > 0) await to(at);
        await evaluate("document.querySelectorAll('#where nav.crumbs a')[" + i + "].click()");
        const went = await until("location.pathname + location.search === " + JSON.stringify(parts[i].href), 5000);
        await sleep(350);
        const there = await crumbsNow();
        // Where a part leads has its own breadcrumb (a Release's does not pass through an Outcome): it ends in that part.
        check("from " + at + ", its part " + parts[i].label + " goes back to " + parts[i].href + ", whose own breadcrumb ends in " + parts[i].label, went && there.length > 0 && there[there.length - 1] === parts[i].label, (await address()) + " " + JSON.stringify(there));
      }
    }

    // ---- the frame at three widths, each level and tab under no sideways scroll at 1440
    for (const at of LEVELS) {
      for (const [key] of at.tabs) {
        await to(at.href + (key === at.tabs[0][0] ? "" : (at.href.includes("?") ? "&" : "?") + "tab=" + key));
        if (await evaluate(wide)) check("at 1440 wide, the " + key + " tab of " + at.id + " does not scroll sideways", false, await evaluate("document.documentElement.scrollWidth"));
      }
    }
    await send("Emulation.setDeviceMetricsOverride", { width: 1100, height: 900, deviceScaleFactor: 1, mobile: false });
    await to(feature.href);
    const at1100 = await evaluate("(() => { const r = (s) => { const b = document.querySelector(s).getBoundingClientRect(); return [Math.round(b.left), Math.round(b.right)]; }; return { sideways: " + wide + ", width: document.documentElement.scrollWidth, fold: r('#where .t-fold'), menu: r('#where .menub') }; })()");
    check("at 1100 wide with the rail folded nothing scrolls sideways, and the toggle and the Menu are on screen", at1100.sideways === false && at1100.fold[0] >= 0 && at1100.menu[1] <= 1100, JSON.stringify(at1100));
    await photograph(name + "-1100-folded");
    await openMenu();
    await photograph(name + "-1100-menu");
    await closeMenu();
    await evaluate("document.querySelector('#where .t-fold').click()");
    await sleep(400);
    check("at 1100 wide with the rail opened the frame keeps its 1200 and scrolls sideways, as before", (await evaluate("Math.round(document.getElementById('app').getBoundingClientRect().width)")) === 1200 && (await evaluate("document.documentElement.scrollWidth > innerWidth")) === true, await evaluate("JSON.stringify([document.getElementById('app').getBoundingClientRect().width, document.documentElement.scrollWidth, innerWidth])"));
    await photograph(name + "-1100-open");
    await evaluate("document.querySelector('#where .t-fold').click()");
    await sleep(300);
    await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 1, mobile: false });
    await to(feature.href);
    const at390 = await evaluate("(() => { const r = (s) => { const b = document.querySelector(s).getBoundingClientRect(); return [Math.round(b.left), Math.round(b.right)]; }; return { frame: Math.round(document.getElementById('app').getBoundingClientRect().width), fold: r('#where .t-fold'), menu: r('#where .menub') }; })()");
    note("at 390 wide the frame is " + at390.frame + " wide; the toggle is at " + at390.fold.join(" to ") + " and the Menu at " + at390.menu.join(" to ") + ": both are reached by scrolling sideways. A phone is not mended by this work.");
    await photograph(name + "-390");
    await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });

    await evaluate(keptFold === null ? "localStorage.removeItem('provost.talk.folded')" : "localStorage.setItem('provost.talk.folded', " + JSON.stringify(keptFold) + ")");
    console.log("focus wrote nothing to the record." + (notes.length === 0 ? "" : " Not walked or only noted: " + notes.length + " (see the notes above)."));
  };

  await send("Runtime.enable");
  await send("Log.enable");
  await send("Page.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });

  // Not signed in: a page of the HUD sends him to the sign-in, carrying where he was going.
  await go("/tokens");
  check("an address of the HUD, not signed in, goes to the sign-in page", (await address()) === "/signin?next=%2Ftokens", await address());
  await photograph("signin");

  // A wrong password: back at the form with one plain sentence, never a page of JSON.
  await fill({ password: "not the password at all" });
  await sleep(1500);
  check("a wrong password comes back to the form with a plain sentence", ((await address()) ?? "").startsWith("/signin?e=wrong") && ((await text()) ?? "").includes("That password is not right."), (await address()) + " " + (await text()));

  // The right one, by the form: he is signed in and goes where he was going.
  await fill({ password });
  await sleep(2500);
  check("the sign-in form signs him in and goes where he was going", (await address()) === "/tokens", (await address()) + " | " + ((await text()) ?? "").slice(0, 200));

  for (const view of views) {
    const [name, path] = view.split(/=(.*)/s);
    if (name === "terminal") {
      await terminal(name, path);
      continue;
    }
    if (name === "window") {
      await windowOnDev(name, path);
      continue;
    }
    if (name === "flip") {
      await flipOnDev(name, path);
      continue;
    }
    if (name === "use") {
      await useIt(name, path);
      continue;
    }
    if (name === "use6") {
      await useSix(name, path);
      continue;
    }
    if (name === "last") {
      await useLast(name, path);
      continue;
    }
    if (name === "focus") {
      await oneFocus(name, path);
      continue;
    }
    await go(path);
    await sleep(700);
    await photograph(name);
    const drawn = (await text()) ?? "";
    check("the view " + name + " (" + path + ") is drawn inside the frame", drawn.includes("YOU ARE AT") || drawn.includes("You are at"), drawn.slice(0, 160));
  }

  // Sign out by the Menu's own form.
  await go("/");
  await openMenu();
  await evaluate("document.querySelector('#menu form[action=\"/signout\"] button').click()");
  await sleep(1800);
  check("Sign out in the Menu signs him out", (await address()) === "/signin", (await address()) + " | " + ((await text()) ?? "").slice(0, 200));
  await go("/");
  check("after signing out the HUD asks for the sign-in again", ((await address()) ?? "").startsWith("/signin"), await address());

  if (setup !== null) {
    await go(setup.link);
    await photograph("setup");
    await fill({ password: setup.password, again: setup.password });
    await sleep(2500);
    check("the setup form sets the password and signs him in", (await address()) === "/", (await address()) + " | " + ((await text()) ?? "").slice(0, 200));
  }

  check("no page threw an error or was refused a file", said.length === 0, said.join("\n"));
  socket.close();
} catch (error) {
  check("the browser was driven to the end", false, String(error));
} finally {
  child.kill();
  await sleep(300);
  rmSync(profile, { recursive: true, force: true });
}

console.log(failures.length === 0 ? "browser-check: all as it should be; photographs in " + out : "browser-check: " + failures.length + " wrong");
process.exit(failures.length === 0 ? 0 : 1);
