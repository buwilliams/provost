// A Markdown document read into a tree, and nothing else: no DOM, no HTML. Markdown.tsx draws the tree as elements.
//
// A document is written by an agent and is not trusted. So: raw HTML in it is text like any other; a link is kept
// only where its target is http, https, mailto or an address inside the HUD (see safeHref); an image is a link named
// by its words, never a picture fetched. What is not understood stays in the tree as the text it was.
//
// It is read by line and by character. No pattern runs over the whole document, every look ahead is bounded (an
// address is matched to MAX_TARGET characters and what is refused is passed whole, not a character at a time),
// nesting is bounded (MAX_DEPTH, MAX_INLINE), and a table is bounded (MAX_COLUMNS, and a short row is not filled
// out): past a bound the text is kept as text. So the tree is never larger than the document by more than a small
// constant. The grammar is the common part of CommonMark and GitHub's tables, task lists and strike-through, with
// reference links ("[a][b]", "[a]") where the document defines them.

export type Align = "left" | "center" | "right" | null;

export type Inline =
  | { t: "text"; text: string }
  | { t: "code"; text: string }
  | { t: "br" }
  | { t: "em" | "strong" | "del"; kids: Inline[]; d: number }
  /** A link whose target passed safeHref. `outside` is a page that is not the HUD's own. */
  | { t: "link"; href: string; outside: boolean; title: string | null; kids: Inline[] }
  /** A link whose target was refused: its words, and the target as text. */
  | { t: "nolink"; target: string; kids: Inline[] };

export interface Item {
  /** A task item's tick; null where the item is not a task. */
  task: boolean | null;
  kids: Block[];
}

export type Block =
  | { t: "heading"; level: number; kids: Inline[] }
  | { t: "para"; kids: Inline[] }
  | { t: "code"; lang: string | null; text: string }
  | { t: "quote"; kids: Block[] }
  | { t: "list"; ordered: boolean; start: number | null; loose: boolean; items: Item[] }
  /** A row may hold fewer cells than the head: the drawing fills the row out, the tree does not. */
  | { t: "table"; align: Align[]; head: Inline[][]; rows: Inline[][][] }
  | { t: "rule" };

/** How deep quotes and lists may nest; deeper, the lines are a paragraph of their own text. */
export const MAX_DEPTH = 12;
/** How deep emphasis may nest; deeper, the marks are text. */
export const MAX_INLINE = 8;
/** The longest link target looked for. */
const MAX_TARGET = 2000;
const MAX_TITLE = 1000;
/** The most columns a table may have; wider, its lines are the text they are. */
export const MAX_COLUMNS = 64;
/** The longest name a reference link's definition may have, and the longest line one is looked for in. */
const MAX_LABEL = 200;
const MAX_DEFINITION = MAX_LABEL + MAX_TARGET + MAX_TITLE + 100;

/** Where a reference link goes: "[name]: target "title"" somewhere in the document. */
interface Definition {
  target: string;
  title: string | null;
}

interface Ctx {
  /** Characters that may still be spent on links that turn out not to be links; at zero no more are looked for. */
  budget: number;
  /** The document's reference definitions, by name as nameOf gives it. */
  refs: Map<string, Definition>;
}

export function parse(text: string): Block[] {
  const lines = text.split(/\r\n?|\n/).map(detab);
  const refs = definitions(lines);
  return blocks(lines, 0, { budget: text.length * 4 + 100_000, refs });
}

/** How much there is to draw of some inline parts: one for each part, whatever it holds. */
function weightOf(parts: Inline[]): number {
  let n = parts.length;
  for (const part of parts) if (part.t === "em" || part.t === "strong" || part.t === "del" || part.t === "link" || part.t === "nolink") n += weightOf(part.kids);
  return n;
}

/** How much there is to draw of a block: about the number of elements and texts it becomes on the page. */
export function weight(block: Block): number {
  switch (block.t) {
    case "heading":
    case "para":
      return 1 + weightOf(block.kids);
    case "code":
      return 2;
    case "rule":
      return 1;
    case "quote":
      return block.kids.reduce((n, kid) => n + weight(kid), 1);
    case "list":
      return block.items.reduce((n, item) => item.kids.reduce((m, kid) => m + weight(kid), n + 1), 1);
    case "table":
      return block.rows.reduce((n, row) => row.reduce((m, cell) => m + 1 + weightOf(cell), n + 1), block.head.reduce((n, cell) => n + 1 + weightOf(cell), 4));
  }
}

// ---------------------------------------------------------------------------------------------------------------
// Targets
// ---------------------------------------------------------------------------------------------------------------

