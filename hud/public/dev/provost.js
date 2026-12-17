// Provost's window on DEV. The plain script activates only when the address carries
// "#provost=<code>" or the page's own sessionStorage["provost-window"] is "1". It needs nothing else.
//
// What it does: takes the one-time code out of the address, sets that flag, and puts one fixed frame on the page
// whose page is Provost's own (<Provost>/window). It then speaks with that frame by window.postMessage and with
// nothing else. Every message it takes must come from Provost's origin and from that frame; every message it
// sends goes to Provost's origin only.
//
// One message moves the page: "go", with the address of the same screen on the DEV of another line of work, which
// Provost made with a new one-time code. The page goes there only when the address is an http or https address that
// carries such a code.
//
// What it tells the frame: the screen's address (path and query), its title, the ids in the page's `data-provost`
// attributes that look like FEA-<n> or TSK-<n>, and, when he points, the one thing he clicked: its mark, its label,
// at most 120 characters of its visible text and a short CSS path. It reads nothing else of the page: no field's
// value, no cookie, no storage but its own flag.
(function () {
  "use strict";

  // The HUD's colours, as hud/src/style.css names them: this script runs on a Product's page and cannot read that sheet.
  // (hud/test/palette.test.ts holds the two to each other.)
  var PAPER = "#f4e7cf"; // --paper, the window's ground while its page loads
  var FRAME = "#1c110b"; // --walnut-deep, a mark's disc
  var ON = "#fbf3e2"; // --card, the number on it
  var ACC = "#b83c08"; // --acc, the thing pointed at
  var SHADE = "14,7,3"; // --shade

  var FLAG = "provost-window";
  var FRAME_ID = "provost-window-frame";
  var script = document.currentScript;
  if (!script || !script.src || document.getElementById(FRAME_ID)) return;
  var provost = new URL(script.src, location.href).origin;

  // The code leaves the address at once, so it is in no bookmark, no copy of the address and no later request.
  var code = null;
  if (location.hash.indexOf("#provost=") === 0) {
    code = location.hash.slice("#provost=".length);
    history.replaceState(history.state, "", location.pathname + location.search);
    if (!/^[A-Za-z0-9._~-]{1,200}$/.test(code)) code = null;
  }
  var flagged = false;
  try {
    if (code !== null) sessionStorage.setItem(FLAG, "1");
    flagged = sessionStorage.getItem(FLAG) === "1";
  } catch (error) {
    // A browser that keeps no storage for this page: the window lives for this one page.
    flagged = code !== null;
  }
  if (!flagged) return;

  var EDGE = 12;
  var TOP = 2147483647;
  var frame = document.createElement("iframe");
  frame.id = FRAME_ID;
  frame.title = "Provost";
  frame.src = provost + "/window" + (code !== null ? "#code=" + encodeURIComponent(code) : "");
  var open = false;
  var compact = 0;
  var left = false;

  /** Open: 370 by 780 at the right edge, never taller than the viewport less 24. Folded: a 150 by 40 tab at the bottom right. */
  function size() {
    var width = open ? Math.min(370, Math.max(150, window.innerWidth - 2 * EDGE)) : 150;
    var height = open ? Math.min(compact || 780, Math.max(40, window.innerHeight - 24)) : 40;
    frame.style.cssText =
      "position:fixed;" + (left ? "left:" : "right:") + EDGE + "px;" + (open && !compact ? "top:" + EDGE + "px;" : "bottom:" + EDGE + "px;") +
      "width:" + width + "px;height:" + height + "px;border:0;border-radius:10px;z-index:" + TOP + ";background:" + PAPER + ";" +
      "box-shadow:0 12px 40px rgba(" + SHADE + ",.3),0 0 0 1px rgba(" + SHADE + ",.2);color-scheme:light";
  }
  size();

  function tell(message) {
    var to = frame.contentWindow;
    if (to) to.postMessage(message, provost);
  }

  function screenOf() {
    return location.pathname + location.search;
  }

  /** Every distinct `data-provost` value on the page that looks like a Feature's or a Task's id. */
  function featuresOf() {
    var found = [];
    var marked = document.querySelectorAll("[data-provost]");
    for (var i = 0; i < marked.length; i++) {
      var value = marked[i].getAttribute("data-provost");
      if (/^(FEA|TSK)-\d+$/.test(value) && found.indexOf(value) < 0) found.push(value);
    }
    return found;
  }

  function tellScreen(type) {
    tell({ provost: 1, type: type, screen: screenOf(), title: document.title, features: featuresOf() });
  }

  // ---- the numbered marks beside what changed on this screen ----

  var marks = [];
  var dots = [];

  function clearDots() {
    for (var i = 0; i < dots.length; i++) dots[i].remove();
    dots = [];
  }

  function firstMarked(mark) {
    var marked = document.querySelectorAll("[data-provost]");
    for (var i = 0; i < marked.length; i++) if (marked[i].getAttribute("data-provost") === mark) return marked[i];
    return null;
  }

  function drawDots() {
    clearDots();
    if (!open) return;
    var marked = [];
    for (var i = 0; i < marks.length; i++) {
      var element = firstMarked(marks[i].mark);
      if (!element) continue;
      // Two changes on one thing: the second dot stands under the first.
      var before = 0;
      for (var k = 0; k < marked.length; k++) if (marked[k] === element) before++;
      marked.push(element);
      var box = element.getBoundingClientRect();
      var dot = document.createElement("div");
      dot.setAttribute("data-provost-dot", String(marks[i].n));
      dot.textContent = String(marks[i].n);
      dot.style.cssText =
        "position:absolute;left:" + Math.max(2, Math.round(box.left + window.scrollX - 26)) + "px;top:" + Math.round(box.top + window.scrollY + 2 + 23 * before) + "px;" +
        "width:20px;height:20px;border-radius:50%;background:" + FRAME + ";color:" + ON + ";font:700 11px/20px system-ui,sans-serif;text-align:center;" +
        "z-index:" + (TOP - 2) + ";pointer-events:none";
      document.body.appendChild(dot);
      dots.push(dot);
    }
  }

  // ---- pointing: the next click on the page is taken as pointing, and is not passed to the page ----

  var pointing = false;
  var outline = null;
  var cursorWas = "";

  function isOurs(element) {
    return element === frame || element === outline || (element.hasAttribute && element.hasAttribute("data-provost-dot"));
  }

  function over(event) {
    var element = event.target;
    if (!outline || !element || !element.getBoundingClientRect || isOurs(element)) return;
    var box = element.getBoundingClientRect();
    outline.style.cssText =
      "position:fixed;left:" + Math.round(box.left) + "px;top:" + Math.round(box.top) + "px;width:" + Math.round(box.width) + "px;height:" + Math.round(box.height) + "px;" +
      "outline:2px solid " + ACC + ";outline-offset:1px;border-radius:3px;pointer-events:none;z-index:" + (TOP - 1);
  }

  /** A short CSS path to the element: at most five steps up, stopping at an id; at most 200 characters. */
  function pathOf(element) {
    var steps = [];
    for (var at = element; at && at.nodeType === 1 && at !== document.documentElement && steps.length < 5; at = at.parentElement) {
      var step = at.tagName.toLowerCase();
      if (at.id && /^[A-Za-z][\w-]*$/.test(at.id)) {
        steps.unshift(step + "#" + at.id);
        break;
      }
      var same = 0;
      var nth = 0;
      var siblings = at.parentElement ? at.parentElement.children : [];
      for (var i = 0; i < siblings.length; i++) {
        if (siblings[i].tagName !== at.tagName) continue;
        same++;
        if (siblings[i] === at) nth = same;
      }
      steps.unshift(same > 1 ? step + ":nth-of-type(" + nth + ")" : step);
    }
    var path = steps.join(" > ");
    return path.length > 200 ? path.slice(path.length - 200) : path;
  }

  function pointedAt(element) {
    var marked = element.closest("[data-provost]");
    var label = element.getAttribute("aria-label") || element.getAttribute("data-provost-label") || (marked ? marked.getAttribute("data-provost-label") : null);
    if (element.closest("[data-provost-private]")) {
      return { provost: 1, type: "pointed", screen: screenOf(), mark: null, label: "Private element", text: "", path: "" };
    }
    var fields = "input, textarea, select, [contenteditable], [data-provost-private]";
    var privateText = element.closest(fields) || element.querySelector(fields);
    var text = privateText ? "" : (element.innerText || "").replace(/\s+/g, " ").trim();
    return {
      provost: 1,
      type: "pointed",
      screen: screenOf(),
      mark: marked ? marked.getAttribute("data-provost") : null,
      label: label || null,
      text: text.slice(0, 120),
      path: pathOf(element),
    };
  }

  function click(event) {
    var element = event.target;
    if (!element || element.nodeType !== 1 || isOurs(element)) return;
    event.preventDefault();
    event.stopPropagation();
    event.stopImmediatePropagation();
    point(false);
    tell(pointedAt(element));
  }

  function key(event) {
    if (event.key !== "Escape") return;
    point(false);
    // Pointing ended with nothing pointed at: the screen is told again, which the frame takes as its end.
    tellScreen("screen");
  }

  function point(on) {
    if (on === pointing) return;
    pointing = on;
    if (on) {
      cursorWas = document.documentElement.style.cursor;
      document.documentElement.style.cursor = "crosshair";
      outline = document.createElement("div");
      outline.style.cssText = "position:fixed;pointer-events:none;display:none";
      document.body.appendChild(outline);
      document.addEventListener("mousemove", over, true);
      document.addEventListener("click", click, true);
      document.addEventListener("keydown", key, true);
    } else {
      document.documentElement.style.cursor = cursorWas;
      if (outline) outline.remove();
      outline = null;
      document.removeEventListener("mousemove", over, true);
      document.removeEventListener("click", click, true);
      document.removeEventListener("keydown", key, true);
    }
  }

  // ---- what the frame says ----

  function screenMoved() {
    previous = JSON.stringify([location.href, document.title, featuresOf()]);
    point(false);
    tellScreen("screen");
  }

  // SPA routers often use pushState/replaceState without a popstate event.
  // Observe the rendered page without replacing the application's history methods.
  var previous = "";
  var scan = 0;
  function refresh() {
    scan = 0;
    var key = JSON.stringify([location.href, document.title, featuresOf()]);
    if (previous !== key) screenMoved();
  }
  var observer = new MutationObserver(function () {
    if (!scan) scan = requestAnimationFrame(refresh);
  });

  function resized() {
    size();
    drawDots();
  }

  /** The same screen on another line's DEV: only an http or https address that carries Provost's one-time code. */
  function go(address) {
    if (typeof address !== "string" || address.length > 4000) return;
    var to;
    try {
      to = new URL(address);
    } catch (error) {
      // Not an address: the page stays where it is.
      return;
    }
    if ((to.protocol !== "http:" && to.protocol !== "https:") || to.hash.indexOf("#provost=") !== 0) return;
    location.assign(to.href);
  }

  function end() {
    point(false);
    clearDots();
    observer.disconnect();
    if (scan) cancelAnimationFrame(scan);
    if (window.navigation) window.navigation.removeEventListener("currententrychange", screenMoved);
    frame.remove();
    window.removeEventListener("message", hear);
    window.removeEventListener("popstate", screenMoved);
    window.removeEventListener("hashchange", screenMoved);
    window.removeEventListener("resize", resized);
    try {
      sessionStorage.removeItem(FLAG);
    } catch (error) {
      // No storage was kept, so there is no flag to take away.
    }
  }

  function hear(event) {
    if (event.origin !== provost || event.source !== frame.contentWindow) return;
    var message = event.data;
    if (!message || typeof message !== "object" || message.provost !== 1) return;
    if (message.type === "ready") tellScreen("hello");
    else if (message.type === "size") {
      open = message.open === true;
      left = message.left === true;
      compact = Number.isFinite(message.height) ? Math.min(780, Math.max(100, Math.ceil(message.height))) : 0;
      if (!open) point(false);
      size();
      drawDots();
    } else if (message.type === "point") point(message.on === true);
    else if (message.type === "reload") window.location.reload();
    else if (message.type === "marks") {
      marks = [];
      var given = Array.isArray(message.marks) ? message.marks : [];
      for (var i = 0; i < given.length && i < 99; i++) {
        if (given[i] && typeof given[i].n === "number" && typeof given[i].mark === "string") marks.push({ n: Math.floor(given[i].n), mark: given[i].mark });
      }
      drawDots();
    } else if (message.type === "go") go(message.address);
    else if (message.type === "end") end();
  }

  window.addEventListener("message", hear);
  window.addEventListener("popstate", screenMoved);
  window.addEventListener("hashchange", screenMoved);
  window.addEventListener("resize", resized);
  (document.body || document.documentElement).appendChild(frame);
  previous = JSON.stringify([location.href, document.title, featuresOf()]);
  observer.observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ["data-provost"] });
  if (window.navigation) window.navigation.addEventListener("currententrychange", screenMoved);
})();
