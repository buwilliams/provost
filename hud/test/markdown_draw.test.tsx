// A Markdown document drawn (parts/Markdown.tsx), and where the HUD draws one (parts/Doc.tsx). A document is
// written by an agent, so most of this is what a hostile one cannot do: run a script, load anything, or put a link
// on the page that goes anywhere but http, https, mailto or the HUD itself.

import { render } from "preact";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DocRef } from "../src/api";
import { Doc } from "../src/parts/Doc";
import { DRAWN_AT_ONCE, Markdown, drawnAtOnce, isMarkdown } from "../src/parts/Markdown";
import { parse, weight } from "../src/parts/markdown";
import { T0 } from "./frame_made_up";
import { kernelOf, until } from "./speak_made_up";

let root: HTMLElement;
const struck = () => (window as unknown as { struck?: unknown }).struck;
beforeEach(() => {
  root = document.createElement("div");
  document.body.appendChild(root);
  delete (window as unknown as { struck?: unknown }).struck;
});
afterEach(() => {
  render(null, root);
  root.remove();
  vi.unstubAllGlobals();
});

const draw = (text: string, whole = false): HTMLElement => {
  render(<Markdown text={text} whole={whole} />, root);
  return root.querySelector<HTMLElement>(".doc.md")!;
};
const html = (text: string): string => draw(text).innerHTML;
const texts = (selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent);

/** The only elements a document may make, and the only attributes each may carry. */
const ELEMENTS = new Set(["H3", "H4", "H5", "H6", "P", "BR", "EM", "STRONG", "DEL", "CODE", "PRE", "BLOCKQUOTE", "UL", "OL", "LI", "INPUT", "DIV", "TABLE", "THEAD", "TBODY", "TR", "TH", "TD", "HR", "A", "SPAN"]);
const ATTRIBUTES = new Set(["class", "href", "title", "rel", "target", "start", "colspan", "data-lang", "type", "disabled", "checked"]);
const CLASSES = /^(md-h[1-6]|md-nolink|md-target|md-task|md-tw|md-c|md-r|md-more)$/;
/** Where a link on the page may go. */
const MAY_GO = /^(https?:\/\/[^/\\]|mailto:[^/\\]|\/(?![/\\]))/i;

/** Nothing under the document's box is anything but the short list above; every link goes where it may. */
function onlyWhatIsAllowed(box: HTMLElement): void {
  for (const element of box.querySelectorAll("*")) {
    expect(ELEMENTS.has(element.tagName), "element " + element.tagName).toBe(true);
    for (const attribute of element.attributes) {
      expect(ATTRIBUTES.has(attribute.name), element.tagName + " " + attribute.name).toBe(true);
      expect(attribute.name.startsWith("on")).toBe(false);
    }
    for (const name of element.classList) expect(name).toMatch(CLASSES);
    if (element.tagName === "INPUT") expect([element.getAttribute("type"), element.hasAttribute("disabled")]).toEqual(["checkbox", true]);
  }
  for (const link of box.querySelectorAll("a")) {
    const href = link.getAttribute("href")!;
    expect(href, "href").toMatch(MAY_GO);
    expect(/[\u0000-\u0020]/.test(href)).toBe(false);
    if (/^https?:/i.test(href)) expect([link.getAttribute("target"), link.getAttribute("rel")]).toEqual(["_blank", "noopener noreferrer"]);
    else expect([link.getAttribute("target"), link.getAttribute("rel")]).toEqual([null, null]);
  }
  expect(box.querySelector("script, img, iframe, style, object, embed, svg, form, link, meta, base, video, audio, [style], [id], [src], [srcdoc]")).toBeNull();
  expect(struck()).toBeUndefined();
}

