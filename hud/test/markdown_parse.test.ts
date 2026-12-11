import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { MAX_COLUMNS, MAX_DEPTH, MAX_INLINE, cellsOf, parse, safeHref, weight } from "../src/parts/markdown";
import type { Block, Inline } from "../src/parts/markdown";

// The reading of a Markdown document into a tree. No DOM here; markdown_draw.test.tsx draws the tree.

/** A tree written short: enough to compare by. */
function short(parts: Inline[]): unknown[] {
  return parts.map((part) => {
    switch (part.t) {
      case "text":
        return part.text;
      case "br":
        return { br: true };
      case "code":
        return { code: part.text };
      case "link":
        return { a: part.href, outside: part.outside, title: part.title, kids: short(part.kids) };
      case "nolink":
        return { nolink: part.target, kids: short(part.kids) };
      default:
        return { [part.t]: short(part.kids) };
    }
  });
}
const line = (text: string): unknown[] => {
  const [only, ...more] = parse(text);
  if (only === undefined || only.t !== "para" || more.length > 0) throw new Error("not one paragraph: " + JSON.stringify(parse(text)));
  return short(only.kids);
};
const kinds = (text: string): string[] => parse(text).map((block) => block.t);

/** Every word a tree holds, in order: what a reader would be able to read. */
function wordsOf(tree: Block[]): string {
  const inl = (parts: Inline[]): string => parts.map((p) => (p.t === "text" || p.t === "code" ? p.text : p.t === "br" ? "\n" : p.t === "nolink" ? inl(p.kids) + p.target : inl(p.kids))).join("");
  const blk = (b: Block): string => {
    switch (b.t) {
      case "heading":
      case "para":
        return inl(b.kids);
      case "code":
        return b.text;
      case "quote":
        return b.kids.map(blk).join("\n");
      case "list":
        return b.items.map((item) => item.kids.map(blk).join("\n")).join("\n");
      case "table":
        return [b.head, ...b.rows].map((row) => row.map(inl).join(" ")).join("\n");
      case "rule":
        return "";
    }
  };
  return tree.map(blk).join("\n");
}

function depthOf(tree: Block[]): number {
  let deepest = 0;
  for (const b of tree) {
    if (b.t === "quote") deepest = Math.max(deepest, 1 + depthOf(b.kids));
    else if (b.t === "list") for (const item of b.items) deepest = Math.max(deepest, 1 + depthOf(item.kids));
  }
  return deepest;
}

function timed<T>(bound: number, what: () => T): T {
  const from = performance.now();
  const answer = what();
  expect(performance.now() - from).toBeLessThan(bound);
  return answer;
}

