import { LineTag, ownInView } from "../parts/lines";
import { useState } from "preact/hooks";
import type { Frame, ProductPage, Measures } from "../api";
import { VelocityCell, PaceCell, EstimateCell } from "../frame/Banner";
import { Mark } from "../frame/Mark";
import { SeeOnDev } from "../parts/changes";
import { Sparkline, Bars } from "../parts/charts";
import { withLine, productTab } from "../router";
import { velocityFigure, minutes, estimateWords, standingWords } from "../format";

export function Overview({ frame, page, measures, line }: { frame: Frame; page: ProductPage; measures?: Measures; line: number | null }) {
  const [copied, setCopied] = useState("");
  const b = frame.banner;
  if (!b) return null;
  const href = (key: string) => productTab(withLine(b.product.href, { v: line ?? undefined }), key);
  const outcomes = page.outcomes.filter((o) => o.features_total > 0);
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
      "Velocity · " + (velocityFigure(b.velocity.value) ?? "—") + " " + standingWords(b.velocity.standing),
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
      <div class="scoreboard">
        {totals.map(([title, n, total, verb]) => (
          <a key={title} href={href(title.toLowerCase())}>
            <div class="mh">{title}</div>
            <div class="mv">
              {n} of {total} <small>{verb}</small>
            </div>
            <progress aria-label={title} max={total || 1} value={n} />
          </a>
        ))}
        <div>
          <VelocityCell velocity={b.velocity} href={href("velocity")} why={b.approx_why} />
          {measures?.trend?.length ? <Sparkline points={measures.trend.slice(-12)} width={150} /> : null}
        </div>
        <div>
          <PaceCell pace={b.pace} href={href("pace")} />
          {b.pace.loops.length > 0 && <Bars loops={b.pace.loops.slice(-12)} standard={b.pace.standard_minutes} width={150} />}
        </div>
        <EstimateCell estimate={b.estimate} href={href("estimate")} none={!!b.no_figures_yet} />
      </div>
      {needs && (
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
      <Mark banner={b} zone={frame.zone} />
      {page.work.subscription_wait && <p role="status">Subscription wait · {page.work.subscription_wait}</p>}
    </div>
  );
}
