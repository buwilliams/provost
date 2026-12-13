import { LineTag, ownInView } from "../parts/lines";
import { useState } from "preact/hooks";
import type { Frame, ProductPage, Measures } from "../api";
import { Figures } from "../parts/Figures";
import { Mark, markOf } from "../frame/Mark";
import { WorkStatus, overviewOf } from "../parts/work";
import { SeeOnDev } from "../parts/changes";

import { withLine, productTab } from "../router";
import { velocityFigure, minutes, estimateWords, standingWords } from "../format";

export function Overview({ frame, page, measures, line, again }: { again: () => void; frame: Frame; page: ProductPage; measures?: Measures; line: number | null }) {
  const [copied, setCopied] = useState("");
  const b = frame.banner;
  if (!b) return null;
  const base = withLine(b.product.href, { v: line ?? undefined });
  const href = (key: string) => productTab(base, key);
  const outcomes = page.outcomes;
  const features = page.features.filter((f) => f.status !== "dropped");
  const releases = page.releases.filter((r) => r.state !== "dropped");
  const totals: [string, number, number, string][] = [
    ["Outcomes", outcomes.filter((o) => o.achieved).length, outcomes.length, "achieved"],
    ["Features", features.filter((f) => f.status === "done").length, features.length, "completed"],
    ["Releases", releases.filter((r) => r.state === "met").length, releases.length, "met"],
  ];
  const { open, holding, to_vet } = b.needs;
  const needs = [holding && holding + " holding up work", open > holding && open - holding + " can wait", to_vet && "Product interpretation ready"].filter(Boolean).join(" · ");
  const copy = async () => {
    const summary = [
      page.thing.name,
      ...totals.map(([key, n, total, verb]) => key + " · " + n + " of " + total + " " + verb),
      "Velocity · " + (velocityFigure(b.velocity.value, b.velocity.standing) ?? "—") + " " + standingWords(b.velocity.standing),
      "Pace · " + (b.pace.last ? minutes(b.pace.last.minutes) : "—"),
      "Estimate · " + (b.estimate.date ?? estimateWords(b.estimate).words),
      "Needs you · " + (needs || "Nothing pending"),
    ].join("\n");
    try {
      await navigator.clipboard.writeText(summary);
      setCopied("Copied");
    } catch {
      setCopied(summary);
    }
  };
  return (
    <div class="overview">
      <div class="overviewHead">
        <h1>
          {page.thing.name}
          <LineTag line={ownInView(page.lines)} />
        </h1>
        <SeeOnDev product={page.thing.id} line={line} dev={frame.dev} view={frame.in_view} />
        <div class="tools">
          <a class="btn sm" href={href("vision")}>
            Product vision
          </a>
          <button class="btn sm" onClick={copy}>
            {copied === "Copied" ? "Copied" : "Copy summary"}
          </button>
        </div>
      </div>
      {copied && copied !== "Copied" && <textarea aria-label="Copy summary" readOnly value={copied} onFocus={(e) => e.currentTarget.select()} />}
      {page.thing.text && <p class="purpose">{page.thing.text}</p>}
      <WorkStatus product={page.thing.id} base={base} work={page.work} readOnly={b.record.read_only} again={again} />
      <div class="scoreboard">
        {totals.map(([title, n, total, verb]) => (
          <a class="metric" key={title} href={href(title.toLowerCase())}>
            <small>{title}</small>
            <b>
              {n} of {total} <em>{verb}</em>
            </b>
            <progress aria-label={title} max={total || 1} value={n} />
          </a>
        ))}
        <Figures banner={b} trend={measures?.trend ?? []} href={href} />
      </div>
      {needs && overviewOf(page.work).action !== "needs" && (
        <div class="requestSummary">
          <div>
            <h2>Needs you</h2>
            {needs}
          </div>
          <a class="btn p" href={href("needs")}>
            Review ({open + (to_vet ? 1 : 0)}) →
          </a>
        </div>
      )}
      {markOf(b, frame.zone)?.what === "record" && <Mark banner={b} zone={frame.zone} />}
    </div>
  );
}