describe("blocks", () => {
  it("headings, by # and by the line under them", () => {
    expect(parse("# One\n## Two ##\n###### Six\n####### seven\n#none\nUnder\n=====\nLower\n---\n")).toEqual([
      { t: "heading", level: 1, kids: [{ t: "text", text: "One" }] },
      { t: "heading", level: 2, kids: [{ t: "text", text: "Two" }] },
      { t: "heading", level: 6, kids: [{ t: "text", text: "Six" }] },
      { t: "heading", level: 1, kids: [{ t: "text", text: "####### seven\n#none\nUnder" }] },
      { t: "heading", level: 2, kids: [{ t: "text", text: "Lower" }] },
    ]);
    expect(parse("# C# is a language #\n")).toEqual([{ t: "heading", level: 1, kids: [{ t: "text", text: "C# is a language" }] }]);
    expect(parse("#\n")).toEqual([{ t: "heading", level: 1, kids: [] }]);
  });

  it("paragraphs: lines run on, two spaces or a backslash break the line, a blank line parts them", () => {
    expect(line("one\ntwo")).toEqual(["one\ntwo"]);
    expect(line("one  \ntwo")).toEqual(["one  ", { br: true }, "two"]);
    expect(line("one\\\ntwo")).toEqual(["one", { br: true }, "two"]);
    expect(kinds("one\n\ntwo\n\n\nthree")).toEqual(["para", "para", "para"]);
    expect(parse("")).toEqual([]);
    expect(parse("\n \n\t\n")).toEqual([]);
    expect(parse("a\r\nb\rc")).toEqual([{ t: "para", kids: [{ t: "text", text: "a\nb\nc" }] }]);
  });

  it("fenced code keeps its text as it is, and its language", () => {
    expect(parse("```rust\nfn main() {}\n  <b>*x*</b>\n```\nafter")).toEqual([
      { t: "code", lang: "rust", text: "fn main() {}\n  <b>*x*</b>\n" },
      { t: "para", kids: [{ t: "text", text: "after" }] },
    ]);
    expect(parse("~~~\n```\n~~~")).toEqual([{ t: "code", lang: null, text: "```\n" }]);
    expect(parse("````\n```\n````")).toEqual([{ t: "code", lang: null, text: "```\n" }]);
    expect(parse("```\n```")).toEqual([{ t: "code", lang: null, text: "" }]);
  });

  it("a fence left open runs to the end; one opened with ``` is not closed by ~~~", () => {
    expect(parse("```\none\n\n# two\n")).toEqual([{ t: "code", lang: null, text: "one\n\n# two\n\n" }]);
    expect(parse("```\none\n~~~\ntwo")).toEqual([{ t: "code", lang: null, text: "one\n~~~\ntwo\n" }]);
    expect(parse("````\none\n```\ntwo")).toEqual([{ t: "code", lang: null, text: "one\n```\ntwo\n" }]);
  });

  it("indented code, which does not break a paragraph", () => {
    expect(parse("    a = 1\n\n    b = 2\n\nc")).toEqual([
      { t: "code", lang: null, text: "a = 1\n\nb = 2\n" },
      { t: "para", kids: [{ t: "text", text: "c" }] },
    ]);
    expect(parse("\tx")).toEqual([{ t: "code", lang: null, text: "x\n" }]);
    expect(line("words\n    more")).toEqual(["words\nmore"]);
  });

  it("block quotes, nested, with a line left unmarked still theirs", () => {
    expect(parse("> one\ntwo\n> > three\n\nfour")).toEqual([
      { t: "quote", kids: [{ t: "para", kids: [{ t: "text", text: "one\ntwo" }] }, { t: "quote", kids: [{ t: "para", kids: [{ t: "text", text: "three" }] }] }] },
      { t: "para", kids: [{ t: "text", text: "four" }] },
    ]);
    expect(kinds("> ```\n> code\n> ```\nout")).toEqual(["quote", "para"]);
    expect(kinds("> a\n# b")).toEqual(["quote", "heading"]);
  });

  it("lists: bullets, numbers with their start, nested by indent, tight and loose", () => {
    const tree = parse("- one\n- two\n  - inner\n    1. deep\n- three\n");
    expect(tree).toHaveLength(1);
    const list = tree[0]!;
    if (list.t !== "list") throw new Error("not a list");
    expect([list.ordered, list.start, list.loose, list.items.length]).toEqual([false, null, false, 3]);
    const inner = list.items[1]!.kids[1]!;
    if (inner.t !== "list") throw new Error("not nested");
    expect(inner.items[0]!.kids.map((b) => b.t)).toEqual(["para", "list"]);
    const deep = inner.items[0]!.kids[1]!;
    expect(deep.t === "list" && deep.ordered && deep.start).toBe(1);

    const numbered = parse("3. c\n4. d\n\n7) other\n");
    expect(numbered.map((b) => (b.t === "list" ? [b.ordered, b.start, b.items.length] : b.t))).toEqual([
      [true, 3, 2],
      [true, 7, 1],
    ]);
    const loose = parse("- a\n\n- b\n");
    expect(loose[0]!.t === "list" && loose[0]!.loose).toBe(true);
    // A bullet list two spaces in under a numbered item is nested in it, as agents write it.
    const under = parse("1. first\n  - a\n  - b\n2. second\n");
    expect(under).toHaveLength(1);
    expect(under[0]!.t === "list" && under[0]!.items.map((item) => item.kids.map((b) => b.t))).toEqual([["para", "list"], ["para"]]);
    // Another paragraph and a fence inside an item.
    const more = parse("- a\n\n  b\n\n  ```\n  c\n  ```\nd");
    expect(more.map((b) => b.t)).toEqual(["list", "para"]);
    expect(more[0]!.t === "list" && more[0]!.items[0]!.kids.map((b) => b.t)).toEqual(["para", "para", "code"]);
    expect(kinds("* a\n- b\n+ c")).toEqual(["list", "list", "list"]);
    expect(kinds("words\n- item")).toEqual(["para", "list"]);
    expect(kinds("words\n2. not a list")).toEqual(["para"]);
    expect(kinds("-not\n1.not\n1986\\. A year.")).toEqual(["para"]);
  });

  it("task items", () => {
    const tree = parse("- [ ] to do\n- [x] done\n- [X] also\n- plain\n- [y] not one\n- [ ]\n");
    expect(tree[0]!.t === "list" && tree[0]!.items.map((item) => item.task)).toEqual([false, true, true, null, null, false]);
    expect(wordsOf(tree)).toBe("to do\ndone\nalso\nplain\n[y] not one\n");
  });

  it("rules", () => {
    expect(kinds("---\n***\n___\n - - -\n*****\n")).toEqual(["rule", "rule", "rule", "rule", "rule"]);
    expect(kinds("--\n**\n__")).toEqual(["para"]);
    expect(kinds("a\n\n---\nb")).toEqual(["para", "rule", "para"]);
    expect(kinds("a\n***\nb")).toEqual(["para", "rule", "para"]);
  });

  it("tables: the second row is required, alignment is read, a short row is kept short and a long one is cut", () => {
    const tree = parse("| Name | Cost | When |\n|:--|--:|:-:|\n| Lantern | $4 |\n| Thimble | $9 | now | extra |\nQuill | $1 | then\n\nafter");
    expect(tree.map((b) => b.t)).toEqual(["table", "para"]);
    const table = tree[0]!;
    if (table.t !== "table") throw new Error("not a table");
    expect(table.align).toEqual(["left", "right", "center"]);
    expect(table.head.map(short)).toEqual([["Name"], ["Cost"], ["When"]]);
    expect(table.rows.map((row) => row.map(short))).toEqual([
      [["Lantern"], ["$4"]],
      [["Thimble"], ["$9"], ["now"]],
      [["Quill"], ["$1"], ["then"]],
    ]);
    // No outer bars at all.
    expect(kinds("a | b\n--|--\n1 | 2")).toEqual(["table"]);
    // A table straight under a paragraph.
    expect(kinds("The figures:\n| a | b |\n|---|---|\n| 1 | 2 |")).toEqual(["para", "table"]);
  });

  it("a second row of the wrong count makes no table, and \\| is a bar inside a cell", () => {
    expect(kinds("| a | b |\n|---|\n| 1 | 2 |")).toEqual(["para"]);
    expect(kinds("| a | b |\n| 1 | 2 |")).toEqual(["para"]);
    expect(kinds("| a | b |\n|---|---x|")).toEqual(["para"]);
    expect(cellsOf("| a \\| b | `c` |")).toEqual(["a | b", "`c`"]);
    const tree = parse("| x \\| y | z |\n|---|---|\n| 1 \\| 2 | 3 |");
    expect(tree[0]!.t === "table" && [tree[0]!.head.map(short), tree[0]!.rows[0]!.map(short)]).toEqual([
      [["x | y"], ["z"]],
      [["1 | 2"], ["3"]],
    ]);
  });

  it("HTML written as a block is a paragraph of its own text", () => {
    expect(parse("<div onclick=\"x()\">\n<script>alert(1)</script>\n</div>")).toEqual([{ t: "para", kids: [{ t: "text", text: '<div onclick="x()">\n<script>alert(1)</script>\n</div>' }] }]);
    expect(parse("<!-- a comment -->")).toEqual([{ t: "para", kids: [{ t: "text", text: "<!-- a comment -->" }] }]);
  });
});

