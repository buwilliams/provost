import { Tell } from "../parts/tell";
import { LineTag, ownInView } from "../parts/lines";
import { DetailRow } from "../frame/DetailRow";
import { InDetailsRail } from "../frame/detailContext";
import { useContext, useState } from "preact/hooks";
import type { Frame, ProductPage, Measures } from "../api";
import { Figures, Recent } from "../parts/Figures";
import { Mark, markOf } from "../frame/Mark";
import { WorkControl, WorkStatus, overviewOf } from "../parts/work";
import { SeeOnDev } from "../parts/changes";
import { DeliveryStrip, deliverySummary } from "./Delivery";

import { withLine, productTab } from "../router";
import { needsCount, velocityFigure, minutes, estimateWords, standingWords } from "../format";

export function Overview({ frame, page, measures, line, again }: { again: () => void; frame: Frame; page: ProductPage; measures?: Measures; line: number | null }) {
  const rail = useContext(InDetailsRail);
  const [copied, setCopied] = useState("");
  const b = frame.banner;
  if (!b) return null;
  const base = withLine(b.product.href, { v: line ?? undefined });
  const href = (key: string) => productTab(base, key);
  const setup = page.bring;
  const exploring = !page.outcomes.length && !page.features.length && !page.releases.length
    && (!setup || setup.state === "vetted" || setup.study_only);
  const prompt = setup?.state === "studied" ? "Explore the repository study"
    : setup?.state === "studying" ? "Reading the repository"
    : page.source_count || setup?.state === "vetted" ? "Develop your specification"
    : "What are you thinking about?";
  const recent = page.completions;
  const windows = (day?: number, week?: number) =>
    day != null && week != null ? [`${day} in 24h`, `${week} in 7d`] : undefined;
  const tasksDone = recent && ["Tasks completed", `${recent.tasks_1h} in 1h`, `${recent.tasks_24h} in 24h`];
  const outcomes = page.outcomes;
  const features = page.features.filter((f) => f.status !== "dropped");
  const releases = page.releases.filter((r) => r.state !== "dropped");
  const totals: [string, number, number, string, string[] | undefined][] = [
    ["Outcomes", outcomes.filter((o) => o.achieved).length, outcomes.length, "achieved", windows(recent?.outcomes_24h, recent?.outcomes_7d)],
    ["Features", features.filter((f) => f.status === "done").length, features.length, "completed", windows(recent?.features_24h, recent?.features_7d)],
    ["Releases", releases.filter((r) => r.state === "met").length, releases.length, "met", windows(recent?.releases_24h, recent?.releases_7d)],
  ];
  const { open, holding, to_vet } = b.needs;
  const count = needsCount(b.needs);
  const needs = [holding && holding + " holding up work", open > holding && open - holding + " can wait", to_vet && "Product interpretation ready", b.needs.actions?.length && b.needs.actions.length + " to review"].filter(Boolean).join(" · ");
  const copy = async () => {
    const summary = [
      page.thing.name,
      ...totals.map(([key, n, total, verb, parts]) => [key, `${n} of ${total} ${verb}`, ...(parts ?? [])].join(" · ")),
      "Velocity · " + (velocityFigure(b.velocity.value, b.velocity.standing) ?? "—") + " " + standingWords(b.velocity.standing),
      "Pace · " + (b.pace.last ? minutes(b.pace.last.minutes) : "—") + (tasksDone ? " · " + tasksDone.join(" · ") : ""),
      "Estimate · " + (b.estimate.date ?? estimateWords(b.estimate).words),
      "Needs you · " + (needs || "Nothing pending"),
      ...(page.delivery ? deliverySummary(page.delivery) : []),
    ].join("\n");
    try {
      await navigator.clipboard.writeText(summary);
      setCopied("Copied");
    } catch {
      setCopied(summary);
    }
  };
  if (rail) return <nav aria-label="Product summary">
    <h1>Product summary</h1>
    {page.thing.text && <p class="purpose">{page.thing.text}</p>}
    <div class="detailGroup">
      {needs && <DetailRow label="Needs you" attention href={href("needs")} note={needs} />}
      {totals.map(([title, n, total, verb, parts]) =>
        <DetailRow key={title} label={title} value={n + " of " + total}
          href={href(title.toLowerCase())} note={parts && verb + " · " + parts.join(" · ")} />)}
      <DetailRow label="Tasks" note={tasksDone?.slice(1).join(" · ")} href={href("tasks")} />
    </div>
    <div class="detailGroup">
      <DetailRow label="Velocity" value={velocityFigure(b.velocity.value, b.velocity.standing) ?? "—"} note={standingWords(b.velocity.standing)} href={href("velocity")} />
      <DetailRow label="Pace" value={b.pace.last ? minutes(b.pace.last.minutes) : "—"} href={href("pace")} />
      <DetailRow label="Estimate" note={b.estimate.date ?? estimateWords(b.estimate).words} href={href("estimate")} />
    </div>
    {page.delivery && <DeliveryStrip delivery={page.delivery} base={base} />}
    <div class="detailActions">
      <button class="btn sm" onClick={copy}>{copied === "Copied" ? "Copied" : "Copy summary"}</button>
      <SeeOnDev product={page.thing.id} line={line} dev={frame.dev} view={frame.in_view} />
    </div>
    {copied && copied !== "Copied" && <textarea aria-label="Copy summary" readOnly value={copied} onFocus={(e) => e.currentTarget.select()} />}
  </nav>;
  return (
    <div class="overview">
      <div class="overviewHead">
        <h1>
          {page.thing.name}
          <LineTag line={ownInView(page.lines)} />
        </h1>
        <SeeOnDev product={page.thing.id} line={line} dev={frame.dev} view={frame.in_view} />
        <div class="tools">
          {!exploring && <>
            <a class="btn sm" href={href("spec")}>Product specification</a>
            <button class="btn sm" onClick={copy}>{copied === "Copied" ? "Copied" : "Copy summary"}</button>
          </>}
          <WorkControl control={page.control ?? { paused: page.work.overview?.action === "resume" || page.work.hold !== "none", inherited: null }}
            product={page.thing.id} locked={b.record.read_only} again={again} />
        </div>
      </div>
      {copied && copied !== "Copied" && <textarea aria-label="Copy summary" readOnly value={copied} onFocus={(e) => e.currentTarget.select()} />}
      {page.thing.text && <p class="purpose">{page.thing.text}</p>}
      {(!exploring || page.work.hold !== "none" || count > 0 || page.runs.some(run => run.state === "running")) && <WorkStatus base={base} work={page.work} count={count} />}
      {exploring && <section class="discovery">
        <h2>{prompt}</h2>
        <p>Talk through an idea, drop files here or ask the Agent to develop a specification with you.</p>
        <div class="tools"><Tell class="btn p">Open Provost Agent</Tell><a class="btn" href={href("sources")}>Open Sources</a></div>
      </section>}
      {!exploring && <div class="scoreboard">
        {totals.map(([title, n, total, verb, parts]) => (
          <a class="metric" key={title} href={href(title.toLowerCase())}>
            <small>{title}</small>
            <b>
              {n} of {total} <em>{verb}</em>
            </b>
            <progress aria-label={title} max={total || 1} value={n} />
            {parts && <Recent parts={parts} />}
          </a>
        ))}
        <Figures tasksDone={tasksDone} banner={b} trend={measures?.trend ?? []} href={href} />
      </div>}
      {page.delivery && (!exploring || page.delivery.can_promote || page.delivery.destinations.some(d => d.configured)) && <DeliveryStrip delivery={page.delivery} base={base} />}
      {needs && overviewOf(page.work).action !== "needs" && (
        <div class="requestSummary">
          <div>
            <h2>Needs you</h2>
            {needs}
          </div>
          <a class="btn p" href={href("needs")}>
            Review ({count}) →
          </a>
        </div>
      )}
      {markOf(b, frame.zone)?.what === "record" && <Mark banner={b} zone={frame.zone} />}
    </div>
  );
}
