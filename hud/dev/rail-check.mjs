// "Provost Agent" in a real browser, against the stand-in kernel (node dev/fake-kernel.mjs; made-up data):
// folded away in a browser that never chose (item 247), opened by its one toggle in the top bar to the left of the
// Menu, dragged by its left edge with the mouse, set from the keyboard, folded and brought back, his choice read
// back after a reload either way, a reply arriving while it is folded (said on the toggle, and it stays folded),
// and the frame at narrower windows, folded and open. It is photographed folded, open, dragged wide and narrow.
//
//   FAKE_PORT=<port> FAKE_REPLY_MS=2500 node dev/fake-kernel.mjs &
//   node dev/rail-check.mjs http://127.0.0.1:<port> <folder for the photographs> [password]
//
// Given a password it signs in first by the page's own form, so it can be run against a served kernel too (one with
// a Product "lantern" and a stand-in agent that answers a turn): it then says words in that kernel's conversation.
//
// FAKE_REPLY_MS well above a second gives the time to fold the rail before the made-up turn answers.
// Words on a page that say "to the Provost Agent" are pressed ("+ New Release"): the rail must open with the cursor in
// its box.
// The last photographs, of the line said when a budget is spent and of where its link leads (the Release's own
// "Budget and dates", item 250), are drawn from the stand-in kernel's answers with the room of Lantern's budget put
// to nothing in the page (the stand-in has no spent budget of its own).
// Chrome is taken from $CHROME, else from Playwright's cache. It exits 0 when every step went as it should.

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";

const [origin, out, password] = process.argv.slice(2);
if (!origin || !out) {
  console.error("usage: node dev/rail-check.mjs <origin> <folder> [password]");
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
  console.error("rail-check: no Chrome was found; set CHROME to its path");
  process.exit(2);
}