describe("inline", () => {
  it("emphasis, strong, both, strike-through", () => {
    expect(line("*a* _b_ **c** __d__ ***e*** ~~f~~")).toEqual([{ em: ["a"] }, " ", { em: ["b"] }, " ", { strong: ["c"] }, " ", { strong: ["d"] }, " ", { em: [{ strong: ["e"] }] }, " ", { del: ["f"] }]);
    expect(line("**bold with *em* inside**")).toEqual([{ strong: ["bold with ", { em: ["em"] }, " inside"] }]);
    expect(line("across\n*two\nlines*")).toEqual(["across\n", { em: ["two\nlines"] }]);
  });

  it("marks that are not emphasis stay as they are", () => {
    expect(line("2 * 3 * 4")).toEqual(["2 * 3 * 4"]);
    expect(line("snake_case_name and file_name.md")).toEqual(["snake_case_name and file_name.md"]);
    expect(line("*open")).toEqual(["*", "open"]);
    expect(line("a ~ b ~~~ c")).toEqual(["a ~ b ~~~ c"]);
    expect(line("\\*not\\* \\_em\\_ \\# \\[x\\] \\\\ \\a")).toEqual(["*not* _em_ # [x] \\ \\a"]);
    expect(line("*a _b* c_")).toEqual([{ em: ["a ", "_", "b"] }, " c_"]);
  });

  it("code spans keep what is in them", () => {
    expect(line("`a*b*` and ``c`d`` and ` `` ` and `<b>`")).toEqual([{ code: "a*b*" }, " and ", { code: "c`d" }, " and ", { code: "``" }, " and ", { code: "<b>" }]);
    expect(line("`open")).toEqual(["`open"]);
    expect(line("``a` b")).toEqual(["``a` b"]);
  });

  it("links: with a title, in angle brackets, bare, and with brackets in their words", () => {
    expect(line('[Lantern](https://lantern.example/a "The title")')).toEqual([{ a: "https://lantern.example/a", outside: true, title: "The title", kids: ["Lantern"] }]);
    expect(line("[*in* `it`](/p/lantern/configure)")).toEqual([{ a: "/p/lantern/configure", outside: false, title: null, kids: [{ em: ["in"] }, " ", { code: "it" }] }]);
    expect(line("<https://lantern.example/x> and <mailto:keeper@lantern.example>")).toEqual([
      { a: "https://lantern.example/x", outside: true, title: null, kids: ["https://lantern.example/x"] },
      " and ",
      { a: "mailto:keeper@lantern.example", outside: false, title: null, kids: ["mailto:keeper@lantern.example"] },
    ]);
    expect(line("See https://lantern.example/a_(b)?c=1, then (http://thimble.example/x).")).toEqual([
      "See ",
      { a: "https://lantern.example/a_(b)?c=1", outside: true, title: null, kids: ["https://lantern.example/a_(b)?c=1"] },
      ", then (",
      { a: "http://thimble.example/x", outside: true, title: null, kids: ["http://thimble.example/x"] },
      ").",
    ]);
    expect(line("[a [b] c](https://lantern.example)")).toEqual([{ a: "https://lantern.example", outside: true, title: null, kids: ["a [b] c"] }]);
    expect(line("[x](<https://lantern.example/a b>)")).toEqual([{ a: "https://lantern.example/a%20b", outside: true, title: null, kids: ["x"] }]);
    expect(line("[x](https://lantern.example/a\\)b)")).toEqual([{ a: "https://lantern.example/a)b", outside: true, title: null, kids: ["x"] }]);
    expect(line("[not a link] and [nor this] (x) and xhttp://no")).toEqual(["[not a link] and [nor this] (x) and xhttp://no"]);
  });

  it("no link inside a link, and an image is a link named by its words", () => {
    expect(line("![The lamp](https://lantern.example/lamp.png)")).toEqual([{ a: "https://lantern.example/lamp.png", outside: true, title: null, kids: ["The lamp"] }]);
    expect(line("![](https://lantern.example/lamp.png)")).toEqual([{ a: "https://lantern.example/lamp.png", outside: true, title: null, kids: ["https://lantern.example/lamp.png"] }]);
    expect(line("![a drawing](drawings/one.png)")).toEqual([{ nolink: "drawings/one.png", kids: ["a drawing"] }]);
    expect(line("[![badge](https://thimble.example/b.svg)](https://lantern.example)")).toEqual([{ a: "https://lantern.example", outside: true, title: null, kids: ["badge"] }]);
    expect(line("[a [b](https://thimble.example) https://quill.example](https://lantern.example)")).toEqual([{ a: "https://lantern.example", outside: true, title: null, kids: ["a [b](https://thimble.example) https://quill.example"] }]);
  });

  it("entities become the characters they name, as text", () => {
    expect(line("&amp; &lt;script&gt; &quot;q&quot; &#39; &#x3C;b&#x3e; &nbsp;| &copy; &mdash;&hellip;&rarr; &nosuch; &constructor; &#0; &#xD800; & &;")).toEqual(['& <script> "q" \' <b>  | © —…→ &nosuch; &constructor; � � & &;']);
  });

  it("raw HTML inline is text", () => {
    expect(line('a <b>bold</b> <img src=x onerror="alert(1)"> <a href="javascript:alert(1)" onclick="x()">k</a>')).toEqual(['a <b>bold</b> <img src=x onerror="alert(1)"> <a href="javascript:alert(1)" onclick="x()">k</a>']);
  });
});