/**
 * The address a link may go to, or null. What a browser drops from an address (U+0000 to U+0020 at its ends, a
 * tab or a line end anywhere) is dropped first, so "java\tscript:" is judged as the browser would read it.
 * Kept: http:// and https:// (another page), mailto:, and a path inside the HUD ("/" not followed by "/" or "\").
 * Everything else (javascript:, data:, vbscript:, file:, "//host", a relative path, "#part") is refused.
 */
export function safeHref(target: string): { href: string; outside: boolean } | null {
  if (target.length > MAX_TARGET * 3) return null;
  // As a browser reads an address: white space and control characters at its ends are dropped, a tab or a line
  // end anywhere in it is dropped, and any other of them inside it is written as its escape ("a b" is "a%20b").
  let from = 0;
  let to = target.length;
  while (from < to && target.charCodeAt(from) <= 0x20) from++;
  while (to > from && target.charCodeAt(to - 1) <= 0x20) to--;
  let href = "";
  for (let i = from; i < to; i++) {
    const code = target.charCodeAt(i);
    if (code > 0x20) href += target[i];
    else if (code !== 0x09 && code !== 0x0a && code !== 0x0d) href += "%" + (code < 16 ? "0" : "") + code.toString(16).toUpperCase();
  }
  if (href.length === 0 || href.length > MAX_TARGET) return null;
  if (/^https?:\/\/[^/\\]/i.test(href)) return { href, outside: true };
  if (/^mailto:[^/\\]/i.test(href)) return { href, outside: false };
  if (href[0] === "/" && href[1] !== "/" && href[1] !== "\\") return { href, outside: false };
  return null;
}

// ---------------------------------------------------------------------------------------------------------------
// Lines
// ---------------------------------------------------------------------------------------------------------------

/** Tabs in a line's leading white space become spaces, to stops of four. */
function detab(line: string): string {
  let i = 0;
  let col = 0;
  for (; i < line.length; i++) {
    const c = line[i];
    if (c === " ") col++;
    else if (c === "\t") col += 4 - (col % 4);
    else break;
  }
  return i === col ? line : " ".repeat(col) + line.slice(i);
}

function indentOf(line: string): number {
  let i = 0;
  while (i < line.length && line[i] === " ") i++;
  return i;
}

function blank(line: string): boolean {
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (c !== " " && c !== "\t") return false;
  }
  return true;
}

function allOf(text: string, ch: string): boolean {
  if (text.length === 0) return false;
  for (let i = 0; i < text.length; i++) if (text[i] !== ch) return false;
  return true;
}

