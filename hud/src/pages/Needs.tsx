// What needs him at one Product: the one list he works through, as Sections: what pauses the work first, then what
// pauses nothing, then what he put off; a row opens its detail. On a tab of its own, second and not counted: "Yours
// to confirm", the choices that ran on a default and the changes he has not seen. The two tabs are in the navigation
// bar. A record that takes no change is said in one line at the head of the first tab (item 263).

import { useState } from "preact/hooks";
import { change, read } from "../api";
import type { AskRow, Frame, Needs } from "../api";
import type { PageDef, PageProps, Tab } from "../frame/page";
import { lineName, lineOf, lineWords } from "../frame/page";
import { devUp } from "../parts/changes";
import { recordWords } from "../format";
import { tabHref, tabOf } from "../parts/head";
import { Section } from "../parts/Section";
import { pageUnder } from "../router";
import "../parts/parts.css";
import "./needs.css";
import "./sectioned.css";

/** Where an ask is: the thing it was raised at, by its number and name; the Product by its name. */
export function whereOf(row: AskRow, product: string | null): string {
  if (row.thing === null) return product ?? "the Product";
  return row.thing.kind === "product" ? row.thing.name : row.thing.id + " · " + row.thing.name;
}

/** The one line under a row's question: what it means, else what happens if he says nothing. */
function under(row: AskRow): string | null {
  if (row.state === "parked") return row.means ?? "Put off by you.";
  if (row.means !== null) return row.means;
  return row.default !== null ? "If you say nothing: " + row.default : null;
}

function Row(props: { row: AskRow; n: number; product: string | null; frame: Frame }) {
  const row = props.row;
  const small = under(row);
  return (
    <li>
      <a class={row.holds && row.state === "open" ? "nr hold" : "nr"} href={row.href} title={"Open " + row.id}>
        <span class="n">{props.n}</span>
        <span class="w">
          <b>{row.question}</b>
          {small !== null && <small>{small}</small>}
        </span>
        <span class="pl">
          {whereOf(row, props.product)}
          {lineWords(row.line, props.frame) !== null && " · " + lineWords(row.line, props.frame)}
        </span>
        <span class="ch">&rsaquo;</span>
      </a>
    </li>
  );
}

/** One group of the list, as a Section: its name and how many; closed, only that line. A group with no row is not drawn. */
function Group(props: { name: string; title: string; words: string; rows: AskRow[]; from: number; product: string | null; frame: Frame; first: boolean; loud?: boolean }) {
  if (props.rows.length === 0) return null;
  return (
    <Section page="needs" name={props.name} title={props.title} fact={props.rows.length} loud={props.loud} first={props.first}>
      <div class="nl" title={props.words}>
        <ol>
          {props.rows.map((row, i) => (
            <Row key={row.id} row={row} n={props.from + i} product={props.product} frame={props.frame} />
          ))}
        </ol>
      </div>
    </Section>
  );
}

/** What "Yours to confirm" says after its name, from what the kernel listed there. */
function vetFact(defaults: number, others: number): string {
  // What is listed under it besides the choices: what Provost made of the Product, and variations ready to check.
  const more = others > 0 ? others + " more to confirm" : "";
  if (defaults === 0) return others > 0 ? others + " to confirm" : "no choice is left to confirm";
  return defaults + (defaults === 1 ? " choice ran on its default" : " choices ran on a default") + (more !== "" ? " \u00b7 " + more : "");
}

/** The page's tabs: the one ordered list first; what is his to vet beside it. */
const TABS: readonly [Tab, ...Tab[]] = [
  { key: "needs", label: "Needs you" },
  { key: "vet", label: "Yours to confirm" },
];

