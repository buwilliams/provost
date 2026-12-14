import { useContext, useLayoutEffect, useState } from "preact/hooks";
import { read } from "../api";
import type { AskRow, Needs, ThingLink } from "../api";
import { lineName, lineOf, lineWords } from "../frame/page";
import { recordWords } from "../format";
import { devUp } from "../parts/changes";
import { Collection } from "../parts/Collection";
import { reviewSummary } from "../parts/Attempts";
import { questionPreview } from "../parts/question";
import { Settled } from "../parts/Section";
import { TO_CONFIRM, pageUnder, reviewingRuns } from "../router";
import type { Route } from "../router";
import "../parts/parts.css";
import { RepeatedWork } from "./RepeatedWork";
import "./needs.css";
import "./sectioned.css";

const priority = ["Holding up work", "Review", "Can wait", "To confirm", "For later", "Dismissed"] as const;

interface Item {
  key: string;
  question: string;
  review?: string;
  scope: string;
  impact: (typeof priority)[number];
  href: string;
  // Different variations of the same record share a comparison page.
  variation?: number;
}

function where(thing: ThingLink | null, product: string): string {
  if (thing === null) return product;
  return thing.kind === "product" ? thing.name : thing.id + " · " + thing.name;
}

/** Include every reviewable record without changing the kernel's count of open questions. */
function items({ asks, vet, frame }: Needs): Item[] {
  const name = frame.banner?.product.name ?? "the Product";
  function question(row: AskRow, impact: Item["impact"]): Item {
    const scope = [where(row.thing, name), lineWords(row.line, frame)].filter(Boolean).join(" · ");
    return { key: row.id, question: row.question, review: row.attempt_review && reviewSummary(row.attempt_review), scope, impact, href: row.href };
  }
  const rows: Item[] = [];
  for (const row of asks) {
    switch (row.state) {
      case "open":
        rows.push(question(row, row.holds ? "Holding up work" : "Can wait"));
        break;
      case "parked":
        rows.push(question(row, "For later"));
        break;
      case "dismissed":
        rows.push(question(row, "Dismissed"));
        break;
    }
  }
  const evidence = frame.banner?.needs.thrashing;
  if (evidence) rows.push({ key: "Runs", question: "Agents are repeating work without making progress.", scope: name, impact: "Review", href: evidence });
  if (vet.brought) rows.push({ key: "Product", question: "Confirm what Provost made of " + name, scope: name, impact: "To confirm", href: vet.brought.href });
  for (const row of vet.defaults) rows.push(question(row, "To confirm"));
  for (const { line, thing, href } of vet.variations) {
    rows.push({
      key: line.letter ? "Variation " + line.letter : "Line " + line.n,
      question: (devUp(line) ? "" : "Not on DEV · ") + (line.words || "Review " + lineName(line)),
      scope: where(thing, name),
      impact: "To confirm",
      href,
      variation: line.n,
    });
  }
  return rows;
}

export function NeedsTab(props: { data: Needs; route: Route; again: () => void }) {
  if (reviewingRuns(props.route)) return <RepeatedWork data={props.data} route={props.route} />;
  return <Queue {...props} />;
}

function Queue(props: { data: Needs; route: Route }) {
  const { frame } = props.data;
  const banner = frame.banner;
  const record = banner && recordWords(banner.record, frame.zone);
  const rows = items(props.data);
  // Preserve old confirmation links, including when the tab is already open.
  const settled = useContext(Settled);
  const [confirmationLink, setConfirmationLink] = useState(0);
  useLayoutEffect(() => {
    if (!settled || location.hash !== "#" + TO_CONFIRM) return;
    setConfirmationLink((n) => n + 1);
    history.replaceState(history.state, "", location.pathname + location.search);
  });
  return (
    <div class="needs">
      <div class="overviewHead">
        <h1>Needs you</h1>
      </div>
      {record?.loud && banner && (
        <p class="err recalert" role="alert">
          {record.text}{" "}
          <a class="go" href={pageUnder(banner.product.href, "history")}>
            {banner.record.state === "remote_moved" ? "See both ends and rule which stands" : "See the record's history"}
          </a>
        </p>
      )}
      {rows.length === 0 ? (
        <p class="fine none">Nothing pending.</p>
      ) : (
        <Collection
          key={confirmationLink}
          name="Needs you"
          tableClass="requests"
          rows={rows}
          href={(r) => r.href}
          rowKey={(r) => (r.variation === undefined ? r.href : "variation-" + r.variation)}
          initial={3}
          columns={[
            { title: "Key", value: (r) => r.key },
            {
              title: "Question",
              value: (r) => r.key + " " + r.question,
              sortValue: (r) => r.question,
              display: (r) => <>{questionPreview(r.question)}{r.review && <small>{r.review}</small>}</>,
              filter: "search",
              filterLabel: "questions",
            },
            { title: "Scope", value: (r) => r.scope, filter: true },
            {
              title: "Impact",
              value: (r) => r.impact,
              sortValue: (r) => priority.indexOf(r.impact),
              filter: true,
              filterLabel: "impacts",
              initialFilter: confirmationLink ? "To confirm" : "",
            },
          ]}
        />
      )}
    </div>
  );
}

export function readNeeds(route: Route): Promise<Needs> {
  return read<Needs>("needs", { product: route.product, line: lineOf(route) });
}
