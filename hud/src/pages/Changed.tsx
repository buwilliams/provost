// What changed, for him to vet: what the agents made, as one list with two tabs: the product itself
// (what he would see on DEV) and the project management (the documents and the plan), each grouped by the
// Feature it is for. His own acts and Provost's bookkeeping are not listed. What he has not seen comes first;
// "Open" shows a single change with git's difference and marks it seen; the "confirmed" tick is his alone.
// The two tabs are in the navigation bar; each tab is one list, so its Section has a header line and no fold.

import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { change, read } from "../api";
import type { ChangeRow, Changed, Marked, SeenBody, ThingLink, VettedBody } from "../api";
import type { NavDef, PageDef, PageProps, Tab } from "../frame/page";
import { lineOf } from "../frame/page";
import { stampOf } from "../format";
import { tabHref } from "../parts/head";
import { usePagination } from "../parts/Collection";
import { oneLine } from "../parts/question";
import { Section } from "../parts/Section";
import { DiffText, SeeOnDev, VetTick, changeWords, commitNote, devTag, devWords, movedWords, variationTag } from "../parts/changes";
import type { Route } from "../router";
import { pageUnder } from "../router";
import "../parts/docs.css";

/** The change opened in place, from the address: `?change=<id>`. */
export function openedOf(route: Route): string | null {
  const at = route.address.indexOf("?");
  return at < 0 ? null : new URLSearchParams(route.address.slice(at)).get("change");
}

/** The page's tabs: the two lists, one at a time. */
const TABS: readonly [Tab, ...Tab[]] = [
  { key: "product", label: "The product itself" },
  { key: "management", label: "The project management" },
];
type TabKey = "product" | "management";

/** The tab an address asks for by `?tab=` alone; null when it names none of the two. */
function tabAsked(address: string): TabKey | null {
  const at = address.indexOf("?");
  const asked = at < 0 ? null : new URLSearchParams(address.slice(at + 1).split("#")[0]).get("tab");
  return asked === "product" || asked === "management" ? asked : null;
}

/** This page's address (`address`) with one change opened (or none), keeping the tab, the thing and the line it was asked for. */
function addressWith(address: string, opened: string | null): string {
  const at = address.indexOf("?");
  const path = at < 0 ? address : address.slice(0, at);
  const query = new URLSearchParams(at < 0 ? "" : address.slice(at));
  if (opened === null) query.delete("change");
  else query.set("change", opened);
  const tail = query.toString();
  return path + (tail ? "?" + tail : "");
}

/**
 * The tab an address that names none opened on, kept while he stays at that address, so marking them seen does not
 * move him to the other tab. One page is drawn at a time; it is forgotten when the page is left.
 */
let unnamed: { address: string; tab: TabKey } | null = null;

/**
 * The tab on view: the one the address names; with none named, the one that holds the change it opens.
 * With neither, the first tab, unless only the other holds what he has not seen: what he has not seen comes first.
 * The navigation bar and the page both ask here, so they never disagree.
 */
function tabOn(data: Changed, route: Route): TabKey {
  const [product_rows, management_rows] = [data.groups[0].changes, data.groups[1].changes];
  const asked = tabAsked(route.address);
  const opened = openedOf(route);
  const notSeen = (rows: ChangeRow[]) => rows.some((row) => row.seen_ms === null);
  if (asked !== null || opened !== null) unnamed = null;
  else if (unnamed?.address !== route.address) unnamed = { address: route.address, tab: !notSeen(product_rows) && notSeen(management_rows) ? "management" : "product" };
  return asked ?? unnamed?.tab ?? (management_rows.some((row) => row.id === opened) ? "management" : "product");
}