describe("a Markdown document is drawn as what it says", () => {
  it("headings sit under the page's own, by their level", () => {
    expect(html("# One\n\n## Two\n\n### Three\n\n#### Four\n\n##### Five\n\n###### Six\n\nSeven\n=====\n")).toBe(
      '<h3 class="md-h1">One</h3><h4 class="md-h2">Two</h4><h5 class="md-h3">Three</h5><h6 class="md-h4">Four</h6><h6 class="md-h5">Five</h6><h6 class="md-h6">Six</h6><h3 class="md-h1">Seven</h3>',
    );
  });

  it("paragraphs, emphasis, code, a line broken", () => {
    expect(html("Lantern keeps *one* lamp, **lit**, ~~dim~~, by `trim()`.  \nNext line\nruns on.\n\nSecond.")).toBe("<p>Lantern keeps <em>one</em> lamp, <strong>lit</strong>, <del>dim</del>, by <code>trim()</code>.  <br>Next line\nruns on.</p><p>Second.</p>");
  });

  it("lists: tight and loose, nested, numbered from where they start, and tasks as ticks he cannot press", () => {
    expect(html("- a\n- b\n  1. c\n  2. d\n")).toBe("<ul><li>a</li><li>b<ol><li>c</li><li>d</li></ol></li></ul>");
    expect(html("4. a\n5. b\n")).toBe('<ol start="4"><li>a</li><li>b</li></ol>');
    expect(html("- a\n\n- b\n")).toBe("<ul><li><p>a</p></li><li><p>b</p></li></ul>");
    draw("- [ ] to do\n- [x] done\n");
    const ticks = [...root.querySelectorAll<HTMLInputElement>("li.md-task > input")];
    expect(ticks.map((tick) => [tick.type, tick.disabled, tick.checked])).toEqual([
      ["checkbox", true, false],
      ["checkbox", true, true],
    ]);
    expect(texts("li.md-task")).toEqual(["to do", "done"]);
  });

  it("fenced code with its language, block quotes, rules", () => {
    expect(html("```rust\nfn main() { <b>*x*</b> }\n```\n\n> said\n> > twice\n\n---\n")).toBe(
      '<pre data-lang="rust"><code>fn main() { &lt;b&gt;*x*&lt;/b&gt; }\n</code></pre><blockquote><p>said</p><blockquote><p>twice</p></blockquote></blockquote><hr>',
    );
    expect(html("    indented\n")).toBe("<pre><code>indented\n</code></pre>");
  });

  it("tables, with alignment as a class and never as a style", () => {
    expect(html("| Name | Cost | When |\n|:--|--:|:-:|\n| Lantern | $4 |\n| a \\| b | *9* | now | more |\n")).toBe(
      '<div class="md-tw"><table><thead><tr><th>Name</th><th class="md-r">Cost</th><th class="md-c">When</th></tr></thead><tbody><tr><td>Lantern</td><td class="md-r">$4</td><td colspan="1"></td></tr><tr><td>a | b</td><td class="md-r"><em>9</em></td><td class="md-c">now</td></tr></tbody></table></div>',
    );
    expect(html("| a | b |\n|---|\n| 1 | 2 |")).toBe("<p>| a | b |\n|---|\n| 1 | 2 |</p>");
  });

  it("links: another page opens apart, an address of the HUD stays, an image is a link by its words", () => {
    expect(html('[Lantern](https://lantern.example/a "Its page") [mail](mailto:keeper@lantern.example) [Budget and dates](/p/lantern/configure) ![The lamp](https://lantern.example/lamp.png) <https://thimble.example> https://quill.example.')).toBe(
      '<p><a href="https://lantern.example/a" title="Its page (https://lantern.example/a)" target="_blank" rel="noopener noreferrer">Lantern</a> <a href="mailto:keeper@lantern.example">mail</a> <a href="/p/lantern/configure">Budget and dates</a> <a href="https://lantern.example/lamp.png" title="https://lantern.example/lamp.png" target="_blank" rel="noopener noreferrer">The lamp</a> <a href="https://thimble.example" target="_blank" rel="noopener noreferrer">https://thimble.example</a> <a href="https://quill.example" target="_blank" rel="noopener noreferrer">https://quill.example</a>.</p>',
    );
    onlyWhatIsAllowed(root.querySelector<HTMLElement>(".doc.md")!);
  });

  it("is drawn again when the text is another", () => {
    draw("# One");
    draw("Two");
    expect(root.innerHTML).toBe('<div class="doc md"><p>Two</p></div>');
  });
});