describe("where a link may go", () => {
  it("http, https, mailto and an address inside the HUD", () => {
    expect(safeHref("https://lantern.example/a?b=1#c")).toEqual({ href: "https://lantern.example/a?b=1#c", outside: true });
    expect(safeHref("HTTP://lantern.example")).toEqual({ href: "HTTP://lantern.example", outside: true });
    expect(safeHref("mailto:keeper@lantern.example")).toEqual({ href: "mailto:keeper@lantern.example", outside: false });
    expect(safeHref("/p/lantern/configure")).toEqual({ href: "/p/lantern/configure", outside: false });
    expect(safeHref("/")).toEqual({ href: "/", outside: false });
    expect(safeHref(" /p/lantern\n")).toEqual({ href: "/p/lantern", outside: false });
  });

  it("and nowhere else", () => {
    const refused = [
      "javascript:alert(1)",
      "JaVaScRiPt:alert(1)",
      "java\tscript:alert(1)",
      "java\nscript:alert(1)",
      " javascript:alert(1)",
      "\u0001javascript:alert(1)",
      "javascript&colon;alert(1)",
      "&#106;avascript:alert(1)",
      "data:text/html,<script>alert(1)</script>",
      "DATA:text/html;base64,PHNjcmlwdD4=",
      "vbscript:msgbox(1)",
      "file:///etc/passwd",
      "blob:https://lantern.example/1",
      "//evil.example",
      "/\\evil.example",
      "/\t/evil.example",
      "\\\\evil.example",
      "https:evil.example",
      "https:/evil.example",
      "https:\\\\evil.example",
      "http:///evil.example",
      "mailto:/x",
      "ftp://lantern.example",
      "notes.md",
      "./notes.md",
      "../notes.md",
      "#part",
      "?v=1",
      "",
      "   ",
      "https://lantern.example/" + "a".repeat(2100),
    ];
    for (const target of refused) expect(safeHref(target), JSON.stringify(target)).toBeNull();
  });

  it("a refused target makes no link: the words, and the target as text", () => {
    expect(line("[press](javascript:alert(1))")).toEqual([{ nolink: "javascript:alert(1)", kids: ["press"] }]);
    expect(line("[press](<java script:alert(1)>)")).toEqual([{ nolink: "java script:alert(1)", kids: ["press"] }]);
    expect(line("[press](&#106;avascript:alert(1))")).toEqual([{ nolink: "javascript:alert(1)", kids: ["press"] }]);
    expect(line("[the notes](notes.md) [part](#part) [x](//evil.example) [y](/\\evil.example)")).toEqual([
      { nolink: "notes.md", kids: ["the notes"] },
      " ",
      { nolink: "#part", kids: ["part"] },
      " ",
      { nolink: "//evil.example", kids: ["x"] },
      " ",
      { nolink: "/\\evil.example", kids: ["y"] },
    ]);
    expect(line("<javascript:alert(1)> <data:text/html,x>")).toEqual(["<javascript:alert(1)> <data:text/html,x>"]);
    expect(line("[a](b](c)")).toEqual(["[a](b](c)"]);
    expect(line("[a](b](c))")).toEqual([{ nolink: "b](c)", kids: ["a"] }]);
    expect(line("[]() [a]()")).toEqual(["[]() ", { nolink: "", kids: ["a"] }]);
  });
});