/** The one short fact of a tab's list: how many, and how many he has not seen or confirmed. */
function listFact(rows: ChangeRow[]): string {
  if (rows.length === 0) return "none";
  const not_seen = rows.filter((row) => row.seen_ms === null).length;
  const not_vetted = rows.filter((row) => row.vetted_ms === null).length;
  return (
    rows.length +
    " \u00b7 " +
    (not_seen === 0 ? "all seen" : not_seen + " not seen") +
    " \u00b7 " +
    (not_vetted === 0 ? "all confirmed by you" : not_vetted === rows.length ? "none confirmed" : rows.length - not_vetted + " confirmed by you")
  );
}

interface RowActs {
  zone: string;
  /** The address of the tab on view. */
  here: string;
  opened: string | null;
  data: Changed;
  busy: string | null;
  vet(row: ChangeRow): void;
}

/** A row opens what it names: whether a thing's address is its own page, and not the Product's in its place. */
export function opensIt(thing: { id: string; href: string }): boolean {
  return (thing.href.split("?")[0] ?? "").split("/").map(decodeURIComponent).includes(thing.id);
}

function Row(props: { row: ChangeRow; acts: RowActs }) {
  const { row, acts } = props;
  const open = acts.opened === row.id;
  const tag = devTag(row);
  const moved = movedWords(row);
  const links = open ? [...row.features, ...row.tasks] : [];
  const difference = open && acts.data.difference !== undefined && acts.data.difference.change === row.id ? acts.data.difference : null;
  return (
    <li class={open ? "open" : undefined} data-change={row.id}>
      <span class="w">
        <b>{stampOf(row.at_ms, acts.zone)}</b>
        {tag !== null && <span class={row.dev === "on_dev" ? "dv" : "dv no"}>&middot; {tag}</span>}
        {row.seen_ms === null && <span class="tag">not seen</span>}
      </span>
      <span class="t">
        {open ? changeWords(row) : oneLine(row.kind === "commit" && row.title ? row.title : changeWords(row), 90)}
        {variationTag(row) !== null && <span class="vn">{variationTag(row)}</span>}
        {open && (commitNote(row) !== null ? <span class="cmt"> &middot; {commitNote(row)}</span> : row.commit !== null && <span class="ids"> &middot; {row.commit.short}</span>)}
        {moved.length > 0 && <span class="chg"> &middot; {open ? moved.join("; ") : oneLine(moved.join("; "), 70)}</span>}
        {links.length > 0 && (
          <span class="ids">
            {" "}
            &middot;{" "}
            {links.map((thing, i) => (
              <span key={thing.id}>
                {i > 0 && ", "}
                {opensIt(thing) ? (
                  <a href={thing.href} title={thing.name}>
                    {thing.id}
                  </a>
                ) : (
                  <span class="nolink" title={thing.name + ": it is not on the line in view, so there is no page of it to open from here."}>
                    {thing.id}
                  </span>
                )}
              </span>
            ))}
          </span>
        )}
      </span>
      <span class="act">
        {open ? (
          <a class="go btn sm" href={addressWith(acts.here, null)}>
            Back
          </a>
        ) : (
          <a class="go btn sm" href={addressWith(acts.here, row.id)} title="View the full change">
            Open &rsaquo;
          </a>
        )}
        <VetTick on={row.vetted_ms !== null} busy={acts.busy !== null} toggle={() => acts.vet(row)} />
      </span>
      {open && (
        <div class="opened">
          <p class="who">
            Made by {row.by}
            {row.run !== null && row.run_href !== null && (
              <>
                {" "}
                in <a href={row.run_href}>{row.run}</a>
              </>
            )}
            {row.vetted_ms !== null && <> &middot; confirmed by you {stampOf(row.vetted_ms, acts.zone)}</>}
          </p>
          {difference !== null ? (
            <DiffText difference={difference} />
          ) : (
            <p class="fine nodiff">{row.has_difference ? "Reading what it changed…" : "There is no difference to show for this change."}</p>
          )}
        </div>
      )}
    </li>
  );
}

/**
 * The rows grouped by what he would look at: the Feature a change is for (else the Outcome or Release it names),
 * in the order the newest change of each comes; what is tied to none comes last.
 */
