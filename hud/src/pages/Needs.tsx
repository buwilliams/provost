import { useContext, useLayoutEffect, useState } from "preact/hooks";
import { read } from "../api";
import type { AskRow, Needs, ThingLink } from "../api";
import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { lineName, lineOf, lineWords } from "../frame/page";
import { recordWords } from "../format";
import { devUp } from "../parts/changes";
import { Collection } from "../parts/Collection";
import { reviewSummary } from "../parts/Attempts";
import { questionPreview } from "../parts/question";
import { Settled } from "../parts/Section";
import { TO_CONFIRM, pageUnder, productTab, replace, reviewingRuns } from "../router";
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

const owners = { user: "You", provost: "Provost", agent: "Agent" };

export function Assignments({ data, mine = false }: { data: Needs; mine?: boolean }) {
  const rail = useContext(InDetailsRail);
  const [closed, setClosed] = useState(false);
  const [level, setLevel] = useState("");
  const available = (data.assignments ?? []).filter(row => !mine || row.assignee === "user");
  const done = (state: string) => state === "finished" || state === "dropped";
  const rows = available.filter(row => (closed || !done(row.state)) && (!level ||
    (level === "product" ? row.links.every(t => t.kind === "product") : row.links.some(t => t.kind === level))));
  const reviews = new Map(data.asks.map(a => [a.id, a.attempt_review]));
  const empty = mine ? "Nothing pending." : level ? "No matching Tasks." : "No open Tasks.";
  const controls = !mine && <>
    <select class="in" aria-label="Linked level" value={level} onChange={e => setLevel(e.currentTarget.value)}>
      <option value="">All levels</option>
      {["Product","Outcome","Release","Feature"].map(name => <option value={name.toLowerCase()}>{name}</option>)}
    </select>
    {available.some(row => done(row.state)) && <label class="fine">
      <input type="checkbox" checked={closed} onChange={e => setClosed(e.currentTarget.checked)} /> Include finished and dropped Tasks
    </label>}
  </>;
  return <div class="assignments">
    {!rail && controls}
    {!rows.length && (!rail || !available.length) ? <p class="fine none">{empty}</p> :
      <Collection name={mine ? "Needs you" : "Tasks"} rows={rows} rowKey={r => r.key} href={r => r.href} initial={-1}
        controls={rail && controls} empty={empty}
        railRow={r => {
          const review = reviews.get(r.key);
          const status = r.state === "holding" ? "Holding up work" : r.state;
          const scope = r.links.find(link => link.kind !== "product" && link.id !== r.key);
          return <DetailRow label={questionPreview(r.action)} href={r.href} attention={r.state === "holding"}
            note={[r.key, !mine && owners[r.assignee], scope?.id, status, review && reviewSummary(review)].filter(Boolean).join(" · ")} />;
        }}
        columns={[
          { title: "Key", preview: "note", value: r => r.key },
          { title: "Task", preview: "title", filter: "search", filterLabel: "tasks and links", value: r => [r.key, r.action, ...r.links.flatMap(t => [t.id,t.name])].join(" "),
            sortValue: r => r.action, display: r => {
              const review = reviews.get(r.key);
              return <>{questionPreview(r.action)}{review && <small>{reviewSummary(review)}</small>}</>;
            } },
          { title: "Assignee", value: r => owners[r.assignee], filter: !mine,
            action: r => r.run && <a class="taskRun" href={r.run.href}>{r.run.id}</a> },
          { title: "Linked to", value: r => r.links.map(t => t.kind + " " + t.id + " " + t.name).join(" "),
            display: r => r.links.length ? "" : r.scope,
            action: r => <span class="taskLinks">{r.links.filter(t => r.links.length === 1 || t.kind !== "product").map(t =>
              <a key={t.id} href={t.href} title={t.name}>{t.kind === "product" ? "Product" : t.id}</a>)}</span> },
          { title: "State", preview: "note", filter: true, value: r => r.state === "holding" ? "Holding up work" : r.state },
        ]} />}
  </div>;
}