describe("what is made to hurt it", () => {
  const SECOND = 1000;

  it("5,000 brackets deep", () => {
    const text = "[".repeat(5000) + "x" + "]".repeat(5000);
    const tree = timed(SECOND, () => parse(text));
    expect(wordsOf(tree)).toBe(text);
    const linked = "[".repeat(5000) + "x" + "](u)".repeat(5000);
    expect(wordsOf(timed(SECOND, () => parse(linked))).length).toBeGreaterThanOrEqual(5001);
    const opened = "[a](".repeat(50_000);
    expect(wordsOf(timed(SECOND, () => parse(opened)))).toBe(opened);
    const escaped = "[a](\\(".repeat(50_000);
    expect(wordsOf(timed(SECOND, () => parse(escaped))).length).toBeGreaterThan(200_000);
  });

  it("10,000 marks that never close, and emphasis nested past its bound", () => {
    for (const mark of ["*", "_", "~", "**", "~~", "*_~"]) {
      const text = (mark + "a ").repeat(10_000);
      // Some of these marks do pair up, as emphasis; every other character is still there.
      expect(wordsOf(timed(SECOND, () => parse(text))).replace(/[*_~]/g, "")).toBe(text.trimEnd().replace(/[*_~]/g, ""));
      const tight = mark.repeat(10_000);
      const drawn = wordsOf(timed(SECOND, () => parse("a" + tight + "b")));
      if (mark.length === 3) expect(drawn.replace(/[*_~]/g, "")).toBe("ab");
      else expect(drawn).toBe("a" + tight + "b");
    }
    const mixed = "*a _b ".repeat(5000) + "c* d_ ".repeat(5000);
    expect(wordsOf(timed(SECOND, () => parse(mixed))).replace(/[*_]/g, "")).toBe(mixed.trimEnd().replace(/[*_]/g, ""));
    const nested = "*a ".repeat(20_000) + "b" + " a*".repeat(20_000);
    const tree = timed(SECOND, () => parse(nested));
    expect(wordsOf(tree).replace(/\*/g, "")).toBe(nested.replace(/\*/g, ""));
    const deepest = (parts: Inline[]): number => Math.max(0, ...parts.map((p) => (p.t === "em" || p.t === "strong" || p.t === "del" ? 1 + deepest(p.kids) : 0)));
    expect(tree[0]!.t === "para" && deepest(tree[0]!.kids)).toBe(MAX_INLINE);
  });

  it("2,000 quotes deep and a list 300 deep stop at the bound, and no word is lost", () => {
    const quotes = timed(SECOND, () => parse("> ".repeat(2000) + "the innermost word"));
    expect(depthOf(quotes)).toBe(MAX_DEPTH);
    expect(wordsOf(quotes)).toBe("> ".repeat(2000 - MAX_DEPTH) + "the innermost word");
    const tight = timed(SECOND, () => parse(">".repeat(2000) + "x"));
    expect(wordsOf(tight)).toBe(">".repeat(2000 - MAX_DEPTH) + "x");

    const rows = Array.from({ length: 300 }, (_, n) => "  ".repeat(n) + "- item " + n);
    const list = timed(SECOND, () => parse(rows.join("\n")));
    expect(depthOf(list)).toBe(MAX_DEPTH);
    const words = wordsOf(list);
    for (let n = 0; n < 300; n++) expect(words).toContain("item " + n);
  });

  it("one line of a megabyte with no space, and 100,000 backticks", () => {
    for (const ch of ["a", "<", "[", "]", "(", "*", "_", "&", "!", "\\", "|", "h", "#", ">", "-", "="]) {
      const text = "x" + ch.repeat(1 << 20) + "x";
      const tree = timed(2 * SECOND, () => parse(text));
      expect(wordsOf(tree).length, ch).toBeGreaterThanOrEqual(ch === "\\" ? (1 << 19) + 2 : (1 << 20) + 2);
    }
    const url = "https://lantern.example/" + "a".repeat(1 << 20);
    expect(wordsOf(timed(2 * SECOND, () => parse(url)))).toBe(url);
    const ticks = "`".repeat(100_000);
    expect(wordsOf(timed(SECOND, () => parse("x" + ticks + "x")))).toBe("x" + ticks + "x");
    // At the start of a line they open a fence, which nothing closes: a block of code, empty.
    expect(timed(SECOND, () => parse(ticks + "x"))).toEqual([{ t: "code", lang: "x", text: "" }]);
    const runs = Array.from({ length: 2000 }, (_, n) => "`".repeat(n + 1) + "a").join(" ");
    expect(wordsOf(timed(SECOND, () => parse(runs)))).toBe(runs);
    const spaced = "# " + " ".repeat(500_000) + "x" + " #".repeat(100_000);
    expect(wordsOf(timed(SECOND, () => parse(spaced))).startsWith("x")).toBe(true);
    const bars = "|".repeat(100_000) + "\n" + "|-".repeat(50_000) + "\n" + "|a".repeat(100_000);
    timed(2 * SECOND, () => parse(bars));
  });

  it("a document of half a megabyte", () => {
    const part = "## The lamp\n\nLantern keeps *one* lamp lit for [the keeper](https://lantern.example/keeper), and `trims` it **nightly**.\n\n- a wick\n- some oil\n  - and a match\n\n| what | how many |\n|---|--:|\n| wicks | 3 |\n\n> Thimble said so.\n\n```\nlight()\n```\n\n";
    const text = part.repeat(Math.ceil(500_000 / part.length));
    expect(text.length).toBeGreaterThanOrEqual(500_000);
    const tree = timed(2 * SECOND, () => parse(text));
    expect(tree.length).toBe(6 * Math.ceil(500_000 / part.length));
    const words = wordsOf(tree);
    expect(words.split("Lantern keeps").length - 1).toBe(Math.ceil(500_000 / part.length));
  });
});

