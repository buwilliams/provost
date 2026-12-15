// An Outcome, one focus at a time, by its three tabs: the Outcome itself (its variations with the one in view, and
// its document), its Features grouped by Release, and what ran for them.
// The frame provides the navigation tabs.
// Where the Outcome stands is three short words over its title, not a sentence under it.

import { Sources } from "../parts/Sources";
import { workColumn, WorkControl } from "../parts/work";
import { useAttempts } from "../parts/Attempts";
import { Collection } from "../parts/Collection";
import { read } from "../api";
import type { AcceptanceCheck, FeatureRow, Id, OutcomeRow, PlaceAt } from "../api";
import { stampOf } from "../format";
import { useWordsAt } from "../frame/about";
import { lineOf } from "../frame/page";
import type { MenuAt, NavDef, PageDef, PageProps } from "../frame/page";
import { DocSection } from "../parts/Doc";
import { Head, historyHref, HereLinks, tabOf } from "../parts/head";
import { LineTag, ThisVariation, ownInView } from "../parts/lines";
import { useNew } from "../parts/NewThing";
import { FeatureHead, FeatureLine, ofWords } from "../parts/rows";
import { RunsCard } from "../parts/runs";
import { Section } from "../parts/Section";
import { openTalk } from "../parts/tell";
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
const ACHIEVED = "Achievement requires a passing acceptance check and completion of every linked Feature that has not been dropped.";

/** Where it stands, in the small line over its title: "not achieved yet · no acceptance test yet". How many Features are done is the fact of its Features tab. */
function kindOf(row: OutcomeRow): string {
  return (row.achieved ? "achieved" : "not achieved yet") + " \u00b7 " + TEST[row.test];
}

function Acceptance({ check, zone }: { check: AcceptanceCheck; zone: string }) {
  const { passed_count, failed_count, not_measured } = check;
  return (
    <div class="acceptance">
      <p><b>Latest acceptance check</b> · {check.name}</p>
      {passed_count != null && failed_count != null && not_measured != null && (
        <p>
          {check.complete === false && <b>Partial check · </b>}
          {passed_count} passed · {failed_count} failed · {not_measured} unmeasured
        </p>
      )}
      <p class="fine">
        {check.id} · {check.by} · {stampOf(check.at_ms, zone)}
        {check.bar && " · " + check.bar.toUpperCase()}
        {check.commit ? <> · commit <code title={check.commit}>{check.commit.slice(0, 9)}</code></> : check.complete != null && " · No commit recorded"}
      </p>
    </div>
  );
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
  const intent = page.intent?.trim();
  const picked = useWordsAt();
  const tab = tabOf(props.route.address, TABS);
  const product = frame.banner?.product ?? null;
  const needsHref = frame.banner?.needs.href ?? null;
  const locked = frame.banner?.record.read_only ?? false;
  const attempts = useAttempts();
  const work = product ? { product: product.id, line: lineOf(props.route), locked, again: props.again } : undefined;
  const show = { release: true, work };
  const add = useNew({ line: lineOf(props.route), product: product?.id ?? null, productName: product?.name ?? "", kind: "feature", parent: { outcome: page.thing.id }, locked, again: props.again });
  return (
    <>
      <Head
        right={page.control && product ? <WorkControl key={page.thing.id} control={page.control} product={product.id} thing={page.thing.id} line={lineOf(props.route)} locked={locked} again={props.again} /> : undefined}
        kind={<span title={ACHIEVED}>{page.acceptance && page.thing.test === "none" ? "not achieved yet · acceptance unverified" : kindOf(page.thing)}</span>}
        name={page.thing.name}
        tag={<LineTag line={ownInView(page.lines)} />}
      >
        <Sources {...props} />
      </Head>
      {tab === "outcome" && (
        <>
          <section class="evidence">
            {intent && intent !== page.thing.name.trim() && <p class="purpose"><b>What you wanted</b> · {intent}</p>}
            <h2>{page.thing.achieved ? "Achieved" : page.thing.test === "passed" ? "Features incomplete" : page.thing.test === "failed" ? "Missed" : "Unverified"}</h2>
            {page.acceptance && <Acceptance check={page.acceptance} zone={frame.zone} />}
            {page.thing.features_total > 0 && <p>{ofWords(page.thing.features_done, page.thing.features_total)} Features completed.</p>}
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
                {page.acceptance?.run && (
                  <a class="btn" href={pageUnder(product.href, "run/" + encodeURIComponent(page.acceptance.run))}>
                    Open {page.acceptance.run}
                  </a>
                )}
                {!locked && (
                  <button class="btn" type="button" title="Open the Provost Agent for this Outcome" onClick={() => {
                    picked?.back();
                    openTalk();
                  }}>
                    Add evidence
                  </button>
                )}
              </div>
            )}
          </section>
          <ThisVariation page="outcome" frame={frame} lines={page.lines} locked={locked} again={props.again} />
          {product !== null && (
            <DocSection
              page="outcome"
              name="document"
              title="Specification"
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
                  attempts.column,
                  ...(work ? [workColumn(work)] : []),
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
          fact={page.thing.features_total ? ofWords(page.thing.features_done, page.thing.features_total) + " done · by Release" : undefined}
          right={add.button}
        >
          {add.form}
          {page.features.length === 0 ? (
            <p class="fine">No Features are linked to this Outcome.</p>
          ) : (
            <table class="feas">
              <FeatureHead attempts={attempts} show={show} />
              {byRelease(page.features).map((group) => (
                <tbody key={group.release ?? "none"} class="group">
                  {group.release !== null && product !== null ? (
                    <tr class="grp lk">
                      <td colspan={work ? 7 : 6}>
                        <a href={withLine(pageUnder(product.href, "r/" + group.release), { v: lineOf(props.route) })}>
                          In {group.release} &middot; {group.rows.length} of this Outcome's Features
                        </a>
                      </td>
                      <td class="ch">&rsaquo;</td>
                    </tr>
                  ) : (
                    <tr class="grp off">
                      <td colspan={work ? 8 : 7}>In no Release &middot; {group.rows.length} of this Outcome's Features</td>
                    </tr>
                  )}
                  {attempts.sorted(group.rows).map((row) => (
                    <FeatureLine attempts={attempts} key={row.id} row={row} show={show} zone={frame.zone} needsHref={needsHref} />
                  ))}
                </tbody>
              ))}
            </table>
          )}
        </Section>
      )}
      {tab === "runs" && product !== null && (
        <Section page="outcome" name="runs" title="Runs" fact={"of " + page.thing.id + ", newest first"}>
          <RunsCard bare product={product.id} line={lineOf(props.route)} thing={page.thing.id} stamp={props.data} now={frame.now_ms} zone={frame.zone} again={props.again} />
        </Section>
      )}
    </>
  );
}

/** Actions for this Outcome and its related records. */
function menu(data: At, _route: Route, at: MenuAt) {
  const { frame, page } = data;
  return <HereLinks frame={frame} needs={page.thing.needs} thing={page.thing.id} close={at.close} />;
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