export function byThing(rows: ChangeRow[]): { thing: ThingLink | null; rows: ChangeRow[] }[] {
  const parts: { thing: ThingLink | null; rows: ChangeRow[] }[] = [];
  for (const row of rows) {
    const thing = row.features[0] ?? (row.thing !== null && row.thing.kind !== "task" && row.thing.kind !== "product" ? row.thing : null);
    const part = parts.find((known) => (known.thing?.id ?? null) === (thing?.id ?? null));
    if (part !== undefined) part.rows.push(row);
    else parts.push({ thing, rows: [row] });
  }
  return [...parts.filter((part) => part.thing !== null), ...parts.filter((part) => part.thing === null)];
}

/** The address selects one change. On the list, unseen changes come first. */
function Group(props: { name: string; title: string; rows: ChangeRow[]; acts: RowActs; right: ComponentChildren; lead?: ComponentChildren }) {
  const selected = props.rows.find((row) => row.id === props.acts.opened);
  const rows = selected ? [selected] : [...props.rows.filter((row) => row.seen_ms === null), ...props.rows.filter((row) => row.seen_ms !== null)];
  const { visible: shown, pager } = usePagination(rows);
  return (
    <Section
      page="changed"
      name={props.name}
      title={selected ? "Change details" : props.title}
      fact={selected ? undefined : listFact(props.rows)}
      right={selected ? undefined : props.right}
    >
      {!selected && props.lead}
      <ul class="cl chl">
        {shown.length === 0 && (
          <li>
            <span class="none">Nothing here.</span>
          </li>
        )}
        {byThing(shown).map((part) => (
          <>
            <li class="grp" key={"g-" + (part.thing?.id ?? "")}>
              {part.thing === null ? (
                "Not under one Feature"
              ) : opensIt(part.thing) ? (
                <a href={part.thing.href}>
                  <b>{part.thing.id}</b> {part.thing.name}
                </a>
              ) : (
                <span>
                  <b>{part.thing.id}</b> {part.thing.name}
                </span>
              )}
            </li>
            {part.rows.map((row) => (
              <Row key={row.id} row={row} acts={props.acts} />
            ))}
          </>
        ))}
      </ul>
      {pager}
    </Section>
  );
}