function Queue(props: { data: Needs; route: Route }) {
  const rail = useContext(InDetailsRail);
  const { frame } = props.data;
  const banner = frame.banner;
  const record = banner && recordWords(banner.record, frame.zone);
  const current = props.data.assignments !== undefined;
  const review = new URLSearchParams(props.route.address.split("?")[1]).get("review");
  const queue = productTab(props.route.address, "needs");
  const rows = items(props.data).filter(r => !current || (r.key !== "Product" && ["For later", "Dismissed", "To confirm"].includes(r.impact)));
  const [earlier, setEarlier] = useState(false);
  // Preserve old confirmation links, including when the tab is already open.
  const settled = useContext(Settled);
  const [confirmationLink, setConfirmationLink] = useState(0);
  useLayoutEffect(() => {
    if (!settled || location.hash !== "#" + TO_CONFIRM) return;
    if (rail) {
      replace(queue + "&review=confirm");
      return;
    }
    setEarlier(true);
    setConfirmationLink((n) => n + 1);
    history.replaceState(history.state, "", location.pathname + location.search);
  });
  const confirming = rail ? review === "confirm" : !!confirmationLink;
  const reviews = rows.length === 0 ? (
        <p class="fine none">Nothing pending.</p>
      ) : (
        <Collection
          key={rail ? review : confirmationLink}
          name={current ? "Optional reviews" : "Needs you"}
          tableClass="requests"
          rows={rows}
          href={(r) => r.href}
          rowKey={(r) => (r.variation === undefined ? r.href : "variation-" + r.variation)}
          railRow={r => <DetailRow label={questionPreview(r.question)} attention={r.impact === "Holding up work"}
            note={[r.key, r.impact, r.review || r.scope].filter(Boolean).join(" · ")}
            href={r.variation === undefined ? r.href : r.href + (r.href.includes("?") ? "&" : "?") + "variation=" + r.variation} />}
          initial={3}
          columns={[
            { title: "Key", preview: "note", value: (r) => r.key },
            {
              title: "Question", preview: "title",
              value: (r) => r.key + " " + r.question,
              sortValue: (r) => r.question,
              display: (r) => <>{questionPreview(r.question)}{r.review && <small>{r.review}</small>}</>,
              filter: "search",
              filterLabel: "questions",
            },
            { title: "Scope", value: (r) => r.scope, filter: true },
            {
              title: "Impact", preview: "note",
              value: (r) => r.impact,
              sortValue: (r) => priority.indexOf(r.impact),
              filter: true,
              filterLabel: "impacts",
              initialFilter: confirming ? "To confirm" : "",
            },
          ]}
        />
      );
  if (rail) {
    const optional = current && (review === "earlier" || confirming);
    return <div class="needs">
      <h1>{optional ? "Optional reviews and earlier decisions" : "Needs you"}</h1>
      {!current && record?.loud && banner && <div class="detailGroup">
        <DetailRow href={pageUnder(banner.product.href, "history")} label="Review record history" note={record.text} attention />
      </div>}
      {current && !optional ? <><Assignments data={props.data} mine />
        {rows.length > 0 && <div class="detailGroup">
          <DetailRow href={queue + "&review=earlier"} label="Optional reviews and earlier decisions" value={rows.length} />
        </div>}
      </> : reviews}
      {!optional && banner?.needs.thrashing && <div class="detailGroup">
        <DetailRow href={banner.needs.thrashing} label="Repeated work" attention />
      </div>}
    </div>;
  }
  return (
    <div class="needs">
      <div class="overviewHead">
        <h1>Needs you</h1>
      </div>
      {current && <Assignments data={props.data} mine />}

      {!current && record?.loud && banner && (
        <p class="err recalert" role="alert">
          {record.text}{" "}
          <a class="go" href={pageUnder(banner.product.href, "history")}>
            {banner.record.state === "remote_moved" ? "See both ends and rule which stands" : "See the record's history"}
          </a>
        </p>
      )}
      {current ? rows.length > 0 && <details open={earlier} class="earlier">
        <summary>Optional reviews and earlier decisions ({rows.length})</summary>
        {reviews}
      </details> : reviews}
    </div>
  );
}

export function readNeeds(route: Route): Promise<Needs> {
  return read<Needs>("needs", { product: route.product, line: lineOf(route) });
}
