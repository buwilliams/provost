// What a page is to the frame. Each file under src/pages exports one of these as `page`;
// the frame finds it by the file's name (router.ts, pageFile), does its read and draws it in place.

import type { ComponentChildren } from "preact";
import type { Crumb, Frame, Id, LineRow } from "../api";
import type { Route } from "../router";

export interface PageProps<T> {
  data: T;
  route: Route;
  /** Do this page's read again and draw the answer in place (after a change the page itself made). */
  again: () => void;
}

/** What the Menu hands a page's entries. */
export interface MenuAt {
  /** Do the page's read again and draw the answer in place: after an entry changed something. */
  again: () => void;
  /** Close the Menu: on a link followed, and after an act that went through. A refusal leaves it open, with its words. */
  close: () => void;
}

/** One tab of a page, in the navigation bar. `count`: a small figure after its name (the agents running). `loud`: a dot in the accent, for trouble inside it. */
export interface Tab {
  key: string;
  label: string;
  count?: number | null;
  loud?: boolean;
}

/** What the navigation bar under the banner holds for a page: its tabs at the left, and at the right the variations of the thing in view. */
export interface NavDef {
  linesOnly?: boolean;
  runs?: {count:number;attention:boolean};
  /** The tabs, the first first. A page with one view gives one tab: its own name. */
  tabs: readonly [Tab, ...Tab[]];
  /** The first tab's link names itself too (`?tab=`): for a page whose bare address may open another tab (Changed). */
  named?: boolean;
  /** The address the tab links are made from, where it is not the route's own (Changed drops `?change=`). */
  address?: string;
  /**
   * The variation switch: given only where the thing in view has variations of its own (Product, Outcome, Feature).
   * `lines` are the page's: the base line first, then every variation of the thing. `of` is the Outcome or the
   * Feature; null is the Product. `locked`: the record is read-only, so none is started.
   */
  lines?: { lines: LineRow[]; of: Id | null; locked: boolean } | null;
}

export interface PageDef<T> {
  /** The page's own read. It is done again whenever a fact it shows changes. */
  read(route: Route): Promise<T>;
  /** The frame the read returned; null where the read carries none (the tokens page), and the glance's is used. */
  frame(data: T): Frame | null;
  /**
   * The address of the page's first row one stop down: where Zoom in goes when he has opened nothing there yet.
   * With the route it is the first row of the tab on view (`tabOf(route.address, …)`); with none, of the first tab.
   */
  first?(data: T, route?: Route): string | null;
  /** What the top bar says after his place, where it follows what was read (the question of one thing that needs him). */
  tail?(data: T): string | null;
  /**
   * The page's own entries of the one Menu, under "Here": `HereLinks` (parts/head.tsx) first, then what he can do at
   * this place (See it on DEV, Open Claude Code here, Pause and Halt), each under the condition it shows by today.
   * Null or nothing: the place has no entry of its own. The Menu draws them inside `#menu`, under the place's heading.
   */
  menu?(data: T, route: Route, at: MenuAt): ComponentChildren;
  /**
   * What the navigation bar under the banner holds for this page: its tabs, and the variation switch where the
   * thing has variations. Null or absent: no bar is drawn. The bar belongs to the frame; the page draws no tabs.
   */
  nav?(data: T, route: Route): NavDef | null;
  View(props: PageProps<T>): ComponentChildren;
}

/** The `line` a read is given: the `?v=` of the address, passed through; none is the main line. */
export function lineOf(route: Route): number | null {
  return route.line;
}

/** The variation in view: the frame's line when it is not the main line; null on the main line and at the glance. */
export function variationInView(frame: Frame | null): LineRow | null {
  const line = frame?.in_view ?? null;
  return line !== null && !line.main ? line : null;
}

/** A line in words: "the main line", "variation A", or "the earlier main line" for one that began as the main line and is not it now. */
export function lineName(line: { main: boolean; letter: string | null }): string {
  if (line.main) return "the main line";
  return line.letter !== null ? "variation " + line.letter : "the earlier main line";
}

/**
 * His words as a line's short description: a lead-in "Try a variation:", as he begins one on the right, is left
 * off when drawing. The record keeps his words exact.
 */
export function triesWords(words: string): string {
  const rest = words.replace(/^\s*try\s+a\s+variation\s*:\s*/i, "");
  return rest === "" ? words : rest.charAt(0).toUpperCase() + rest.slice(1);
}

/** A line as it is written short, after a thing's number: "A", or "earlier" for the earlier main line. */
export function lineShort(line: { letter: string | null }): string {
  return line.letter ?? "earlier";
}

/**
 * What a stop of his path carries after its name when a variation is in view: the letter of the variation at the
 * thing it is a variation of, and at the Product the letter of the Product's variation it was made from. Null: nothing.
 */
export function crumbLine(frame: Frame | null, crumb: Crumb): string | null {
  const line = variationInView(frame);
  if (line === null || crumb.stop === "products") return null;
  if (line.of === null || line.of.kind === "product") return crumb.stop === "product" ? lineShort(line) : null;
  if (crumb.stop === line.of.kind && crumb.id === line.of.id) return lineShort(line);
  if (crumb.stop === "product" && line.made_from !== null && !line.made_from.main) return lineShort(line.made_from);
  return null;
}

/**
 * A line known only by its number, on a row of a list (an ask, an entry of the history, a run): nothing on the main
 * line, "variation A" where it is the line in view, and "line <n>" where the frame cannot name it.
 */
export function lineWords(n: number, frame: Frame | null): string | null {
  const view = frame?.in_view ?? null;
  if (view !== null && view.n === n) return view.main ? null : lineName(view);
  if (view !== null && view.made_from !== null && view.made_from.line === n) return view.made_from.main ? null : lineName(view.made_from);
  return "line " + n;
}

/**
 * What a page's drawing is kept by: its path and the line in view. Another thing, or another line, is another
 * drawing: its Sections start by the first-open rule again, and nothing he had open on the thing before (a form, an
 * edit) carries over. A tab, an open change or a "#…" of the same place is the same drawing.
 */
export function placeKey(route: Route): string {
  return route.address.split("#")[0]!.split("?")[0]! + "|" + (route.line ?? "");
}
