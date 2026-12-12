// An Outcome, one focus at a time, by its three tabs: the Outcome itself (its variations with the one in view, and
// its document), its Features grouped by Release, and what ran for them. "Halt what runs here" is in the one Menu.
// The tabs and the variations are in the frame's navigation bar; every part of a tab is a Section that folds.
// Where the Outcome stands is three short words over its title, not a sentence under it.

import { Collection } from "../parts/Collection";
import { read } from "../api";
import type { FeatureRow, Id, OutcomeRow, PlaceAt } from "../api";
import { lineOf } from "../frame/page";
import type { MenuAt, NavDef, PageDef, PageProps } from "../frame/page";
import { DocSection } from "../parts/Doc";
import { Head, historyHref, HereLinks, tabOf } from "../parts/head";
import { LineTag, ThisVariation, hasThisVariation, ownInView } from "../parts/lines";
import { useNew } from "../parts/NewThing";
import { FeatureHead, FeatureLine, ofWords } from "../parts/rows";
import { RunsCard } from "../parts/runs";
import { Section } from "../parts/Section";
import { HaltMany } from "../parts/work";
import { pageUnder, withLine } from "../router";
import type { Route } from "../router";

type At = PlaceAt<"outcome">;

/** The tabs of an Outcome, the first first. */
const TABS = ["outcome", "features", "runs"] as const;

const TEST: Record<OutcomeRow["test"], string> = {
  passed: "its acceptance test passed",
  failed: "its acceptance test failed",
  none: "no acceptance test yet",
};

/** The rule, said on hover over where the Outcome stands. */
const ACHIEVED = "An Outcome is achieved when every Feature is done and each acceptance test passed.";

/** Where it stands, in the small line over its title: "Outcome · not achieved yet · no acceptance test yet". How many Features are done is the fact of its Features tab. */
function kindOf(row: OutcomeRow): string {
  return "Outcome \u00b7 " + (row.achieved ? "achieved" : "not achieved yet") + " \u00b7 " + TEST[row.test];
}

interface Group {
  release: Id | null;
  rows: FeatureRow[];
}

function numberOf(id: Id): number {
  return Number(id.split("-")[1] ?? 0);
}

/** The Features by their Release, Releases in the order of their numbers; those in no Release come last. */
export function byRelease(rows: FeatureRow[]): Group[] {
  const groups: Group[] = [];
  for (const row of rows) {
    const group = groups.find((g) => g.release === row.release);
    if (group) group.rows.push(row);
    else groups.push({ release: row.release, rows: [row] });
  }
  return groups.sort((a, b) => {
    if (a.release === null) return b.release === null ? 0 : 1;
    if (b.release === null) return -1;
    return numberOf(a.release) - numberOf(b.release);
  });
}