describe("what the checks of item 246 found", () => {
  const SECOND = 1000;
  const timed = <T>(within: number, work: () => T): T => {
    const from = performance.now();
    const made = work();
    expect(performance.now() - from).toBeLessThan(within);
    return made;
  };
  /** How many parts a tree holds: the work of drawing it. */
  const sizeOf = (tree: Block[]): number => tree.reduce((n, one) => n + weight(one), 0);

  it("a table's tree is no larger than its lines: 2,500 columns over 5,000 short rows", () => {
    for (const columns of [2500, 5000, MAX_COLUMNS + 1]) {
      const text = "|" + "a|".repeat(columns) + "\n|" + "-|".repeat(columns) + "\n" + "x\n".repeat(5000);
      const tree = timed(SECOND, () => parse(text));
      // Wider than a table may be: its lines are the text they are.
      expect(tree.some((one) => one.t === "table"), String(columns)).toBe(false);
      expect(sizeOf(tree)).toBeLessThan(text.length);
      expect(wordsOf(tree).replace(/\s/g, "")).toBe(text.replace(/\s/g, ""));
    }
    // At the widest a table may be, a short row is kept short.
    const text = "|" + "a|".repeat(MAX_COLUMNS) + "\n|" + "-|".repeat(MAX_COLUMNS) + "\n" + "x\n".repeat(50_000);
    const tree = timed(SECOND, () => parse(text));
    const table = tree[0]!;
    if (table.t !== "table") throw new Error("not a table");
    expect([table.head.length, table.rows.length, table.rows.every((row) => row.length === 1)]).toEqual([MAX_COLUMNS, 50_000, true]);
    expect(sizeOf(tree)).toBeLessThan(2 * text.length);
  });

  it("a chain of bare addresses with no space between them is read once", () => {
    const chain = "http://a" + "/http://a".repeat(25_000);
    expect(chain.length).toBeGreaterThan(200_000);
    expect(wordsOf(timed(SECOND, () => parse(chain)))).toBe(chain);
    const commas = Array.from({ length: 1000 }, () => "https://lantern.example/" + "a".repeat(1990)).join(",");
    expect(wordsOf(timed(SECOND, () => parse(commas)))).toBe(commas);
    const angled = "<http://a".repeat(50_000);
    expect(wordsOf(timed(SECOND, () => parse(angled)))).toBe(angled);
    // An address longer than a target may be is text, all of it, and what follows it is read as ever.
    const long = "https://lantern.example/" + "a".repeat(3000);
    expect(line(long + " then https://thimble.example")).toEqual([long + " then ", { a: "https://thimble.example", outside: true, title: null, kids: ["https://thimble.example"] }]);
  });

  it("reference links: full, collapsed and by name alone; the first definition stands; a refused target is refused", () => {
    const defs = "\n\n[Keeper  Page]: https://lantern.example/keeper 'The keeper'\n[keeper page]: https://evil.example\n[side]: //evil.example\n[inside]: </p/lantern/configure> (Budget and dates)\n";
    const first = (text: string) => short((parse(text + defs)[0] as { kids: Inline[] }).kids);
    const keeper = (kids: unknown[]) => ({ a: "https://lantern.example/keeper", outside: true, title: "The keeper", kids });
    expect(first("[the *keeper*][keeper page]")).toEqual([keeper(["the ", { em: ["keeper"] }])]);
    expect(first("[Keeper Page][] and [keeper\npage].")).toEqual([keeper(["Keeper Page"]), " and ", keeper(["keeper\npage"]), "."]);
    expect(first("[x][side] [y][inside] [z][none] [none] [x][side](")).toEqual([
      { nolink: "//evil.example", kids: ["x"] },
      " ",
      { a: "/p/lantern/configure", outside: false, title: "Budget and dates", kids: ["y"] },
      " [z][none] [none] ",
      { nolink: "//evil.example", kids: ["x"] },
      "(",
    ]);
    expect(parse("words" + defs).length).toBe(1);
    // A line like a definition inside a paragraph, a fence or an indented block is the text it is.
    expect(kinds("a paragraph\n[k]: https://lantern.example\n")).toEqual(["para"]);
    expect(wordsOf(parse("a paragraph\n[k]: https://lantern.example\n"))).toContain("[k]: ");
    expect(parse("```\n[k]: https://lantern.example\n```\n\n[k]")).toEqual([{ t: "code", lang: null, text: "[k]: https://lantern.example\n" }, { t: "para", kids: [{ t: "text", text: "[k]" }] }]);
    // Many names, many uses, and uses of names that are not there: in time.
    const many = Array.from({ length: 20_000 }, (_, n) => "[n" + n + "] [m" + n + "][n" + n + "] [" + "x".repeat(300) + "]").join(" ") + "\n\n" + Array.from({ length: 20_000 }, (_, n) => "[n" + n + "]: https://lantern.example/" + n).join("\n");
    const tree = timed(2 * SECOND, () => parse(many));
    expect(tree.length).toBe(1);
    const nested = "[".repeat(5000) + "x" + "]".repeat(5000) + "\n\n[x]: https://lantern.example";
    // The innermost pair is the link; every other bracket is text.
    expect(wordsOf(timed(SECOND, () => parse(nested))).length).toBe(9999);
  });

  it("entities in a target are read before it is judged; a title may be in brackets; a mail address in angle brackets is a link", () => {
    expect(line("[a](https://lantern.example/?a=1&amp;b=2 (The lamp &mdash; lit))")).toEqual([{ a: "https://lantern.example/?a=1&b=2", outside: true, title: "The lamp \u2014 lit", kids: ["a"] }]);
    expect(line("[a](&#x6A;avascript&#58;alert(1)) [b](&#47;&#47;evil.example) [c](/&#92;evil.example)")).toEqual([
      { nolink: "javascript:alert(1)", kids: ["a"] },
      " ",
      { nolink: "//evil.example", kids: ["b"] },
      " ",
      { nolink: "/\\evil.example", kids: ["c"] },
    ]);
    expect(line("<keeper@lantern.example> <not an address> <a@b>")).toEqual([{ a: "mailto:keeper@lantern.example", outside: false, title: null, kids: ["keeper@lantern.example"] }, " <not an address> ", { a: "mailto:a@b", outside: false, title: null, kids: ["a@b"] }]);
    expect(safeHref(" https://lantern.example/a b\tc\u0001d ")).toEqual({ href: "https://lantern.example/a%20bc%01d", outside: true });
    expect(safeHref("/ /evil.example")).toEqual({ href: "/%20/evil.example", outside: false });
    expect(safeHref("/\n/evil.example")).toBeNull();
    expect(safeHref("java script:alert(1)")).toBeNull();
  });
});

describe("how it is built", () => {
  it("neither file gives the page HTML", () => {
    for (const file of ["markdown.ts", "Markdown.tsx"]) {
      const source = readFileSync(new URL("../src/parts/" + file, import.meta.url), "utf8");
      // Looked for in the code, not in the comments that say it is not there.
      const code = source.replace(/\/\*[\s\S]*?\*\/|\/\/.*$/gm, "");
      expect(code, file).not.toMatch(/innerHTML|outerHTML|dangerouslySetInnerHTML|insertAdjacentHTML|document\.write|DOMParser|createContextualFragment|\beval\b|new Function/);
      expect(code, file).not.toMatch(/\bstyle=|\bon[A-Z][a-zA-Z]*=|\bid=|\bsrc=/);
    }
  });
});
