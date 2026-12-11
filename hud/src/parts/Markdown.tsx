// A Markdown document drawn: the tree markdown.ts reads, made into elements one by one.
//
// Nothing here writes HTML. Every word of the document reaches the page as a text node, so a tag written in a
// document is seen and never run; the only elements are the ones named below, the only attributes are class, href,
// title, rel, target, start, colspan, data-lang, type, disabled and checked, and an href is only ever what safeHref
// passed. A very long document is drawn in part, and the rest when he asks (DRAWN_AT_ONCE).

import type { ComponentChildren, VNode } from "preact";
import { useMemo } from "preact/hooks";
import { parse, weight } from "./markdown";
import type { Align, Block, Inline, Item } from "./markdown";
import "./markdown.css";

/** A document's headings sit under the page's own h1 and h2, so "#" is drawn as h3 and the last three share h6. */
const HEADINGS = ["h3", "h4", "h5", "h6", "h6", "h6"] as const;

/** What an outside link says when he rests on it: its title, and always its address unless its words are the address. */
function goesTo(href: string, title: string | null, kids: Inline[]): string | undefined {
  if (title !== null) return title + " (" + href + ")";
  const only = kids.length === 1 ? kids[0]! : null;
  return only !== null && only.t === "text" && only.text === href ? undefined : href;
}

function inlines(parts: Inline[]): ComponentChildren {
  return parts.map((part) => {
    switch (part.t) {
      case "text":
        return part.text;
      case "code":
        return <code>{part.text}</code>;
      case "br":
        return <br />;
      case "em":
        return <em>{inlines(part.kids)}</em>;
      case "strong":
        return <strong>{inlines(part.kids)}</strong>;
      case "del":
        return <del>{inlines(part.kids)}</del>;
      case "link":
        return part.outside ? (
          // A link that leaves Provost says where it goes when he rests on it, whatever its words say.
          <a href={part.href} title={goesTo(part.href, part.title, part.kids)} target="_blank" rel="noopener noreferrer">
            {inlines(part.kids)}
          </a>
        ) : (
          <a href={part.href} title={part.title ?? undefined}>
            {inlines(part.kids)}
          </a>
        );
      case "nolink":
        // A target the HUD does not follow: the words, then where they pointed, as text.
        return (
          <span class="md-nolink">
            {inlines(part.kids)}
            {part.target !== "" && <span class="md-target"> ({part.target})</span>}
          </span>
        );
    }
  });
}

function alignClass(align: Align | undefined): string | undefined {
  return align === "center" ? "md-c" : align === "right" ? "md-r" : undefined;
}

function item(one: Item, loose: boolean): VNode {
  // In a tight list an item's one paragraph is its words, with no paragraph around them.
  const paragraphs = one.kids.filter((kid) => kid.t === "para").length;
  const tight = !loose && paragraphs <= 1;
  if (one.task === null) return <li>{one.kids.map((kid) => (tight && kid.t === "para" ? inlines(kid.kids) : block(kid)))}</li>;
  const box = <input type="checkbox" disabled checked={one.task} />;
  // The tick stands beside the item's first words: inside its first paragraph where the item is drawn in paragraphs.
  const inFirst = !tight && one.kids[0]?.t === "para";
  return (
    <li class="md-task">
      {!inFirst && box}
      {one.kids.map((kid, at) =>
        kid.t !== "para" ? (
          block(kid)
        ) : tight ? (
          inlines(kid.kids)
        ) : (
          <p>
            {at === 0 && box}
            {inlines(kid.kids)}
          </p>
        ),
      )}
    </li>
  );
}

function block(one: Block): VNode {
  switch (one.t) {
    case "heading": {
      const Tag = HEADINGS[Math.min(6, Math.max(1, one.level)) - 1]!;
      return <Tag class={"md-h" + one.level}>{inlines(one.kids)}</Tag>;
    }
    case "para":
      return <p>{inlines(one.kids)}</p>;
    case "code":
      return (
        <pre data-lang={one.lang ?? undefined}>
          <code>{one.text}</code>
        </pre>
      );
    case "quote":
      return <blockquote>{one.kids.map(block)}</blockquote>;
    case "list":
      return one.ordered ? <ol start={one.start !== null && one.start !== 1 ? one.start : undefined}>{one.items.map((each) => item(each, one.loose))}</ol> : <ul>{one.items.map((each) => item(each, one.loose))}</ul>;
    case "table":
      return (
        <div class="md-tw">
          <table>
            <thead>
              <tr>
                {one.head.map((cell, at) => (
                  <th class={alignClass(one.align[at])}>{inlines(cell)}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {one.rows.map((row) => (
                <tr>
                  {row.map((cell, at) => (
                    <td class={alignClass(one.align[at])}>{inlines(cell)}</td>
                  ))}
                  {row.length < one.head.length && <td colSpan={one.head.length - row.length} />}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
    case "rule":
      return <hr />;
  }
}

/** Whether a document of this name is Markdown, and so drawn and not printed. */
export function isMarkdown(name: string): boolean {
  return /\.(md|markdown)$/i.test(name);
}

/**
 * How much of a document is drawn at once (see `weight`): about this many elements and texts. A longer one is
 * drawn to its last whole part under this, and the rest when he asks, so opening a page never waits on a document.
 */
export const DRAWN_AT_ONCE = 40_000;

/** How many of a document's parts are drawn at once: the whole parts that fit under `limit`. */
export function drawnAtOnce(tree: Block[], limit: number = DRAWN_AT_ONCE): number {
  let sum = 0;
  for (let at = 0; at < tree.length; at++) {
    sum += weight(tree[at]!);
    if (sum > limit) return at;
  }
  return tree.length;
}

/**
 * `whole`: all of it is drawn, however long. `more`: what is put after the beginning of a document too long to
 * draw at once (the press that draws the whole of it; Doc.tsx holds it, so this file takes no press of its own).
 */
export function Markdown(props: { text: string; whole?: boolean; more?: ComponentChildren }) {
  const tree = useMemo(() => parse(props.text), [props.text]);
  const first = useMemo(() => drawnAtOnce(tree), [tree]);
  const drawn = props.whole === true || first === tree.length ? tree : tree.slice(0, first);
  return (
    <div class="doc md">
      {drawn.map(block)}
      {drawn.length < tree.length && (
        <p class="md-more">
          This document is long, and {first === 0 ? "none of it is drawn yet" : "only its beginning is drawn"}. {props.more}
        </p>
      )}
    </div>
  );
}