describe("what a hostile document cannot do", () => {
  it("HTML written in it is text: no script, picture, frame or style is made, and nothing runs", () => {
    const written = [
      "<script>window.struck = true</script>",
      "",
      '<img src=x onerror="window.struck = true">',
      "",
      'A line with <script>window.struck = 1</script> and <img src=x onerror="window.struck = 2"> and <a href="javascript:window.struck=3" onclick="window.struck=4">press</a> in it.',
      "",
      '<iframe src="javascript:window.struck=5"></iframe>',
      "<style>*{display:none}</style>",
      '<svg onload="window.struck=6"><script>window.struck=7</script></svg>',
      "<!-- <script>window.struck=8</script> -->",
      "<div",
      'onmouseover="window.struck=9">over</div>',
      "",
      "- <script>window.struck = 10</script>",
      "> <img src=x onerror=window.struck=11>",
      "",
      "| <script>window.struck=12</script> | b |",
      "|---|---|",
      "| <img src=x onerror=window.struck=13> | 2 |",
      "",
      "# <script>window.struck=14</script>",
      "",
      "```<script>",
      "<script>window.struck=15</script>",
      "```",
      "`<script>window.struck=16</script>`",
      '[<img src=x onerror=window.struck=17>](https://lantern.example "<script>window.struck=18</script>")',
    ].join("\n");
    const box = draw(written);
    onlyWhatIsAllowed(box);
    // Every one of them is there to be read.
    for (let n = 1; n <= 18; n++) expect(box.textContent! + (box.querySelector("a[title]")?.getAttribute("title") ?? ""), "struck " + n).toMatch(new RegExp("struck ?= ?" + n + "\\b"));
    expect(box.textContent!.split("<script>").length - 1).toBe(9);
    // Outside the one title, which is an attribute's text, no tag of theirs is in what the page holds.
    expect(box.innerHTML.replace(/ title="[^"]*"/g, "")).not.toMatch(/<(script|img|iframe|style|svg)\b/i);
    expect(box.querySelector("pre")!.hasAttribute("data-lang")).toBe(false);
  });

  it("entities become characters of text, never tags", () => {
    const box = draw("&lt;script&gt;window.struck = true&lt;/script&gt; &#x3C;img src=x onerror=window.struck=1&#62; &#60;b&#62;");
    expect(box.textContent).toBe("<script>window.struck = true</script> <img src=x onerror=window.struck=1> <b>");
    expect(box.innerHTML).toBe("<p>&lt;script&gt;window.struck = true&lt;/script&gt; &lt;img src=x onerror=window.struck=1&gt; &lt;b&gt;</p>");
    onlyWhatIsAllowed(box);
  });

  it("a link that would run, load or leave by a side door makes no link", () => {
    const targets = [
      "javascript:window.struck=1",
      "JaVaScRiPt:window.struck=1",
      "java\tscript:window.struck=1",
      "<java\tscript:window.struck=1>",
      "< javascript:window.struck=1>",
      "<\u0001javascript:window.struck=1>",
      "&#106;avascript:window.struck=1",
      "javascript&colon;window.struck=1",
      "&#x6A;avascript&#58;window.struck=1",
      "data:text/html,<script>window.struck=1</script>",
      "data:text/html;base64,PHNjcmlwdD53aW5kb3cuc3RydWNrPTE8L3NjcmlwdD4=",
      "vbscript:msgbox(1)",
      "file:///etc/hosts",
      "//evil.example",
      "/\\evil.example",
      "\\\\evil.example",
      "https:evil.example",
      "https:\\\\evil.example",
      "notes.md",
      "#part",
    ];
    const written = targets.map((target, n) => "[press " + n + "](" + target + ")").join("\n\n") + "\n\n![picture](javascript:window.struck=1)\n\n<javascript:window.struck=1>\n\n<data:text/html,x>\n\n[![x](javascript:window.struck=1)](vbscript:x)\n\njavascript:window.struck=1\n";
    const box = draw(written);
    expect(box.querySelectorAll("a").length).toBe(0);
    onlyWhatIsAllowed(box);
    for (let n = 0; n < targets.length; n++) expect(box.textContent).toContain("press " + n);
    // The words, then where they pointed, said as text.
    expect(texts(".md-nolink")[0]).toBe("press 0 (javascript:window.struck=1)");
    expect(texts(".md-nolink .md-target")).toContain(" (//evil.example)");
    // Pressing what is there does nothing.
    for (const each of box.querySelectorAll<HTMLElement>("*")) each.click();
    expect(struck()).toBeUndefined();
  });

  it("the links it may make are the three kinds, each with what goes with it", () => {
    const box = draw("[a](https://lantern.example) [b](HTTP://lantern.example/x) [c](mailto:keeper@lantern.example) [d](/p/lantern/configure) [e]( /p/lantern ) [f](<https://lantern.example/a b>)");
    expect([...box.querySelectorAll("a")].map((a) => [a.getAttribute("href"), a.getAttribute("target"), a.getAttribute("rel")])).toEqual([
      ["https://lantern.example", "_blank", "noopener noreferrer"],
      ["HTTP://lantern.example/x", "_blank", "noopener noreferrer"],
      ["mailto:keeper@lantern.example", null, null],
      ["/p/lantern/configure", null, null],
      ["/p/lantern", null, null],
      ["https://lantern.example/a%20b", "_blank", "noopener noreferrer"],
    ]);
    onlyWhatIsAllowed(box);
  });

  it("an attribute cannot be written into a link, a title or a language", () => {
    const box = draw('[a](https://lantern.example/"onmouseover="window.struck=1 "t\\" onclick=\\"window.struck=2")\n\n```js" onclick="window.struck=3\nx\n```\n');
    onlyWhatIsAllowed(box);
    expect(box.querySelector("a")!.getAttribute("href")).toBe('https://lantern.example/"onmouseover="window.struck=1');
    expect(box.querySelector("a")!.getAttribute("title")).toBe('t" onclick="window.struck=2 (https://lantern.example/"onmouseover="window.struck=1)');
    // A language is a plain word or it is not kept.
    expect(box.querySelector("pre")!.hasAttribute("data-lang")).toBe(false);
  });

  it("what is nested or long past all sense is still drawn, bounded, in time", () => {
    const from = performance.now();
    const many = [
      "[".repeat(5000) + "x" + "]".repeat(5000),
      "*a ".repeat(3000) + "b" + " a*".repeat(3000),
      "> ".repeat(2000) + "deep",
      Array.from({ length: 300 }, (_, n) => "  ".repeat(n) + "- item " + n).join("\n"),
      "x " + "`".repeat(100_000),
      "a" + "*_~".repeat(3000),
    ];
    for (const text of many) {
      const box = draw(text);
      onlyWhatIsAllowed(box);
      expect(box.textContent!.length).toBeGreaterThan(0);
    }
    expect(root.querySelectorAll("blockquote blockquote blockquote blockquote blockquote blockquote blockquote blockquote blockquote blockquote blockquote blockquote blockquote").length).toBe(0);
    expect(performance.now() - from).toBeLessThan(3000);
    const line = "x".repeat(1 << 20);
    expect(draw(line).textContent).toBe(line);
  });

  // The bound is on the clock, so it is wide: alone this takes about half a second, and beside every other
  // file on a busy machine (a release's runner) it has taken nearly four. What it holds is that the time does
  // not grow with the square of the length, which at this size would be minutes.
  it("a document of half a megabyte is read and drawn in seconds, not minutes, with its words kept", { timeout: 60_000 }, () => {
    const part = "## The lamp\n\nLantern keeps *one* lamp lit for [the keeper](https://lantern.example/keeper), and `trims` it **nightly**.\n\n- a wick\n- some oil\n  - and a match\n\n| what | how many |\n|---|--:|\n| wicks | 3 |\n\n> Thimble said so. <script>window.struck = true</script>\n\n```\nlight()\n```\n\n";
    const times = Math.ceil(500_000 / part.length);
    const from = performance.now();
    const box = draw(part.repeat(times), true);
    expect(performance.now() - from).toBeLessThan(30_000);
    expect(box.children.length).toBe(6 * times);
    expect(box.querySelectorAll("a").length).toBe(times);
    expect(box.textContent!.split("Lantern keeps one lamp lit for the keeper, and trims it nightly.").length - 1).toBe(times);
    expect(box.textContent!.split("<script>window.struck = true</script>").length - 1).toBe(times);
    expect(box.querySelector("script")).toBeNull();
    expect(struck()).toBeUndefined();
  });
});

describe("what the checks of item 246 found", () => {
  it("a loose task list keeps each tick beside its words", () => {
    expect(html("- [ ] trim the wick\n\n- [x] fill the oil\n\n  and light it\n")).toBe(
      '<ul><li class="md-task"><p><input type="checkbox" disabled="">trim the wick</p></li><li class="md-task"><p><input type="checkbox" disabled="">fill the oil</p><p>and light it</p></li></ul>',
    );
    expect([...root.querySelectorAll<HTMLInputElement>("input")].map((box) => box.checked)).toEqual([false, true]);
    // A task that opens with something other than words keeps its tick before it.
    expect(html("- [ ] \n\n  ```\n  x\n  ```\n\n- [ ] b\n")).toContain('<li class="md-task"><input type="checkbox" disabled=""><pre>');
    onlyWhatIsAllowed(root.querySelector<HTMLElement>(".doc.md")!);
  });

  it("a table wider than it is long is drawn row by row as it was written, not filled out", { timeout: 60_000 }, () => {
    const wide = "|" + "a|".repeat(2500) + "\n|" + "-|".repeat(2500) + "\n" + "x\n".repeat(5000);
    const from = performance.now();
    const box = draw(wide, true);
    expect(performance.now() - from).toBeLessThan(30_000);
    expect(box.querySelector("table")).toBeNull();
    expect(box.querySelectorAll("*").length).toBeLessThan(20);
    const table = draw("|" + "a|".repeat(64) + "\n|" + "-|".repeat(64) + "\n" + "x\n".repeat(5000), true);
    expect(table.querySelectorAll("th").length).toBe(64);
    // Each short row is its one cell and one more that spans the rest.
    expect(table.querySelectorAll("td").length).toBe(10_000);
    expect(table.querySelector("tbody tr")!.innerHTML).toBe('<td>x</td><td colspan="63"></td>');
    onlyWhatIsAllowed(table);
  });

  it("a very long document is drawn to its beginning, and whole when he asks", async () => {
    const part = "Lantern keeps *one* lamp lit, and `trims` it **nightly**.\n\n";
    const text = part.repeat(12_000);
    const tree = parse(text);
    const all = tree.reduce((n, one) => n + weight(one), 0);
    expect(all).toBeGreaterThan(DRAWN_AT_ONCE);
    const first = drawnAtOnce(tree);
    expect(first).toBeGreaterThan(0);
    expect(first).toBeLessThan(tree.length);
    expect(tree.slice(0, first).reduce((n, one) => n + weight(one), 0)).toBeLessThanOrEqual(DRAWN_AT_ONCE);
    const box = draw(text);
    expect(box.querySelectorAll(":scope > p:not(.md-more)").length).toBe(first);
    expect(box.querySelector(".md-more")!.textContent).toContain("This document is long, and only its beginning is drawn.");
    // A document that is not long is whole, with no such line; one whose first part alone is too long says so.
    expect(draw(part.repeat(100)).querySelector(".md-more")).toBeNull();
    expect(drawnAtOnce(parse("- a\n".repeat(DRAWN_AT_ONCE)))).toBe(0);
    expect(draw("- a\n".repeat(DRAWN_AT_ONCE)).textContent).toBe("This document is long, and none of it is drawn yet. ");

    // In the HUD the line holds the press that draws the whole of it.
    kernelOf({ "GET /api/spec/read": (call) => ({ doc: { name: call.query.get("name")!, revision: 1, bytes: text.length, changed_ms: T0 }, text }) });
    render(<Doc product="lantern" doc={{ name: "spec.md", revision: 1, bytes: text.length, changed_ms: T0 }} line={null} zone="UTC" />, root);
    await until("the document", () => root.querySelector(".docblock .doc.md .md-more") !== null);
    expect(root.querySelectorAll(".doc.md > p:not(.md-more)").length).toBe(first);
    const press = root.querySelector<HTMLButtonElement>(".md-more button")!;
    expect(press.textContent).toBe("Show the whole document");
    press.click();
    await until("the whole of it", () => root.querySelector(".md-more") === null);
    expect(root.querySelectorAll(".doc.md > p").length).toBe(12_000);
  }, 60_000); // twelve thousand paragraphs: seconds on a busy machine, and it is the drawing that is held, not the time

  it("reference links go where the document says, by the same rule as any link; their definitions are not drawn", () => {
    const box = draw(
      "See [the keeper][k], [K][], [k] and ![the lamp][pic]; [press][bad], [gone][nowhere] and [nowhere].\n\n[k]: https://lantern.example/keeper \"The keeper\"\n[pic]: <https://lantern.example/lamp.png>\n[bad]: javascript:window.struck=1\n\n```\n[code]: https://thimble.example\n```\n",
    );
    expect([...box.querySelectorAll("a")].map((a) => [a.textContent, a.getAttribute("href"), a.getAttribute("title")])).toEqual([
      ["the keeper", "https://lantern.example/keeper", "The keeper (https://lantern.example/keeper)"],
      ["K", "https://lantern.example/keeper", "The keeper (https://lantern.example/keeper)"],
      ["k", "https://lantern.example/keeper", "The keeper (https://lantern.example/keeper)"],
      ["the lamp", "https://lantern.example/lamp.png", "https://lantern.example/lamp.png"],
    ]);
    expect(texts(".md-nolink")).toEqual(["press (javascript:window.struck=1)"]);
    expect(box.querySelector("p")!.textContent).toContain("[gone][nowhere] and [nowhere].");
    expect(box.querySelectorAll("p").length).toBe(1);
    expect(box.querySelector("pre")!.textContent).toBe("[code]: https://thimble.example\n");
    onlyWhatIsAllowed(box);
    for (const each of box.querySelectorAll<HTMLElement>("span, code, p")) each.click();
    expect(struck()).toBeUndefined();
  });

  it("an outside link says where it goes, whatever its words say", () => {
    const box = draw("[https://lantern.example/real](https://evil.example/fake) [Save](https://evil.example/save) https://quill.example <keeper@lantern.example>");
    expect([...box.querySelectorAll("a")].map((a) => [a.getAttribute("href"), a.getAttribute("title")])).toEqual([
      ["https://evil.example/fake", "https://evil.example/fake"],
      ["https://evil.example/save", "https://evil.example/save"],
      ["https://quill.example", null],
      ["mailto:keeper@lantern.example", null],
    ]);
    onlyWhatIsAllowed(box);
  });
});

describe("where the HUD shows a document", () => {
  const ref = (name: string, revision = 1): DocRef => ({ name, revision, bytes: 40, changed_ms: T0 });
  const SOURCE = "# The way\n\nOne loop is *one hour* or less.\n\n<script>window.struck = true</script>\n";
  const reads = () => kernelOf({ "GET /api/spec/read": (call) => ({ doc: ref(call.query.get("name")!), text: SOURCE }) });

  it("a name ending .md is Markdown, whatever its case; any other is not", () => {
    expect(["spec.md", "way/working.md", "NOTES.MD", "a.markdown", "features/FEA-8/spec.md"].map(isMarkdown)).toEqual([true, true, true, true, true]);
    expect(["notes.txt", "md", "a.md.txt", "amd", "data.json", ""].map(isMarkdown)).toEqual([false, false, false, false, false, false]);
  });

  it("a Markdown document is drawn; his edit is of its source, and Cancel draws it again", async () => {
    reads();
    render(<Doc product="lantern" doc={ref("way/working.md")} line={null} zone="UTC" edit />, root);
    await until("the document", () => root.querySelector(".docblock .doc.md") !== null);
    expect(root.querySelector("pre.doc")).toBeNull();
    expect(texts(".doc.md h3.md-h1")).toEqual(["The way"]);
    expect(texts(".doc.md em")).toEqual(["one hour"]);
    onlyWhatIsAllowed(root.querySelector<HTMLElement>(".doc.md")!);
    [...root.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === "Edit")!.click();
    await until("his box", () => root.querySelector("textarea.doc") !== null);
    expect(root.querySelector<HTMLTextAreaElement>("textarea.doc")!.value).toBe(SOURCE);
    expect(root.querySelector(".doc.md")).toBeNull();
    [...root.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === "Cancel")!.click();
    await until("the document again", () => root.querySelector(".doc.md") !== null);
    expect(struck()).toBeUndefined();
  });

  it("a document that is not Markdown is the text it is, in a pre-wrapped block", async () => {
    reads();
    render(<Doc product="lantern" doc={ref("notes.txt")} line={null} zone="UTC" />, root);
    await until("the document", () => root.querySelector("pre.doc") !== null);
    expect(root.querySelector(".doc.md")).toBeNull();
    expect(root.querySelector("pre.doc")!.textContent).toBe(SOURCE);
    expect(root.querySelector("pre.doc")!.children.length).toBe(0);
    expect(struck()).toBeUndefined();
  });
});