function View(props: PageProps<Changed>) {
  const data = props.data;
  const frame = data.frame;
  const product = frame.banner?.product ?? null;
  const line = lineOf(props.route) ?? undefined;
  const thing = props.route.thing;
  const opened = openedOf(props.route);
  const [busy, setBusy] = useState<string | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const marking = useRef(new Set<string>());
  const [product_rows, management_rows] = [data.groups[0].changes, data.groups[1].changes];
  const openedRow = opened === null ? null : ([...product_rows, ...management_rows].find((row) => row.id === opened) ?? null);
  const tab = tabOn(data, props.route);
  // The page is left: the tab an unnamed address opened on is forgotten.
  useLayoutEffect(
    () => () => {
      unnamed = null;
    },
    [],
  );
  // The tab on view is named in every link of the page, the first too: the bare address may open the other.
  const here = tabHref(props.route.address, tab, "");

  async function act(name: string, what: () => Promise<unknown>): Promise<void> {
    if (busy !== null) return;
    setBusy(name);
    setRefusal(null);
    try {
      await what();
    } catch (error) {
      setRefusal(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(null);
      props.again();
    }
  }

  // A change he opens is one he has seen.
  const unseen = openedRow !== null && openedRow.seen_ms === null ? openedRow.id : null;
  useEffect(() => {
    if (unseen === null || product === null || marking.current.has(unseen)) return;
    marking.current.add(unseen);
    const body: SeenBody = { product: product.id, line, change: unseen };
    change<Marked>("seen", body).then(
      () => props.again(),
      (error: unknown) => setRefusal(error instanceof Error ? error.message : String(error)),
    );
  }, [unseen]);

  function vet(row: ChangeRow): void {
    if (product === null) return;
    const body: VettedBody = { product: product.id, line, change: row.id };
    if (row.vetted_ms !== null) body.undo = true;
    void act(row.id, () => change<Marked>("vetted", body));
  }

  function allSeen(): void {
    if (product === null) return;
    const body: SeenBody = { product: product.id, line };
    if (thing !== null) body.thing = thing;
    void act("seen", () => change<Marked>("seen", body));
  }

  const acts: RowActs = { zone: frame.zone, here, opened, data, busy, vet };
  const dev = data.dev;
  const allSeenButton =
    data.counts.not_seen > 0 ? (
      <button class="go allseen" type="button" disabled={busy !== null} onClick={allSeen}>
        {busy === "seen" ? "Marking…" : "Mark all as seen"}
      </button>
    ) : undefined;
  // What DEV serves, and that the list is of what the agents made: said inside the list's Section, at its head.
  // Nothing floats between the bar and the content.
  const devLine = (
    <div class="devline">
      <span class={dev.state === "not_known" ? "loud" : undefined} title={dev.short !== null ? "DEV serves the commit " + dev.short : undefined}>
        {devWords(dev, frame.zone)}
      </span>
      <span class="only" title="A commit made by hand, outside Provost's runs, is not in this list.">
        Listed here: what the agents made.
      </span>
      {dev.state === "no_dev" && product !== null && (
        <span class="r">
          <a class="go btn sm" href={pageUnder(product.href, "configure?tab=stands") + "#dev"}>
            Set DEV address
          </a>
        </span>
      )}
    </div>
  );
  return (
    <>
      {thing !== null && product !== null && (
        <div class="chips">
          <a class="chip" href={pageUnder(product.href, "changed")}>
            All of {product.name}
          </a>
          <span class="chip on">{thing}</span>
        </div>
      )}
      {refusal !== null && (
        <p class="err page" role="alert">
          Provost did not take it: {refusal}
        </p>
      )}
      {opened !== null && openedRow === null && <p class="fine made">The change {opened} is not among those listed here.</p>}
      {tab === "product" ? (
        <Group key="product" name="on-dev" title="What you would see on DEV" rows={product_rows} acts={acts} right={allSeenButton} lead={devLine} />
      ) : (
        <Group key="management" name="the-plan" title="The documents and the plan" rows={management_rows} acts={acts} right={allSeenButton} lead={devLine} />
      )}
    </>
  );
}

/** What the navigation bar holds: the two tabs, each naming itself, followed with no change open. */
function nav(data: Changed, route: Route): NavDef {
  // A tab is followed with no change open: what was open on the other tab is not on this one.
  return { tabs: TABS, named: true, address: addressWith(tabHref(route.address, tabOn(data, route), ""), null) };
}

/**
 * Whether "See it on DEV" has anything to draw here: the variation in view has a DEV of its own at his word (up, or
 * said not to be, with the way to put it there), or the line has a DEV address. The same condition as `SeeOnDev`'s.
 */
export function devToSee(data: Changed): boolean {
  const view = data.frame.in_view;
  if (view !== null && !view.main && view.dev.his) return true;
  return data.dev.address !== null;
}

export const page: PageDef<Changed> = {
  read: (route) => read<Changed>("changed", { product: route.product, line: lineOf(route), thing: route.thing, change: openedOf(route) }),
  frame: (data) => data.frame,
  nav,
  // The Menu's entry of this place: "See it on DEV", when there is a DEV to see. The Menu closes once the tab is on its way, and stays open on a refusal, with its words.
  menu: (data, route, at) => {
    const product = data.frame.banner?.product ?? null;
    if (product === null || !devToSee(data)) return null;
    return <SeeOnDev product={product.id} line={lineOf(route)} dev={data.dev} view={data.frame.in_view} quiet={true} done={at.close} />;
  },
  View,
};
