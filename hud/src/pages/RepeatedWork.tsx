import { useContext } from "preact/hooks";
import type { Link, Needs } from "../api";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { stampOf } from "../format";
import { Collection } from "../parts/Collection";
import { Tell } from "../parts/tell";
import { productTab } from "../router";
import type { Route } from "../router";

type Evidence = NonNullable<Needs["thrashing"]>;
type Run = {
  key: string;
  href: string | null;
  at: number;
  result?: string | null;
  passes: { feature: Link; result: string }[];
};

/** A Run can have multiple passes and also appear among the idle sessions. Show it once. */
function relatedRuns(evidence: Evidence) {
  const rows = new Map<string, Run>();
  for (const run of evidence.idle_runs) rows.set(run.id, { key: run.id, href: run.href, at: run.at_ms, result: run.result, passes: [] });
  for (const { feature, recent } of evidence.features) {
    for (const pass of recent) {
      const key = pass.run?.id ?? pass.id;
      const row: Run = rows.get(key) ?? { key, href: pass.run?.href ?? null, at: pass.at_ms, passes: [] };
      row.at = Math.max(row.at, pass.at_ms);
      const added = pass.made + (pass.made === 1 ? " Task added" : " Tasks added");
      const result = added + (pass.left === null ? "" : " · " + pass.left + " left open");
      const prior = row.passes.find((item) => item.feature.id === feature.id);
      if (prior) prior.result += " → " + result;
      else row.passes.push({ feature, result });
      rows.set(key, row);
    }
  }
  return [...rows.values()];
}

export function RepeatedWork({ data, route }: { data: Needs; route: Route }) {
  const rail = useContext(InDetailsRail);
  const { frame, thrashing } = data;
  const runs = thrashing?.problem ? relatedRuns(thrashing) : [];
  const href = (run: Run) => run.href ?? run.passes[0]!.feature.href;
  const findings = thrashing?.problem ? thrashing.features.filter(item => item.reason || item.action) : [];
  return (
    <div class="needs repeat">
      <div class="overviewHead">
        <h1>Repeated work</h1>
        {!rail && <div class="tools">
          <a class="btn sm" href={productTab(route.address, "needs")}>Back to Needs you</a>
          <a class="btn sm" href={productTab(route.address, "runs")}>All Runs</a>
          <Tell class="btn sm">Ask Provost Agent</Tell>
        </div>}
      </div>
      <div class={rail ? "findings" : "card finding"}>
        <p>{thrashing?.reason ?? "This version of Provost has no evidence for this review."}</p>
        {thrashing?.problem && thrashing.cause && <p>{thrashing.cause}</p>}
        {!rail && thrashing?.problem && thrashing.features.map(({ feature, reason, action }) => reason && (
          <p key={feature.id}>
            <a href={feature.href}>{feature.id} · {feature.name}</a> · {reason}
            {action && <> <strong>Coordinator</strong> · {action}</>}
          </p>
        ))}
      </div>
      {rail && findings.length > 0 && <div class="detailGroup">
        {findings.map(({ feature, reason, action }) => <DetailRow key={feature.id} href={feature.href} label={feature.name}
          note={[feature.id, reason, action && "Coordinator · " + action].filter(Boolean).join(" · ")} />)}
      </div>}
      {rail && runs.length > 0 && <h2>Runs behind this review</h2>}
      {runs.length > 0 && (
        <Collection
          name="Runs behind this review"
          rows={runs}
          href={href}
          rowKey={run => run.key}
          railRow={run => <DetailRow href={href(run)} label={run.href ? run.key : run.passes[0]!.feature.name}
            note={[!run.href && "No Run recorded", stampOf(run.at, frame.zone), ...run.passes.map(pass => pass.feature.id + " · " + pass.result),
              !run.passes.length && (run.result || "No progress recorded")].filter(Boolean).join(" · ")} />}
          tableClass="repeatRuns"
          initial={3}
          newest
          columns={[
            { title: "Run", value: (run) => run.key },
            { title: "Scope", value: (run) => run.passes.map(({ feature }) => feature.id + " " + feature.name).join(", ") || "Product", filter: runs.length > 5 },
            { title: "Result", value: (run) => run.passes.map((pass) => pass.result).join(", ") || run.result || "No progress recorded" },
            { title: "When", value: (run) => run.at },
          ]}
          renderRow={(run) => (
            <tr key={run.key}>
              <td data-name="Run">{run.href ? <a href={run.href}>{run.key} ›</a> : <span>No Run recorded</span>}</td>
              <td data-name="Scope">
                {!run.passes.length && <span>Product</span>}
                {run.passes.map(({ feature }) => <a href={feature.href}>{feature.id} · {feature.name}</a>)}
              </td>
              <td data-name="Result">
                {!run.passes.length && <span>{run.result ?? "No progress recorded"}</span>}
                {run.passes.map((pass) => <span>{pass.result}</span>)}
              </td>
              <td data-name="When"><span>{stampOf(run.at, frame.zone)}</span></td>
            </tr>
          )}
        />
      )}
      {rail && <>
        <div class="detailGroup"><DetailRow href={productTab(route.address, "runs")} label="All Runs" /></div>
        <div class="detailActions"><Tell class="btn sm">Ask Provost Agent</Tell></div>
      </>}
    </div>
  );
}