function View(props: PageProps<Needs>) {
  const { frame, asks, vet } = props.data;
  const [busy, setBusy] = useState<string | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const banner = frame.banner;
  const product = banner?.product ?? null;
  const name = product?.name ?? null;
  const holds = asks.filter((row) => row.state === "open" && row.holds);
  const waits = asks.filter((row) => row.state === "open" && !row.holds);
  const parked = asks.filter((row) => row.state === "parked");
  const changes = vet.changes;
  const tab = tabOf(props.route.address, ["needs", "vet"]);

  /** "Keep": the default it ran on is his now; the row leaves the list. */
  async function keep(row: AskRow): Promise<void> {
    if (busy !== null || product === null) return;
    setBusy(row.id);
    setRefusal(null);
    try {
      await change("vetted", { product: product.id, line: lineOf(props.route) ?? undefined, ask: row.id });
    } catch (error) {
      setRefusal(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(null);
      props.again();
    }
  }

  // A record that takes no change is trouble: it is said here, at the head of what needs him, in the record's own words.
  const record = banner !== null && banner !== undefined ? recordWords(banner.record, frame.zone) : null;

  return (
    <>
      <div class="needs">
        {tab === "needs" && record !== null && record.loud && product !== null && (
          <p class="err recalert" role="alert">
            {record.text}{" "}
            <a class="go" href={pageUnder(product.href, "history")}>
              {banner?.record.state === "remote_moved" ? "See both ends and rule which stands" : "See the record's history"}
            </a>
          </p>
        )}
        {tab === "needs" && asks.length === 0 && vet.brought === null && (
          <p class="fine none">
            Nothing is in this list. What ran on a default, and what changed, is under <a href={tabHref(props.route.address, "vet", "needs")}>Yours to confirm</a>.
          </p>
        )}
        {tab === "needs" && (
          <>
            <Group frame={frame} name="pauses-work" title="Pauses work" words="The work on each is paused until you answer." rows={holds} from={1} product={name} first={true} loud={true} />
            <Group frame={frame} name="pauses-nothing" title="Pauses nothing" words="The work goes on without them." rows={waits} from={holds.length + 1} product={name} first={holds.length === 0} />
            <Group frame={frame} name="for-later" title="For later" words="Put off by you; they pause nothing." rows={parked} from={holds.length + waits.length + 1} product={name} first={holds.length + waits.length === 0} />
            {/* What Provost made of the Product is his to confirm: the banner says "1 to confirm" in Needs you, so it is on this list. */}
            {vet.brought !== null && (
              <Section page="needs" name="to-confirm" title="To confirm" fact={<span title="It pauses nothing.">what Provost made of {name ?? "it"}</span>} first={asks.length === 0}>
                <div class="nl tovet">
                  <ul>
                    <li>
                      <a class="vr brought" href={vet.brought.href} title="Read what Provost made of it, and say if it reads right">
                        <b>Brought in</b>
                        <span class="qn">Confirm what Provost made of {name ?? "it"}</span>
                        <span class="df">Its Outcomes, Releases, Features, Tasks and documents. It pauses nothing.</span>
                        <span class="fe"></span>
                        <span class="ch">&rsaquo;</span>
                      </a>
                    </li>
                  </ul>
                </div>
              </Section>
            )}
          </>
        )}
        {tab === "vet" && (
        <Section page="needs" name="yours-to-confirm" title="Yours to confirm" fact={vetFact(vet.defaults.length, (vet.brought !== null ? 1 : 0) + vet.variations.length)} first>
          <div class="nl tovet" title="Second to what needs you, and not counted there.">
            <ul>
              {vet.defaults.map((row) => (
                <li key={row.id}>
                  <div class="vr pick">
                    <b>{row.id}</b>
                    <span class="qn">
                      <a href={row.href}>{row.question}</a>
                    </span>
                    <span class="df">Default: {row.default ?? "none was given"}</span>
                    <span class="fe">{row.thing !== null && row.thing.kind !== "product" ? row.thing.id : ""}</span>
                    <span class="acts">
                      <button type="button" disabled={busy !== null} title="The default stands, as yours" onClick={() => void keep(row)}>
                        {busy === row.id ? "Keeping…" : "Keep"}
                      </button>
                      <a href={row.href} title="Open it, and say what it should be">
                        Reverse
                      </a>
                    </span>
                  </div>
                </li>
              ))}
              {vet.brought !== null && (
                <li>
                  <a class="vr brought" href={vet.brought.href} title="Read what Provost made of it, and say if it reads right">
                    <b>Brought in</b>
                    <span class="qn">Confirm what Provost made of {frame.banner?.product.name ?? "it"}</span>
                    <span class="df">Its Outcomes, Releases, Features, Tasks and documents. It pauses nothing.</span>
                    <span class="fe"></span>
                    <span class="ch">&rsaquo;</span>
                  </a>
                </li>
              )}
              {vet.variations.map((row) => (
                <li key={row.line.n}>
                  <a class="vr" href={row.href} data-variation={row.line.n} title="Set it side by side with the other lines">
                    <b>Variations</b>
                    <span class="qn">
                      {row.thing.kind === "product" ? row.thing.name : row.thing.id + " · " + row.thing.name} &middot; {lineName(row.line)}: ready for you to check
                      {!devUp(row.line) && <span class="nd"> &middot; where it stands: not on DEV</span>}
                    </span>
                    <span class="df">{row.line.words !== null ? "It tries: " + row.line.words : ""}</span>
                    <span class="fe">{row.thing.kind === "product" ? "" : row.thing.id}</span>
                    <span class="ch">&rsaquo;</span>
                  </a>
                </li>
              ))}
              <li>
                <a class="vr" href={changes.href}>
                  <b>Changes</b>
                  <span class="qn">{changes.not_seen === 0 ? "No change you have not seen" : changes.not_seen === 1 ? "1 change you have not seen" : changes.not_seen + " changes you have not seen"}</span>
                  <span class="df">{changes.not_vetted === 0 ? "all confirmed" : changes.not_vetted + " not confirmed by you"}</span>
                  <span class="fe"></span>
                  <span class="ch">&rsaquo;</span>
                </a>
              </li>
            </ul>
          </div>
        </Section>
        )}
        {refusal !== null && (
          <p class="err" role="alert">
            Provost did not take it: {refusal}
          </p>
        )}
      </div>
    </>
  );
}

export const page: PageDef<Needs> = {
  read: (route) => read<Needs>("needs", { product: route.product, line: lineOf(route) }),
  frame: (data) => data.frame,
  nav: () => ({ tabs: TABS }),
  View,
};
