// Zoom out and Zoom in: one stop up or down the rail.

import type { Crumb } from "../api";

/** The part of sessionStorage this file uses. */
export interface Kept {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

const PREFIX = "provost.opened:";

/** Remember, for each stop of the path, the thing he opened one stop below it. */
export function remember(path: Crumb[], kept: Kept): void {
  for (let i = 0; i + 1 < path.length; i++) {
    kept.setItem(PREFIX + path[i]!.href, path[i + 1]!.href);
  }
}

/**
 * Zoom out goes to the stop above on his path.
 * From a page that hangs from a stop (the measures, the cost figure) it goes back to that stop.
 */
export function zoomOut(path: Crumb[], hanging: boolean): string | null {
  if (path.length === 0) return null;
  if (hanging) return path[path.length - 1]!.href;
  return path.length >= 2 ? path[path.length - 2]!.href : null;
}

/** Zoom in goes to the thing he last opened one stop down, or else to the first row of the page. */
export function zoomIn(path: Crumb[], first: string | null, kept: Kept): string | null {
  const here = path[path.length - 1];
  if (!here) return null;
  return kept.getItem(PREFIX + here.href) ?? first;
}

/** A stop below where he stands that the rail can take him to. `opened`: it is the thing he last opened there, not only the first row down. */
export interface Below {
  href: string;
  opened: boolean;
}

/**
 * The stops below where he stands, nearest first: where Zoom in goes, then the thing he last opened under that,
 * and so on down for as long as he has opened something. The rail draws each as a link.
 */
export function stopsBelow(path: Crumb[], into: string | null, kept: Kept): Below[] {
  const here = path[path.length - 1];
  if (!here || into === null) return [];
  const below: Below[] = [{ href: into, opened: kept.getItem(PREFIX + here.href) === into }];
  const seen = new Set([here.href, into]);
  for (let next = kept.getItem(PREFIX + into); next !== null && !seen.has(next) && below.length < 5; next = kept.getItem(PREFIX + next)) {
    seen.add(next);
    below.push({ href: next, opened: true });
  }
  return below;
}

/** True while he types in a box: the minus and plus keys are then his text. */
export function typing(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName);
}

/** Which way a key zooms, if it does. */
export function zoomKey(event: KeyboardEvent): "out" | "in" | null {
  if (event.ctrlKey || event.metaKey || event.altKey || typing(event.target)) return null;
  if (event.key === "-") return "out";
  if (event.key === "+" || event.key === "=") return "in";
  return null;
}

const PLACE = "provost.place:";

/** Remember where he is down the rail in a Product, so a page that is not a stop (the measures, the cost figure) keeps his place. */
export function keepPlace(path: Crumb[], kept: Kept): void {
  const product = path.find((crumb) => crumb.stop === "product");
  if (product) kept.setItem(PLACE + product.href, JSON.stringify(path));
}

/** His place in the Product a page hangs from: the path he last stood at there, or null if he has stood nowhere in it. */
export function recallPlace(path: Crumb[], kept: Kept): Crumb[] | null {
  const product = path.find((crumb) => crumb.stop === "product");
  if (!product) return null;
  try {
    const found: unknown = JSON.parse(kept.getItem(PLACE + product.href) ?? "null");
    if (!Array.isArray(found) || found.length < path.length) return null;
    const whole = found.every(
      (crumb) => typeof crumb === "object" && crumb !== null && typeof crumb.stop === "string" && typeof crumb.name === "string" && typeof crumb.href === "string" && crumb.href.startsWith("/"),
    );
    // It is his place only if it runs through the same Product.
    return whole && path.every((crumb, i) => found[i].href === crumb.href) ? (found as Crumb[]) : null;
  } catch {
    return null;
  }
}

/**
 * His place on a page that lists one thing (what changed at it, its history, its lines side by side): his
 * path only as far down as that thing, so the breadcrumb and "About" name what the page lists.
 * With no thing named, or one he did not come by, it stops at the Product.
 */
export function placeAt(place: Crumb[], thing: string | null): Crumb[] {
  const named = thing === null ? -1 : place.findIndex((crumb) => crumb.id === thing && crumb.stop !== "products" && crumb.stop !== "product");
  const end = named >= 0 ? named : place.findIndex((crumb) => crumb.stop === "product");
  return end >= 0 ? place.slice(0, end + 1) : place;
}