mkdirSync(out, { recursive: true });
const profile = mkdtempSync(join(tmpdir(), "provost-rail-check."));
const port = 9620 + Math.floor(Math.random() * 300);
const child = spawn(chrome, ["--headless", "--no-sandbox", "--disable-gpu", "--hide-scrollbars", "--window-size=1440,900", "--remote-debugging-port=" + port, "--user-data-dir=" + profile, "about:blank"], { stdio: "ignore" });
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const failures = [];
const said = [];
function check(what, ok, found) {
  console.log((ok ? "ok    " : "WRONG ") + what + (ok ? "" : ": " + JSON.stringify(found)));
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
  socket.addEventListener("message", (message) => {
    const data = JSON.parse(message.data);
    if (data.id && waiting.has(data.id)) {
      waiting.get(data.id)(data);
      waiting.delete(data.id);
    } else if (data.method === "Runtime.exceptionThrown" || (data.method === "Runtime.consoleAPICalled" && data.params.type === "error") || (data.method === "Log.entryAdded" && data.params.entry.level === "error")) {
      if (!JSON.stringify(data.params).includes("/favicon.ico")) said.push(JSON.stringify(data.params).slice(0, 500));
    }
  });
  const send = (method, params = {}) =>
    new Promise((done) => {
      const n = ++id;
      waiting.set(n, done);
      socket.send(JSON.stringify({ id: n, method, params }));
    });
  const evaluate = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result?.result?.value;
  const until = async (expression, ms = 10000) => {
    for (let waited = 0; waited < ms; waited += 100) {
      if (await evaluate(expression)) return true;
      await sleep(100);
    }
    return false;
  };
  const size = (width, height) => send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
  const drawn = "document.querySelector('#talk textarea') !== null && !(document.querySelector('#talk .hint')?.textContent ?? '').startsWith('Reading')";
  const go = async (path) => {
    await send("Page.navigate", { url: origin + path });
    await until("document.readyState === 'complete' && " + drawn);
    await sleep(300);
  };
  const photograph = async (name) => {
    const shot = await send("Page.captureScreenshot", { format: "png" });
    writeFileSync(join(out, name + ".png"), Buffer.from(shot.result.data, "base64"));
  };
  /** What the frame is, measured: the three columns, the rail, the page, what is set and what is kept. */
  const measure = () =>
    evaluate(
      "(() => { const app = document.getElementById('app'); const talk = document.getElementById('talk').getBoundingClientRect(); const space = document.getElementById('space').getBoundingClientRect(); const rail = document.getElementById('rail')?.getBoundingClientRect(); return { columns: getComputedStyle(app).gridTemplateColumns, set: app.getAttribute('data-talk'), talk: Math.round(talk.width), left: Math.round(talk.left), page: Math.round(space.width), rail: rail ? Math.round(rail.width) : null, shown: getComputedStyle(document.getElementById('talk')).display !== 'none', app: Math.round(app.getBoundingClientRect().width), kept: { ...localStorage }, window: innerWidth, sideways: document.documentElement.scrollWidth > innerWidth && getComputedStyle(document.body).overflowX !== 'hidden' }; })()",
    );
  const mouse = (type, x, y, buttons) => send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons, clickCount: type === "mouseMoved" ? 0 : 1 });
  /** A drag of the rail's left edge with the mouse, from where the edge is to x. */
  const drag = async (toX) => {
    const from = (await measure()).left + 3;
    await mouse("mouseMoved", from, 450, 0);
    await mouse("mousePressed", from, 450, 1);
    const steps = 8;
    for (let i = 1; i <= steps; i++) await mouse("mouseMoved", Math.round(from + ((toX - from) * i) / steps), 450 + i, 1);
    await mouse("mouseReleased", toX, 458, 0);
    await sleep(150);
  };
  const KEYS = { ArrowLeft: 37, ArrowRight: 39, Home: 36, End: 35, Enter: 13, Tab: 9, " ": 32 };
  const press = async (key, shift = false) => {
    const event = { key, code: key === " " ? "Space" : key, windowsVirtualKeyCode: KEYS[key], modifiers: shift ? 8 : 0 };
    await send("Input.dispatchKeyEvent", { type: key === "Enter" || key === " " ? "keyDown" : "rawKeyDown", ...(key === "Enter" ? { text: "\r" } : key === " " ? { text: " " } : {}), ...event });
    await send("Input.dispatchKeyEvent", { type: "keyUp", ...event });
    await sleep(120);
  };
  const focused = () => evaluate("(document.activeElement?.className || document.activeElement?.tagName || '') + ''");

  await send("Page.enable");
  await send("Runtime.enable");
  await send("Log.enable");
  await size(1440, 900);
  if (password) {
    await send("Page.navigate", { url: origin + "/" });
    await until("document.readyState === 'complete' && document.querySelector('input[type=password]') !== null", 8000);
    await evaluate("(() => { const p = document.querySelector('input[type=password]'); if (p) { p.value = " + JSON.stringify(password) + "; p.form.requestSubmit(); } })()");
    await until("document.querySelector('#where') !== null", 8000);
  }
  await go("/p/lantern");
  await evaluate("localStorage.clear()");
  await go("/p/lantern");
  const FOLD = "document.querySelector('#where .t-fold')";
  const foldWords = () => evaluate(FOLD + ".innerText.replace(/\\s+/g, ' ').trim()");
  const foldName = () => evaluate(FOLD + ".getAttribute('aria-label')");

  // ---- a browser that never chose: folded away, and the one toggle in the top bar
  let m = await measure();
  check("in a browser that never chose it is folded away: it takes no room, the page has it all, and nothing is kept", m.set === "folded" && m.shown === false && m.talk === 0 && m.rail === 156 && m.page === 1440 - 156 && m.columns === "156px 1284px 0px" && Object.keys(m.kept).length === 0 && m.sideways === false, m);
  check("its one toggle is in the top bar, to the left of the Menu, and nowhere else: no tab is left on the right edge", await evaluate("(() => { const all = document.querySelectorAll('.t-fold'); const f = all[0]; const menu = document.querySelector('#where .menub').getBoundingClientRect(); const r = f.getBoundingClientRect(); return all.length === 1 && f.closest('#where') !== null && r.right <= menu.left && menu.left - r.right < 40 && menu.right <= innerWidth && document.querySelector('#talk .t-fold') === null && document.querySelector('#where .clock') === null; })()"), await evaluate("document.querySelector('#where .right').innerHTML"));
  check("folded, the toggle says what it does", (await foldName()) === "Show the Provost Agent" && (await evaluate(FOLD + ".getAttribute('aria-expanded') === 'false' && " + FOLD + ".getAttribute('aria-controls') === 'talk'")) && (await foldWords()) === "Provost Agent", [await foldName(), await foldWords()]);
  await photograph("1-folded-by-default");

  // ---- opened by the toggle, with the mouse
  const pressToggle = async () => {
    const at = await evaluate("(() => { const f = " + FOLD + ".getBoundingClientRect(); return { x: Math.round(f.left + f.width / 2), y: Math.round(f.top + f.height / 2) }; })()");
    await mouse("mouseMoved", at.x, at.y, 0);
    await mouse("mousePressed", at.x, at.y, 1);
    await mouse("mouseReleased", at.x, at.y, 0);
    await sleep(200);
  };
  await pressToggle();
  m = await measure();
  check("a press on the toggle opens it at the stylesheet's own columns (156, the page, 300), and his choice is kept", m.set === null && m.shown === true && m.talk === 300 && m.rail === 156 && m.columns === "156px 984px 300px" && m.kept["provost.talk.folded"] === "0" && m.kept["provost.talk.width"] === undefined, m);
  check("open, the toggle says it hides it", (await foldName()) === "Hide the Provost Agent" && (await evaluate(FOLD + ".getAttribute('aria-expanded')")) === "true", await foldName());
  check("the handle is on the rail's left edge", await evaluate("(() => { const t = document.getElementById('talk').getBoundingClientRect(); const g = document.querySelector('#talk .t-grip').getBoundingClientRect(); return g.left - t.left >= 0 && g.left - t.left <= 1 && g.width === 7 && g.height > 800; })()"), await evaluate("(() => { const r = (e) => { const b = e.getBoundingClientRect(); return [b.left, b.top, b.right, b.bottom]; }; return [r(document.getElementById('talk')), r(document.querySelector('#talk .t-grip'))]; })()"));
  check("the handle shows the cursor that says it can be dragged sideways", (await evaluate("getComputedStyle(document.querySelector('#talk .t-grip')).cursor")) === "col-resize", null);
  await photograph("1-open");
  await go("/p/lantern");
  m = await measure();
  check("opened, a reload leaves it open", m.set === null && m.shown === true && m.talk === 300 && m.kept["provost.talk.folded"] === "0", m);

  // ---- dragged with the mouse
  // The handle is taken 3 in from the edge, and let go 200 to the left of there.
  await drag(m.left + 3 - 200);
  m = await measure();
  check("dragged 200 to the left with the mouse it is 500 wide, the page gave the room, and 500 is kept", m.talk === 500 && m.set === "set" && m.kept["provost.talk.width"] === "500" && m.page === 1440 - 156 - 500, m);
  await photograph("2-dragged-wide");
  await drag(60);
  m = await measure();
  check("dragged far past its greatest it stops at 504 and the page keeps 780, its width in the narrowest frame", m.talk === 504 && m.page === 780 && m.kept["provost.talk.width"] === "504", m);
  await photograph("3-dragged-widest");
  await drag(1430);
  m = await measure();
  check("dragged far to the right it stops at 240", m.talk === 240 && m.page === 1440 - 156 - 240 && m.kept["provost.talk.width"] === "240", m);
  await photograph("4-dragged-narrow");
  check("nothing on the page was selected by the drags", (await evaluate("String(getSelection())")) === "", await evaluate("String(getSelection())"));

  // ---- the keyboard
  await evaluate("document.querySelector('#talk .t-grip').focus()");
  await press("ArrowLeft");
  check("Left on the handle widens it by 16", (await measure()).talk === 256, await measure());
  await press("ArrowLeft", true);
  check("Shift and Left widens it by 64", (await measure()).talk === 320, await measure());
  await press("ArrowRight");
  check("Right narrows it by 16, and it is kept", (await measure()).talk === 304 && (await measure()).kept["provost.talk.width"] === "304", await measure());
  await photograph("5-handle-in-focus");
  await press("Home");
  check("Home is the greatest", (await measure()).talk === 504, await measure());
  await press("End");
  check("End is the least", (await measure()).talk === 240, await measure());
  await press("Enter");
  m = await measure();
  check("Enter puts it back: 300, no width set, no width kept", m.talk === 300 && m.set === null && m.kept["provost.talk.width"] === undefined, m);
  await press("ArrowLeft", true);
  await press("ArrowLeft", true);
  check("set to 428 for what follows", (await measure()).talk === 428, await measure());

  // ---- folded, by the keyboard, with words in the box
  await evaluate("document.querySelector('#talk textarea').focus()");
  await send("Input.insertText", { text: "Half a thought, not sent" });
  await evaluate(FOLD + ".focus()");
  await press("Enter");
  m = await measure();
  check("Enter on the toggle folds it to nothing: the page takes the room, and the fold is kept", m.talk === 0 && m.shown === false && m.set === "folded" && m.page === 1440 - 156 && m.kept["provost.talk.folded"] === "1" && m.kept["provost.talk.width"] === "428", m);
  check("folded, the toggle is where it was, still in focus, and says what it does", await evaluate("(() => { const f = " + FOLD + "; return document.activeElement === f && f.getAttribute('aria-label') === 'Show the Provost Agent' && f.getAttribute('aria-expanded') === 'false'; })()"), await evaluate(FOLD + ".outerHTML"));
  check("folded, the conversation and the box are not drawn and the handle is gone", await evaluate("document.querySelector('#talk textarea').getClientRects().length === 0 && document.querySelector('#talk .t-grip') === null"), null);
  await photograph("6-folded");
  await press(" ");
  m = await measure();
  check("Space on the toggle brings it back at the width he set, with his words still in the box", m.talk === 428 && m.set === "set" && m.kept["provost.talk.folded"] === "0" && (await evaluate("document.querySelector('#talk textarea').value")) === "Half a thought, not sent", m);

  // ---- a reload, either way
  await evaluate(FOLD + ".click()");
  await go("/p/lantern");
  m = await measure();
  check("folded, a reload leaves it folded", m.talk === 0 && m.set === "folded" && m.kept["provost.talk.folded"] === "1", m);
  await pressToggle();
  m = await measure();
  check("a click on the toggle brings it back at the width he set before the reload", m.talk === 428 && m.set === "set", m);
  await go("/p/lantern");
  m = await measure();
  check("after another reload it is open at that width", m.talk === 428 && m.set === "set" && m.kept["provost.talk.width"] === "428" && m.kept["provost.talk.folded"] === "0", m);

  // ---- a reply arriving while it is folded
  const before = await evaluate("document.querySelectorAll('#talk .pvb .said').length");
  await evaluate("document.querySelector('#talk textarea').focus()");
  await send("Input.insertText", { text: "Is the newest page first in the list?" });
  // Enter, then the fold at once: a kernel whose turn answers in a fraction of a second would otherwise have
  // answered before the rail was folded. What the toggle says is watched from the fold on.
  const enter = { key: "Enter", code: "Enter", windowsVirtualKeyCode: KEYS.Enter, modifiers: 0 };
  await send("Input.dispatchKeyEvent", { type: "keyDown", text: "\r", ...enter });
  await send("Input.dispatchKeyEvent", { type: "keyUp", ...enter });
  await evaluate(FOLD + ".click()");
  const watched = [];
  let pictured = false;
  for (let waited = 0; waited < 3000; waited += 40) {
    const now = [await foldWords(), await foldName()];
    if (watched.length === 0 || watched[watched.length - 1][0] !== now[0]) watched.push(now);
    if (!pictured && /Provost is answering/.test(now[0])) {
      await photograph("7-folded-answering");
      pictured = true;
    }
    if (/1 new reply/.test(now[0])) break;
    if (pictured && waited > 400) break;
    await sleep(40);
  }
  const sent = await until("(document.querySelector('#talk textarea').value === '') && [...document.querySelectorAll('#talk .me .you')].some((e) => e.textContent === 'Is the newest page first in the list?')", 4000);
  check("his words are sent from the box with Enter", sent, await evaluate("document.querySelector('#talk').innerText.slice(-300)"));
  check("folded while the turn is at work, the toggle says Provost is answering", watched.some(([words, name]) => /Provost is answering/.test(words) && name === "Show the Provost Agent, Provost is answering"), watched);
  const arrived = await until("/1 new reply/.test(" + FOLD + ".innerText)", 12000);
  check("the reply that arrives while it is folded is said on the toggle: 1 new reply, with its mark", arrived && (await evaluate(FOLD + ".classList.contains('new') && " + FOLD + ".querySelector('.t-waits') !== null")), await foldWords());
  check("and in the toggle's name, and once in the polite live region", await evaluate(FOLD + ".getAttribute('aria-label') === 'Show the Provost Agent, 1 new reply' && document.querySelector('#where .t-live').textContent.trim() === '1 new reply' && document.querySelector('#where .t-live').getAttribute('aria-live') === 'polite'"), await foldName());
  m = await measure();
  check("the reply did not open the rail", m.set === "folded" && m.shown === false && m.kept["provost.talk.folded"] === "1", m);
  await photograph("8-folded-new-reply");
  await evaluate(FOLD + ".click()");
  await sleep(300);
  check("opened, the reply is there, the newest words are in sight, and nothing is counted any more", await evaluate("(() => { const c = document.getElementById('conv'); return document.querySelectorAll('#talk .pvb .said').length === " + before + " + 1 && Math.abs(c.scrollHeight - c.clientHeight - c.scrollTop) < 2 && document.querySelector('.t-waits') === null && " + FOLD + ".getAttribute('aria-expanded') === 'true'; })()"), await evaluate("document.querySelector('#talk').innerText.slice(-300)"));
  await photograph("9-opened-with-the-reply");

  // ---- narrower windows: open at what he set, open with no width set, and folded
  await evaluate("localStorage.setItem('provost.talk.width', '640')");
  for (const [width, most] of [[1340, 412], [1200, 272], [390, 272]]) {
    await size(width, 844);
    await go("/p/lantern");
    m = await measure();
    check("a window " + width + " wide holds a width of 640 to " + most + ", and the page keeps 780 or more", m.talk === most && m.page >= 780 && m.kept["provost.talk.width"] === "640", m);
  }
  await evaluate("localStorage.clear(); localStorage.setItem('provost.talk.folded', '0')");
  const usual = {};
  for (const width of [1440, 1340, 1200, 1100, 390]) {
    await size(width, width === 390 ? 844 : 900);
    await go("/p/lantern");
    m = await measure();
    usual[width] = m;
    const narrow = width <= 1340;
    const frameWidth = Math.max(1200, width);
    if (width >= 928) {
      // Open, the frame keeps its 1200: in a narrower window the top bar holds to the window, so the Menu is never cut off.
      const ends = async () => evaluate("(() => { const f = " + FOLD + ".getBoundingClientRect(); const b = document.querySelector('#where .menub').getBoundingClientRect(); return { fold: Math.round(f.left), menu: Math.round(b.right), bar: Math.round(document.getElementById('where').getBoundingClientRect().width) }; })()");
      const reach = await ends();
      await evaluate("document.querySelector('#where .menub').click()");
      await sleep(150);
      const panel = await evaluate("(() => { const p = document.getElementById('menu'); if (p === null) return null; const r = p.getBoundingClientRect(); return { left: Math.round(r.left), right: Math.round(r.right) }; })()");
      await evaluate("document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))");
      await evaluate("scrollTo(10000, 0)");
      await sleep(100);
      const scrolled = await ends();
      await evaluate("scrollTo(0, 0)");
      check("a window " + width + " wide, open: the toggle, the Menu and the Menu's own panel are on screen, and stay so with the frame scrolled sideways", reach.fold >= 0 && reach.menu <= width && reach.bar === width && panel !== null && panel.left >= 0 && panel.right <= width && scrolled.fold >= 0 && scrolled.menu <= width, { reach, panel, scrolled });
    }
    check("a window " + width + " wide, open with no width set, has the stylesheet's own columns (" + (narrow ? "148, the page, 272" : "156, the page, 300") + ")", m.set === null && m.columns === (narrow ? "148px " + (frameWidth - 148 - 272) + "px 272px" : "156px " + (frameWidth - 156 - 300) + "px 300px") && m.app === frameWidth && m.kept["provost.talk.width"] === undefined, m);
    await photograph("10-open-" + width);
  }
  check("open, a phone-width window is as it was: the frame keeps its 1200 and is not squeezed", usual[390].app === 1200 && usual[390].talk === 272 && usual[390].left === 928, usual[390]);
  await evaluate("localStorage.clear()");
  for (const width of [1440, 1340, 1200, 1100, 390]) {
    await size(width, width === 390 ? 844 : 900);
    await go("/p/lantern");
    m = await measure();
    const narrow = width <= 1340;
    const least = narrow ? 928 : 936;
    const frameWidth = Math.max(least, width);
    const reach = await evaluate("(() => { const f = " + FOLD + ".getBoundingClientRect(); const b = document.querySelector('#where .menub').getBoundingClientRect(); return { fold: Math.round(f.left), menu: Math.round(b.right) }; })()");
    check("a window " + width + " wide, folded, gives the page all but the left rail (" + (narrow ? 148 : 156) + "), in a frame " + frameWidth + " wide" + (width >= least ? ", with no sideways scroll and the toggle and the Menu on screen" : ""), m.set === "folded" && m.talk === 0 && m.app === frameWidth && m.page === frameWidth - (narrow ? 148 : 156) && (width < least || (m.sideways === false && reach.fold >= 0 && reach.menu <= width)), { ...m, reach });
    await photograph("11-folded-" + width);
    if (width === 390) console.log("note  at 390 wide the folded frame is " + m.app + " wide; the toggle starts at " + reach.fold + " and the Menu ends at " + reach.menu + ": both are reached by scrolling sideways, as the plan records.");
  }

  // ---- words on a page that say "to the Provost Agent" open it when pressed, with the cursor in its box
  await size(1440, 900);
  await evaluate("localStorage.clear()");
  await go("/p/lantern?tab=releases");
  await evaluate("[...document.querySelectorAll('.main button')].find((b) => b.innerText.trim() === '+ New Release')?.click()");
  const words = await until("document.querySelector('.main form.nf button.tell-link') !== null", 4000);
  m = await measure();
  check("'+ New Release' says 'Or tell Provost, to the Provost Agent.', the rail still folded away", words && m.set === "folded" && (await evaluate("document.querySelector('.main form.nf .btns span').innerText.replace(/\\s+/g, ' ').trim()")) === "Or tell Provost, to the Provost Agent.", await evaluate("document.querySelector('.main form.nf .btns')?.innerText ?? null"));
  await evaluate("document.querySelector('.main form.nf button.tell-link').click()");
  const inBox = await until("document.activeElement === document.querySelector('#talk textarea')", 4000);
  m = await measure();
  check("pressed, the words open Provost Agent with the cursor in its box, and it is kept open as his choice", inBox && m.set !== "folded" && m.shown === true && m.kept["provost.talk.folded"] === "0", m);
  check("the box he was writing in on the page is still there, with nothing typed for him", await evaluate("document.querySelector('.main form.nf textarea') !== null && document.querySelector('#talk textarea').value === ''"), "");
  await photograph("12-words-open-the-rail");

  // ---- the line said when the budget is spent (the room put to nothing in the page; see the head of this file)
  await evaluate("localStorage.setItem('provost.talk.folded', '0')");
  await send("Page.addScriptToEvaluateOnNewDocument", {
    source:
      "(() => { const real = window.fetch; const spend = (v) => { if (v && typeof v === 'object') { if (v.nearest_cap && typeof v.nearest_cap === 'object' && 'room_cents' in v.nearest_cap) v.nearest_cap.room_cents = 0; for (const k of Object.keys(v)) spend(v[k]); } return v; }; window.fetch = async (...a) => { const r = await real(...a); const url = String(a[0] instanceof Request ? a[0].url : a[0]); if (!/\\/api\\/(place|conversation)/.test(url) || !r.ok) return r; const body = spend(await r.json()); return new Response(JSON.stringify(body), { status: r.status, headers: r.headers }); }; })()",
  });
  await go("/p/lantern");
  const line = await evaluate("document.querySelector('#talk .t-f p.spent')?.innerText ?? null");
  const told = typeof line === "string" ? /^The budget of (REL-\d+) is spent\. The agents' work has stopped; Provost still answers you here, and what each answer costs is counted\. Raise it on the Release's page, under Budget and dates\.$/.exec(line.replace(/\s+/g, " ").trim()) : null;
  check("with no room left the line by the box says the budget is spent and where to raise it", told !== null, line);
  await photograph("13-budget-spent-line");
  await evaluate("document.querySelector('#talk .t-f p.spent a').click()");
  const went = await until("location.pathname === '/p/lantern/r/" + (told?.[1] ?? "REL-0") + "'", 4000);
  check("its link goes to that Release's page, with Budget and dates open to change", went && (await until("document.querySelector('.main .budact form.given') !== null", 4000)), await evaluate("location.pathname + location.search + location.hash"));
  await photograph("14-release-budget-and-dates");
  await evaluate("localStorage.clear()");

  check("the pages said nothing wrong on the console", said.length === 0, said);
  socket.close();
} catch (error) {
  failures.push("the check itself: " + (error instanceof Error ? error.message : String(error)));
  console.log("WRONG the check itself: " + (error instanceof Error ? (error.stack ?? error.message) : String(error)));
} finally {
  child.kill();
  await sleep(300);
  try {
    rmSync(profile, { recursive: true, force: true });
  } catch {
    // Chrome may still hold a file of it.
  }
}
console.log(failures.length === 0 ? "\nEvery step went as it should." : "\n" + failures.length + " step(s) did not: " + failures.join("; "));
process.exit(failures.length === 0 ? 0 : 1);