function View(props: PageProps<At>) {
  const { frame, page } = props.data;
  const tab = tabOf(props.route.address, TABS);
  const product = frame.banner?.product ?? null;
  const needsHref = frame.banner?.needs.href ?? null;
  const locked = frame.banner?.record.read_only ?? false;
  const show = { release: true };
  const add = useNew({ product: product?.id ?? null, productName: product?.name ?? "", kind: "feature", parent: { outcome: page.thing.id }, locked, again: props.again });
  return (
    <>
      <Head
        kind={<span title={ACHIEVED}>{page.acceptance && page.thing.test === "none" ? "Outcome · not achieved yet · acceptance unverified" : kindOf(page.thing)}</span>}
        id={page.thing.id}
        name={page.thing.name}
        tag={<LineTag line={ownInView(page.lines)} />}
      />
      {tab === "outcome" && (
        <>
          <section class="evidence">
            <h2>{page.thing.achieved ? "Achieved" : page.thing.test === "failed" ? "Missed" : page.thing.test === "passed" ? "Work remaining" : "Unverified"}</h2>
            {page.acceptance && (
              <p class="one">
                <b>Latest evidence</b> · {page.acceptance.name}
              </p>
            )}
            <p>{ofWords(page.thing.features_done, page.thing.features_total)} Features completed.</p>
            {product && (
              <div class="tools">
                {page.thing.needs > 0 && needsHref && (
                  <a class="btn" href={needsHref}>
                    Needs you ({page.thing.needs})
                  </a>
                )}
                <a class="btn" href={historyHref(frame, page.thing.id) ?? undefined}>
                  View activity
                </a>
                {!locked && (
                  <a class="btn" href={pageUnder(product.href, "outside")}>
                    Add evidence
                  </a>
                )}
              </div>
            )}
          </section>
          <ThisVariation page="outcome" frame={frame} lines={page.lines} locked={locked} again={props.again} first />
          {product !== null && (
            <DocSection
              page="outcome"
              name="document"
              title="Specification"
              first={!hasThisVariation(frame, page.lines)}
              product={product.id}
              doc={page.doc}
              line={lineOf(props.route)}
              zone={frame.zone}
              edit={!locked}
              again={props.again}
            />
          )}
          {page.features.length > 0 && (
            <div class="related">
              <h2>Features</h2>
              <Collection
                name="Features"
                rows={page.features}
                href={(f) => f.href}
                columns={[
                  { title: "Key", value: (f) => f.id },
                  { title: "Feature", value: (f) => f.name },
                  { title: "Release", value: (f) => f.release ?? "Unscheduled" },
                  { title: "Status", value: (f) => f.status },
                ]}
              />
            </div>
          )}
        </>
      )}
      {tab === "features" && (
        <Section
          page="outcome"
          name="features"
          title="Features"
          fact={ofWords(page.thing.features_done, page.thing.features_total) + " done \u00b7 by Release"}
          right={add.button}
          first
        >
          {add.form}
          {page.features.length === 0 ? (
            <p class="fine">This Outcome has no Feature yet.</p>
          ) : (
            <table class="feas">
              <FeatureHead show={show} />
              {byRelease(page.features).map((group) => (
                <tbody key={group.release ?? "none"} class="group">
                  {group.release !== null && product !== null ? (
                    <tr class="grp lk">
                      <td colspan={5}>
                        <a href={withLine(pageUnder(product.href, "r/" + group.release), { v: lineOf(props.route) })}>
                          In {group.release} &middot; {group.rows.length} of this Outcome's Features
                        </a>
                      </td>
                      <td class="ch">&rsaquo;</td>
                    </tr>
                  ) : (
                    <tr class="grp off">
                      <td colspan={6}>In no Release &middot; {group.rows.length} of this Outcome's Features</td>
                    </tr>
                  )}
                  {group.rows.map((row) => (
                    <FeatureLine key={row.id} row={row} show={show} zone={frame.zone} needsHref={needsHref} />
                  ))}
                </tbody>
              ))}
            </table>
          )}
        </Section>
      )}
      {tab === "runs" && product !== null && (
        <Section page="outcome" name="runs" title="Runs" fact={"of " + page.thing.id + ", newest first"} first>
          <RunsCard bare product={product.id} line={lineOf(props.route)} thing={page.thing.id} stamp={props.data} now={frame.now_ms} zone={frame.zone} again={props.again} />
        </Section>
      )}
    </>
  );
}

/** The Menu's entries about the Outcome, under "Here"; "Halt what runs here" while anything of the Product runs, as it stood on the page. */
function menu(data: At, _route: Route, at: MenuAt) {
  const { frame, page } = data;
  const banner = frame.banner;
  return (
    <>
      <HereLinks frame={frame} needs={page.thing.needs} thing={page.thing.id} close={at.close} />
      {banner !== null && banner.product.running > 0 && (
        <HaltMany
          product={banner.product.id}
          under={page.thing.id}
          label="Halt what runs here"
          title="Stop every agent under this Outcome now; the rest of the Product goes on"
          again={() => {
            at.again();
            at.close();
          }}
        />
      )}
    </>
  );
}

export const page: PageDef<At> = {
  read: (route) => read<At>("place", { product: route.product, thing: route.thing, line: lineOf(route) }),
  frame: (data) => data.frame,
  // The Runs tab lists no thing one stop down: its rows are runs, read by the card itself.
  first: (data, route) => (route && tabOf(route.address, TABS) === "runs" ? null : (data.page.features[0]?.href ?? null)),
  menu,
  nav: (data): NavDef => ({
    tabs: [
      { key: "outcome", label: "Outcome" },
      { key: "features", label: "Features" },
      { key: "runs", label: "Runs" },
    ],
    lines: { lines: data.page.lines, of: data.page.thing.id, locked: data.frame.banner?.record.read_only ?? false },
  }),
  View,
};