const FENCE = /^( {0,3})(`{3,}|~{3,})/;
const ATX = /^ {0,3}(#{1,6})(?=[ \t]|$)/;
const ITEM = /^( {0,3})([-*+]|[0-9]{1,9}[.)])([ \t]+|$)/;
const QUOTE = /^ {0,3}>/;
const TASK = /^\[([ xX])\](?:[ \t]+|$)/;

interface Fence {
  ch: string;
  count: number;
  indent: number;
  info: string;
}

function fenceOf(line: string): Fence | null {
  const m = FENCE.exec(line);
  if (m === null) return null;
  const ch = m[2]![0]!;
  const info = line.slice(m[0].length).trim();
  if (ch === "`" && info.includes("`")) return null;
  return { ch, count: m[2]!.length, indent: m[1]!.length, info };
}

function closes(line: string, fence: Fence): boolean {
  if (indentOf(line) > 3) return false;
  const t = line.trim();
  return t.length >= fence.count && allOf(t, fence.ch);
}

function isRule(line: string): boolean {
  const at = indentOf(line);
  if (at > 3) return false;
  const ch = line[at];
  if (ch !== "*" && ch !== "-" && ch !== "_") return false;
  let count = 0;
  for (let i = at; i < line.length; i++) {
    const c = line[i];
    if (c === ch) count++;
    else if (c !== " " && c !== "\t") return false;
  }
  return count >= 3;
}

const DEFINITION = /^ {0,3}\[([^[\]]{1,200})\]:[ \t]*(?:<([^<>\s]*)>|([^\s<]\S*))(?:[ \t]+(?:"([^"]*)"|'([^']*)'|\(([^()]*)\)))?[ \t]*$/;

/** A reference's name as it is looked up: case and the white space inside it do not tell two names apart. */
function nameOf(label: string): string {
  return label.trim().replace(/\s+/g, " ").toLowerCase();
}

/**
 * The document's reference definitions, taken out of its lines: each such line, standing at the left margin after a
 * blank line, a heading, a rule or another definition, and outside a fence, is noted and emptied. The first of a
 * name stands.
 */
function definitions(lines: string[]): Map<string, Definition> {
  const refs = new Map<string, Definition>();
  let open: Fence | null = null;
  let free = true;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    if (open !== null) {
      if (closes(line, open)) open = null;
      continue;
    }
    if (blank(line)) {
      free = true;
      continue;
    }
    open = fenceOf(line);
    const m = open === null && free && line.length <= MAX_DEFINITION && line.includes("]:") ? DEFINITION.exec(line) : null;
    if (m === null || nameOf(m[1]!) === "") {
      free = open === null && (ATX.test(line) || isRule(line));
      continue;
    }
    const name = nameOf(m[1]!);
    if (!refs.has(name)) refs.set(name, { target: decoded((m[2] ?? m[3]!).replace(ESCAPED, "$1")), title: m[4] ?? m[5] ?? m[6] ?? null });
    lines[i] = "";
  }
  return refs;
}

/** The cells of a table's row: split at "|", "\|" being a bar inside a cell; the outer bars are not cells. */
export function cellsOf(line: string): string[] {
  const cells: string[] = [];
  let cell = "";
  for (let i = 0; i < line.length; i++) {
    const c = line[i]!;
    if (c === "\\" && line[i + 1] === "|") {
      cell += "|";
      i++;
    } else if (c === "|") {
      cells.push(cell);
      cell = "";
    } else cell += c;
  }
  cells.push(cell);
  if (cells.length > 1 && cells[0]!.trim() === "") cells.shift();
  if (cells.length > 1 && cells[cells.length - 1]!.trim() === "") cells.pop();
  return cells.map((one) => one.trim());
}

/** The alignments a table's second row gives, or null where the line is not such a row. */
function delimiterOf(line: string | undefined): Align[] | null {
  if (line === undefined || !line.includes("-") || !/^[|:\- \t]+$/.test(line)) return null;
  const aligns: Align[] = [];
  for (const cell of cellsOf(line)) {
    const m = /^(:?)-+(:?)$/.exec(cell);
    if (m === null) return null;
    aligns.push(m[1] !== "" && m[2] !== "" ? "center" : m[2] !== "" ? "right" : m[1] !== "" ? "left" : null);
  }
  return aligns;
}

function tableAt(line: string, next: string | undefined): Align[] | null {
  if (!line.includes("|")) return null;
  const aligns = delimiterOf(next);
  if (aligns === null || aligns.length > MAX_COLUMNS || cellsOf(line).length !== aligns.length) return null;
  return aligns;
}

/** Whether a line begins a block that ends the paragraph before it. */
function interrupts(line: string, next: string | undefined, depth: number): boolean {
  if (indentOf(line) > 3) return false;
  if (fenceOf(line) !== null || ATX.test(line) || isRule(line)) return true;
  if (depth < MAX_DEPTH) {
    if (QUOTE.test(line)) return true;
    const item = ITEM.exec(line);
    // A list ends a paragraph only where its first item has words, and a numbered one only from 1.
    if (item !== null && item[0].length < line.length && (item[2]!.length === 1 || item[2] === "1." || item[2] === "1)")) return true;
  }
  return tableAt(line, next) !== null;
}

/** Whether a line that is not marked may still belong to the quote or item above it: only as more of a paragraph. */
function paragraphLike(prev: string): boolean {
  return !blank(prev) && indentOf(prev) < 4 && fenceOf(prev) === null && !ATX.test(prev) && !isRule(prev);
}

// ---------------------------------------------------------------------------------------------------------------
// Blocks
// ---------------------------------------------------------------------------------------------------------------

function blocks(lines: string[], depth: number, ctx: Ctx): Block[] {
  const out: Block[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i]!;
    if (blank(line)) {
      i++;
      continue;
    }
    const indent = indentOf(line);

    if (indent >= 4) {
      const own: string[] = [];
      while (i < lines.length && (blank(lines[i]!) || indentOf(lines[i]!) >= 4)) own.push(lines[i++]!.slice(4));
      while (own.length > 0 && blank(own[own.length - 1]!)) own.pop();
      out.push({ t: "code", lang: null, text: own.join("\n") + "\n" });
      continue;
    }

    const fence = fenceOf(line);
    if (fence !== null) {
      const own: string[] = [];
      i++;
      while (i < lines.length && !closes(lines[i]!, fence)) {
        const one = lines[i++]!;
        own.push(one.slice(Math.min(fence.indent, indentOf(one))));
      }
      i++; // the closing fence, or past the end: a fence left open runs to the end of the document
      // The language is kept where it is a plain word; it is only ever a mark on the block, never run or loaded.
      const lang = fence.info.split(/[ \t]/, 1)[0]!;
      out.push({ t: "code", lang: /^[A-Za-z0-9_+#.-]{1,40}$/.test(lang) ? lang : null, text: own.length === 0 ? "" : own.join("\n") + "\n" });
      continue;
    }

    const atx = ATX.exec(line);
    if (atx !== null) {
      let rest = line.slice(atx[0].length).trimEnd();
      let end = rest.length;
      while (end > 0 && rest[end - 1] === "#") end--;
      if (end === 0 || rest[end - 1] === " " || rest[end - 1] === "\t") rest = rest.slice(0, end);
      out.push({ t: "heading", level: atx[1]!.length, kids: inline(rest.trim(), ctx, false) });
      i++;
      continue;
    }

    if (isRule(line)) {
      out.push({ t: "rule" });
      i++;
      continue;
    }

    if (depth < MAX_DEPTH && QUOTE.test(line)) {
      const own: string[] = [];
      let open: Fence | null = null;
      while (i < lines.length) {
        const one = lines[i]!;
        if (QUOTE.test(one)) {
          const at = indentOf(one) + 1;
          const inner = detab(one.slice(one[at] === " " ? at + 1 : at));
          own.push(inner);
          if (open === null) open = fenceOf(inner);
          else if (closes(inner, open)) open = null;
        } else if (open === null && !blank(one) && own.length > 0 && paragraphLike(own[own.length - 1]!) && !interrupts(one, lines[i + 1], depth)) {
          own.push(one);
        } else break;
        i++;
      }
      out.push({ t: "quote", kids: blocks(own, depth + 1, ctx) });
      continue;
    }

    if (depth < MAX_DEPTH && ITEM.test(line)) {
      const [list, next] = listAt(lines, i, depth, ctx);
      out.push(list);
      i = next;
      continue;
    }

    const aligns = tableAt(line, lines[i + 1]);
    if (aligns !== null) {
      const width = aligns.length;
      const head = cellsOf(line).map((cell) => inline(cell, ctx, false));
      const rows: Inline[][][] = [];
      i += 2;
      while (i < lines.length && !blank(lines[i]!) && !interrupts(lines[i]!, lines[i + 1], depth)) {
        // A row with fewer cells is kept as short as it is: filling each out would make a tree far larger than the document.
        rows.push(cellsOf(lines[i++]!).slice(0, width).map((cell) => inline(cell, ctx, false)));
      }
      out.push({ t: "table", align: aligns, head, rows });
      continue;
    }

    // A paragraph: this line whatever it is, and the lines after it until a blank one or another block.
    const own: string[] = [line.slice(indent)];
    let level = 0;
    i++;
    while (i < lines.length) {
      const one = lines[i]!;
      if (blank(one)) break;
      if (indentOf(one) <= 3) {
        const t = one.trim();
        if (allOf(t, "=")) level = 1;
        else if (allOf(t, "-")) level = 2;
        if (level !== 0) {
          i++;
          break;
        }
      }
      if (interrupts(one, lines[i + 1], depth)) break;
      own.push(one.slice(indentOf(one)));
      i++;
    }
    const kids = inline(own.join("\n").trimEnd(), ctx, false);
    out.push(level === 0 ? { t: "para", kids } : { t: "heading", level, kids });
  }
  return out;
}

function listAt(lines: string[], from: number, depth: number, ctx: Ctx): [Block, number] {
  const first = ITEM.exec(lines[from]!)!;
  const ordered = first[2]!.length > 1;
  // Items of one list share their mark: the same bullet, or the same sign after the number.
  const kind = first[2]![first[2]!.length - 1]!;
  const start = ordered ? Number(first[2]!.slice(0, -1)) : null;
  const items: Item[] = [];
  let loose = false;
  let i = from;
  while (i < lines.length) {
    const line = lines[i]!;
    const m = ITEM.exec(line);
    if (m === null || (m[2]!.length > 1) !== ordered || m[2]![m[2]!.length - 1] !== kind || isRule(line)) break;
    const markAt = m[1]!.length;
    const gap = m[3]!;
    const wide = gap.length >= 5 || gap.length === 0 || gap.includes("\t");
    const contentAt = markAt + m[2]!.length + (wide ? 1 : gap.length);
    const rest = line.slice(m[0].length);
    const own: string[] = [gap.length >= 5 && !gap.includes("\t") ? " ".repeat(gap.length - 1) + rest : rest];
    let open: Fence | null = fenceOf(own[0]!);
    i++;
    while (i < lines.length) {
      const one = lines[i]!;
      if (blank(one)) {
        // Blank lines stay in the item only where a line indented to its text follows them.
        let j = i;
        while (j < lines.length && blank(lines[j]!)) j++;
        if (j < lines.length && indentOf(lines[j]!) >= contentAt) {
          for (; i < j; i++) own.push("");
          continue;
        }
        break;
      }
      const indent = indentOf(one);
      let inner: string;
      if (indent >= contentAt) inner = one.slice(contentAt);
      // A list two or more spaces in from this item's mark is nested in it, though a strict reading would want more.
      else if (open === null && indent >= markAt + 2 && ITEM.test(one.slice(indent))) inner = one.slice(indent);
      // Any other list mark here is the next item, or another list: never more of this item's paragraph.
      else if (open === null && indent <= 3 && ITEM.test(one)) break;
      else if (open === null && paragraphLike(own[own.length - 1]!) && !interrupts(one, lines[i + 1], depth)) inner = one.slice(indent);
      else break;
      own.push(inner);
      if (open === null) open = fenceOf(inner);
      else if (closes(inner, open)) open = null;
      i++;
    }
    let task: boolean | null = null;
    const ticked = TASK.exec(own[0]!);
    if (ticked !== null) {
      task = ticked[1] !== " ";
      own[0] = own[0]!.slice(ticked[0].length);
    }
    items.push({ task, kids: blocks(own, depth + 1, ctx) });
    // Blank lines between two items make the list a loose one; before anything else they end it.
    let j = i;
    while (j < lines.length && blank(lines[j]!)) j++;
    if (j === i) continue;
    const after = j < lines.length ? ITEM.exec(lines[j]!) : null;
    if (after === null || (after[2]!.length > 1) !== ordered || after[2]![after[2]!.length - 1] !== kind || isRule(lines[j]!)) break;
    loose = true;
    i = j;
  }
  return [{ t: "list", ordered, start, loose, items }, i];
}

// ---------------------------------------------------------------------------------------------------------------
// Inline
// ---------------------------------------------------------------------------------------------------------------

const ASCII_PUNCT = /[!-/:-@[-`{-~]/;
const PUNCT = /[\p{P}\p{S}]/u;
const ENTITY = /&(?:#([0-9]{1,7})|#[xX]([0-9a-fA-F]{1,6})|([A-Za-z][A-Za-z0-9]{1,9}));/y;
/** The named characters read: the ones documents use. Any other name stays the text it is. */
const NAMED = new Map<string, string>([
  ["amp", "&"], ["lt", "<"], ["gt", ">"], ["quot", '"'], ["apos", "'"], ["nbsp", "\u00a0"], ["copy", "\u00a9"], ["reg", "\u00ae"],
  ["trade", "\u2122"], ["mdash", "\u2014"], ["ndash", "\u2013"], ["hellip", "\u2026"], ["middot", "\u00b7"], ["bull", "\u2022"],
  ["times", "\u00d7"], ["divide", "\u00f7"], ["larr", "\u2190"], ["rarr", "\u2192"], ["uarr", "\u2191"], ["darr", "\u2193"],
  ["harr", "\u2194"], ["lsquo", "\u2018"], ["rsquo", "\u2019"], ["ldquo", "\u201c"], ["rdquo", "\u201d"], ["laquo", "\u00ab"],
  ["raquo", "\u00bb"], ["deg", "\u00b0"], ["plusmn", "\u00b1"], ["le", "\u2264"], ["ge", "\u2265"], ["ne", "\u2260"],
  ["check", "\u2713"], ["cross", "\u2717"], ["sect", "\u00a7"], ["para", "\u00b6"], ["euro", "\u20ac"], ["pound", "\u00a3"],
  ["yen", "\u00a5"], ["cent", "\u00a2"], ["frac12", "\u00bd"], ["infin", "\u221e"], ["micro", "\u00b5"],
]);
const PLAIN = /[^\\`<&![*_~\nh]+/y;
/** An address written bare. It is matched no further than a target may be long, so a long unbroken run costs its length once. */
const BARE = /https?:\/\/[^\s<]{1,2000}/y;
const MAIL = /<([A-Za-z0-9.!#$%&'*+/=?^_`{|}~-]{1,64}@[A-Za-z0-9](?:[A-Za-z0-9.-]{0,200}[A-Za-z0-9])?)>/y;
const AUTO = /<([A-Za-z][A-Za-z0-9+.-]{1,31}:[^\s<>]{1,2000})>/y;
const ESCAPED = /\\([!-/:-@[-`{-~])/g;

function spaceAt(text: string, i: number): boolean {
  return i < 0 || i >= text.length || /\s/.test(text[i]!);
}

function punctAt(text: string, i: number): boolean {
  return i >= 0 && i < text.length && PUNCT.test(text[i]!);
}

function entity(m: ArrayLike<string | undefined>): string {
  if (m[3] !== undefined) return NAMED.get(m[3]) ?? m[0]!;
  const code = m[1] !== undefined ? Number.parseInt(m[1], 10) : Number.parseInt(m[2]!, 16);
  if (code === 0 || code > 0x10ffff || (code >= 0xd800 && code <= 0xdfff)) return "�";
  return String.fromCodePoint(code);
}

const ENTITIES = new RegExp(ENTITY.source, "g");

/** A target or a title with its entities read, as the words of a document are. */
function decoded(text: string): string {
  return text.includes("&") ? text.replace(ENTITIES, (...m: (string | undefined)[]) => entity(m)) : text;
}

interface Target {
  target: string;
  title: string | null;
  end: number;
}

/** The "(target "title")" after a link's words, read from just past the "(". Null, and the budget charged, where it is not one. */
function targetAt(text: string, from: number, ctx: Ctx): Target | null {
  const n = text.length;
  let p = from;
  const white = (): void => {
    while (p < n && p - from < MAX_TARGET + MAX_TITLE && (text[p] === " " || text[p] === "\n" || text[p] === "\t")) p++;
  };
  const fail = (): null => {
    ctx.budget -= p - from + 1;
    return null;
  };
  white();
  let target: string;
  if (text[p] === "<") {
    const start = ++p;
    while (p < n && p - start <= MAX_TARGET && text[p] !== ">" && text[p] !== "<" && text[p] !== "\n") p++;
    if (text[p] !== ">") return fail();
    target = text.slice(start, p++);
  } else {
    const start = p;
    let depth = 0;
    while (p < n && p - start <= MAX_TARGET) {
      const c = text[p]!;
      if (c === "\\" && p + 1 < n && text.charCodeAt(p + 1) > 0x20) {
        p += 2;
        continue;
      }
      if (c.charCodeAt(0) <= 0x20) break;
      if (c === "(") {
        if (++depth > 32) return fail();
      } else if (c === ")") {
        if (depth === 0) break;
        depth--;
      }
      p++;
    }
    if (depth !== 0 || p - start > MAX_TARGET) return fail();
    target = text.slice(start, p);
  }
  const afterTarget = p;
  white();
  let title: string | null = null;
  const quote = text[p];
  if (p > afterTarget && (quote === '"' || quote === "'" || quote === "(")) {
    const shut = quote === "(" ? ")" : quote;
    const start = ++p;
    while (p < n && p - start <= MAX_TITLE && text[p] !== shut && (quote !== "(" || text[p] !== "(")) p += text[p] === "\\" ? 2 : 1;
    if (text[p] !== shut) return fail();
    title = decoded(text.slice(start, p++).replace(ESCAPED, "$1"));
    white();
  }
  if (text[p] !== ")") return fail();
  return { target: decoded(target.replace(ESCAPED, "$1")), title, end: p + 1 };
}

interface Opener {
  ch: "*" | "_" | "~";
  count: number;
  /** Where its marks sit in the output, as a text of their own. */
  at: number;
}

/**
 * A line or paragraph of text read into its parts. `inLink` is set for the words of a link: no link is made inside
 * a link, an image there is its words, and an address there is text.
 */
function inline(text: string, ctx: Ctx, inLink: boolean): Inline[] {
  const n = text.length;
  const out: Inline[] = [];
  let buf = "";
  const flush = (): void => {
    if (buf !== "") {
      out.push({ t: "text", text: buf });
      buf = "";
    }
  };

  // Emphasis: marks that may open wait on a stack; a mark that may close takes the nearest of its own kind.
  const stack: Opener[] = [];
  const live = { "*": 0, _: 0, "~": 0 };
  const close = (ch: Opener["ch"], had: number): number => {
    let count = had;
    while (count > 0 && live[ch] > 0) {
      let k = stack.length - 1;
      while (stack[k]!.ch !== ch) k--;
      const opener = stack[k]!;
      for (let j = stack.length - 1; j > k; j--) live[stack[j]!.ch]--;
      stack.length = k + 1;
      flush();
      let d = 1;
      for (let j = opener.at + 1; j < out.length; j++) {
        const kid = out[j]!;
        if ((kid.t === "em" || kid.t === "strong" || kid.t === "del") && kid.d >= d) d = kid.d + 1;
      }
      if (d > MAX_INLINE) {
        // Too deep: these marks stay text. So does every mark still waiting, since each of them stands before
        // what is already this deep and could only wrap it deeper; none is tried again.
        stack.length = 0;
        live["*"] = 0;
        live._ = 0;
        live["~"] = 0;
        return count;
      }
      const kids = out.splice(opener.at + 1);
      const use = ch === "~" ? 2 : count >= 2 && opener.count >= 2 ? 2 : 1;
      opener.count -= use;
      count -= use;
      if (opener.count === 0) {
        out.pop();
        stack.pop();
        live[ch]--;
      } else out[opener.at] = { t: "text", text: ch.repeat(opener.count) };
      out.push({ t: ch === "~" ? "del" : use === 2 ? "strong" : "em", kids, d });
    }
    return count;
  };

  // Code spans: every run of backticks is found once, by its length, so a closing run is looked up and not searched for.
  let runs: Map<number, number[]> | null = null;
  const runAt = new Map<number, number>();
  const closingRun = (length: number, after: number): number => {
    if (runs === null) {
      runs = new Map();
      for (let j = 0; j < n; j++) {
        if (text[j] !== "`") continue;
        const start = j;
        while (j < n && text[j] === "`") j++;
        const list = runs.get(j - start);
        if (list === undefined) runs.set(j - start, [start]);
        else list.push(start);
      }
    }
    const list = runs.get(length);
    if (list === undefined) return -1;
    let at = runAt.get(length) ?? 0;
    while (at < list.length && list[at]! < after) at++;
    runAt.set(length, at);
    return at < list.length ? list[at]! : -1;
  };

  // Brackets: each "[" is paired with its "]" once, in one pass.
  let pairs: Int32Array | null = null;
  const pairOf = (open: number): number => {
    if (pairs === null) {
      pairs = new Int32Array(n).fill(-1);
      const opens: number[] = [];
      for (let j = 0; j < n; j++) {
        const c = text[j];
        if (c === "\\") j++;
        else if (c === "[") opens.push(j);
        else if (c === "]" && opens.length > 0) pairs[opens.pop()!] = j;
      }
    }
    return pairs[open]!;
  };

  /** A link or image whose "[" is at `open`: drawn into the output, and the place after it answered; -1 where it is not one. */
  const link = (open: number, image: boolean): number => {
    if (inLink && !image) return -1;
    if (ctx.budget <= 0) return -1;
    const shut = pairOf(open);
    if (shut < 0) return -1;
    let to: Target | null = text[shut + 1] === "(" ? targetAt(text, shut + 2, ctx) : null;
    if (to === null) {
      // A reference: "[words][name]", "[name][]" or "[name]", where the document defines the name.
      if (ctx.refs.size === 0) return -1;
      let name: string | null = shut - open - 1 <= MAX_LABEL ? text.slice(open + 1, shut) : null;
      let end = shut + 1;
      if (text[shut + 1] === "[") {
        const shut2 = pairOf(shut + 1);
        if (shut2 === shut + 2) end = shut2 + 1;
        else if (shut2 > 0) {
          name = shut2 - shut - 2 <= MAX_LABEL ? text.slice(shut + 2, shut2) : null;
          end = shut2 + 1;
        }
      }
      const found = name === null ? undefined : ctx.refs.get(nameOf(name));
      if (found === undefined) return -1;
      to = { target: found.target, title: found.title, end };
    }
    const words = text.slice(open + 1, shut);
    if (words === "" && to.target === "") return -1;
    if (inLink) {
      // An image inside a link's words: its own words, and the link around it stands.
      buf += words.replace(ESCAPED, "$1");
      return to.end;
    }
    let kids: Inline[] = image ? [{ t: "text", text: words.replace(ESCAPED, "$1") }] : inline(words, ctx, true);
    if (kids.length === 0 || (image && words.trim() === "")) kids = [{ t: "text", text: to.target }];
    const safe = safeHref(to.target);
    flush();
    if (safe === null) out.push({ t: "nolink", target: to.target === kids.map((kid) => (kid.t === "text" ? kid.text : "")).join("") ? "" : to.target, kids });
    else out.push({ t: "link", href: safe.href, outside: safe.outside, title: to.title, kids });
    return to.end;
  };

  let i = 0;
  while (i < n) {
    PLAIN.lastIndex = i;
    const plain = PLAIN.exec(text);
    if (plain !== null) {
      buf += plain[0];
      i += plain[0].length;
      continue;
    }
    const c = text[i]!;

    if (c === "\\") {
      const next = text[i + 1];
      if (next === "\n") {
        flush();
        out.push({ t: "br" });
        i += 2;
      } else if (next !== undefined && ASCII_PUNCT.test(next)) {
        buf += next;
        i += 2;
      } else {
        buf += c;
        i++;
      }
      continue;
    }

    if (c === "\n") {
      // Two spaces before the end of a line break it; otherwise the lines run on.
      if (i >= 2 && text[i - 1] === " " && text[i - 2] === " ") {
        flush();
        out.push({ t: "br" });
      } else buf += "\n";
      i++;
      continue;
    }

    if (c === "`") {
      let end = i;
      while (end < n && text[end] === "`") end++;
      const length = end - i;
      const shut = closingRun(length, end);
      if (shut < 0) {
        buf += text.slice(i, end);
        i = end;
        continue;
      }
      let code = text.slice(end, shut).replace(/\n/g, " ");
      if (code.length > 1 && code[0] === " " && code[code.length - 1] === " " && code.trim() !== "") code = code.slice(1, -1);
      flush();
      out.push({ t: "code", text: code });
      i = shut + length;
      continue;
    }

    if (c === "&") {
      ENTITY.lastIndex = i;
      const m = ENTITY.exec(text);
      if (m !== null) {
        buf += entity(m);
        i += m[0].length;
      } else {
        buf += c;
        i++;
      }
      continue;
    }

    if (c === "<") {
      AUTO.lastIndex = i;
      const m = AUTO.exec(text);
      const safe = m !== null && !inLink ? safeHref(m[1]!) : null;
      MAIL.lastIndex = i;
      const mail = m === null && !inLink ? MAIL.exec(text) : null;
      const to = mail !== null ? safeHref("mailto:" + mail[1]!) : null;
      if (m !== null && safe !== null) {
        flush();
        out.push({ t: "link", href: safe.href, outside: safe.outside, title: null, kids: [{ t: "text", text: m[1]! }] });
        i += m[0].length;
      } else if (mail !== null && to !== null) {
        flush();
        out.push({ t: "link", href: to.href, outside: false, title: null, kids: [{ t: "text", text: mail[1]! }] });
        i += mail[0].length;
      } else {
        // Anything else that opens with "<" (a tag, a comment, a script) is the text it is.
        buf += c;
        i++;
      }
      continue;
    }

    if (c === "!" || c === "[") {
      const image = c === "!";
      const after = image && text[i + 1] !== "[" ? -1 : link(image ? i + 1 : i, image);
      if (after < 0) {
        buf += c;
        i++;
      } else i = after;
      continue;
    }

    if (c === "h") {
      if (!inLink && text.startsWith("http", i) && (i === 0 || !/[A-Za-z0-9]/.test(text[i - 1]!))) {
        BARE.lastIndex = i;
        const m = BARE.exec(text);
        if (m !== null) {
          let url = m[0];
          let opens = 0;
          let shuts = 0;
          for (let j = 0; j < url.length; j++) {
            if (url[j] === "(") opens++;
            else if (url[j] === ")") shuts++;
          }
          let end = url.length;
          while (end > 0) {
            const last = url[end - 1]!;
            if (last === ")" && shuts > opens) shuts--;
            else if (!".,;:!?'\"*_~".includes(last)) break;
            end--;
          }
          url = url.slice(0, end);
          const safe = safeHref(url);
          if (safe !== null) {
            flush();
            out.push({ t: "link", href: safe.href, outside: safe.outside, title: null, kids: [{ t: "text", text: url }] });
            i += url.length;
            continue;
          }
          // Refused: all of it is text, and none of it is looked at again.
          buf += m[0];
          i += m[0].length;
          continue;
        }
      }
      buf += c;
      i++;
      continue;
    }

    // "*", "_" or "~": a run of marks.
    const ch = c as Opener["ch"];
    let end = i;
    while (end < n && text[end] === ch) end++;
    const length = end - i;
    const spaceBefore = spaceAt(text, i - 1);
    const spaceAfter = spaceAt(text, end);
    const punctBefore = punctAt(text, i - 1);
    const punctAfter = punctAt(text, end);
    const left = !spaceAfter && (!punctAfter || spaceBefore || punctBefore);
    const right = !spaceBefore && (!punctBefore || spaceAfter || punctAfter);
    let opens = left;
    let shuts = right;
    if (ch === "_") {
      opens = left && (!right || punctBefore);
      shuts = right && (!left || punctAfter);
    } else if (ch === "~" && length !== 2) {
      opens = false;
      shuts = false;
    }
    let count = length;
    if (shuts) count = close(ch, count);
    if (count > 0 && opens) {
      flush();
      stack.push({ ch, count, at: out.length });
      live[ch]++;
      out.push({ t: "text", text: ch.repeat(count) });
    } else if (count > 0) buf += ch.repeat(count);
    i = end;
  }
  flush();
  return out;
}
