import { useContext, useState } from "preact/hooks";
import { change } from "../api";
import type { Delivery, Destination, Frame, ProductPage } from "../api";
import { useDeliveryContext } from "../frame/Drafts";
import { InDetailsRail } from "../frame/detailContext";
import { DetailRow } from "../frame/DetailRow";
import { stampOf } from "../format";
import { useAttempts } from "../parts/Attempts";
import { Collection } from "../parts/Collection";
import { devUp, notUpWords, SeeOnDev } from "../parts/changes";
import { compareHref, productTab, withLine } from "../router";
import "./delivery.css";

export const deliveryTabs = ["working", "main", "dev", "production"] as const;
type Stage = typeof deliveryTabs[number];
const labels = { working: "Working", main: "Main", dev: "DEV", production: "Production" };
export function isDelivery(tab: string): tab is Stage {
  return deliveryTabs.some((key) => tab === key);
}

function value(d: Delivery, key: Stage) {
  if (key !== "main") return d[key];
  const summary = d.main ?? d.committed;
  return d.last_seen && !summary.startsWith("Last seen") ? "Last seen · " + summary : summary;
}

export function deliverySummary(d: Delivery) {
  return [
    ...(d.branch ? ["Working branch · " + d.branch] : []),
    ...deliveryTabs.map((key) => labels[key] + " · " + value(d, key)),
  ];
}

export function DeliveryStrip({ delivery, base }: { delivery: Delivery; base: string }) {
  if (useContext(InDetailsRail)) return <nav aria-label="Work and deployment">
    <div class="detailGroup">
      {deliveryTabs.map(key => <DetailRow key={key} label={labels[key]} note={value(delivery, key)} href={productTab(base, key)} />)}
    </div>
  </nav>;
  return (
    <nav class="deliveryStrip" aria-label="Work and deployment">
      {deliveryTabs.map((key) => (
        <a key={key} href={productTab(base, key)}>
          <small>{labels[key]}<span aria-hidden="true">›</span></small>
          <strong>{value(delivery, key)}</strong>
        </a>
      ))}
    </nav>
  );
}

function Version({ hash }: { hash: string | null }) {
  return hash ? <code title={hash}>{hash.slice(0, 8)}</code> : <>Unconfirmed</>;
}

function Copies({ delivery }: { delivery: Delivery }) {
  return (
    <section>
      <h2>Local changes</h2>
      {delivery.workspaces.length === 0 && <p>No local working copy confirmed.</p>}
      {delivery.workspaces.map((copy) => (
        <div class="deliveryCopy" key={copy.path}>
          <b>{copy.run ? copy.run + " · " : ""}{copy.branch ?? "Detached HEAD"}</b>
          {copy.head && <> · <Version hash={copy.head} /></>}
          <p>
            {copy.modified + copy.untracked === 0 ? "No uncommitted files" : copy.modified + " modified · " + copy.untracked + " untracked"}
            {copy.unpushed !== null && copy.unpushed > 0 && " · " + copy.unpushed + (copy.unpushed === 1 ? " commit" : " commits") + " ahead of local tracking branch"}
          </p>
          <code>{copy.path}</code>
          {copy.unmerged.length > 0 && (
            <>
              <h3>Unmerged local work</h3>
              {copy.unmerged.map((branch) => (
                <div key={branch.name}>{branch.name.startsWith("refs/kept/") ? "Saved commit " : "Branch "}<code>{branch.name}</code> · <Version hash={branch.tip} /></div>
              ))}
            </>
          )}
        </div>
      ))}
    </section>
  );
}

function Working({ page, d, base }: { page: ProductPage; d: Delivery; base: string }) {
  const rail = useContext(InDetailsRail);
  const attempts = useAttempts();
  const shown = new Set(d.active.flatMap((feature) => feature.runs));
  const runLinks = new Map(page.runs.map((run) => [run.id, run.href]));
  return (
    <>
      <section>
        <div class="deliveryHead">
          <h2>{d.working}</h2>
          {!rail && <a class="btn sm" href={productTab(base, "runs")}>Runs</a>}
        </div>
        {d.branch && <p>Working branch <code>{d.branch}</code></p>}
        {d.active.length > 0 ? (
          <Collection
            name="Active Features"
            rows={d.active}
            href={(f) => f.href}
            renderRow={(f) => (
              <tr key={f.id}>
                <td data-name="Key"><a href={f.href}>{f.id}</a></td>
                <td data-name="Feature"><a href={f.href} tabIndex={-1}>{f.name}</a></td>
                <td data-name="Attempts"><a href={f.href} tabIndex={-1}>{attempts.value(f)}</a></td>
                <td data-name="Run">
                  {f.runs.map((run) => <a key={run} href={runLinks.get(run) ?? productTab(base, "runs")}>{run}</a>)}
                </td>
              </tr>
            )}
            columns={[
              { title: "Key", preview: "note", value: (f) => f.id },
              { title: "Feature", preview: "title", value: (f) => f.name },
              attempts.column,
              { title: "Run", preview: "note", value: (f) => f.runs.join(", "), filter: d.active.length > 25 },
            ]}
          />
        ) : <p>{page.work.overview?.text}</p>}
        {!rail && <div class="tools">
          {page.runs.filter((run) => run.state === "running" && !shown.has(run.id)).map((run) => (
            <a key={run.id} class="btn sm" href={run.href}>{run.id} ›</a>
          ))}
        </div>}
      </section>
      {rail && <div class="detailGroup">
        {page.runs.filter(run => run.state === "running" || shown.has(run.id)).map(run =>
          <DetailRow key={run.id} label={run.id} note={run.task?.name ?? run.at?.name} href={run.href} />)}
        <DetailRow label="All Runs" href={productTab(base, "runs")} />
      </div>}
      <Copies delivery={d} />
    </>
  );
}

function AssignmentLink({d, base, id}: {d: Delivery; base: string; id: string}) {
  const rail = useContext(InDetailsRail);
  const owner = d.assignees?.[id];
  if (!owner) return null;
  const label = owner === "user" ? "Needs you" : owner === "agent" ? "Assigned to Agent" : "Assigned to Provost";
  const href = productTab(base, owner === "user" ? "needs" : "tasks");
  return rail ? <DetailRow label={label} href={href} /> : <a class="go" href={href}>{label}</a>;
}

function Main({ d, frame, product, again, base, compare }: {
  d: Delivery; frame: Frame; product: string; again: () => void; base: string; compare: string | null;
}) {
  const rail = useContext(InDetailsRail);
  const { zone, banner } = frame;
  const locked = banner?.record.read_only ?? false;
  const review = banner?.needs.to_vet;
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  async function promote(commit: string) {
    if (busy) return;
    setBusy(true);
    setError("");
    setStatus("");
    try {
      const { message } = await change<{ message: string }>("delivery/promote", { product, commit });
      setStatus(message);
      again();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  }
  const update = d.primary && d.can_promote && d.tip && !d.last_seen && !locked && !d.automatic && (
    <button class="btn" type="button" disabled={busy} onClick={() => void promote(d.tip!)}>
      {busy ? "Updating main…" : "Update main to " + d.tip.slice(0, 8)}
    </button>
  );
  return (
    <>
      <section>
        <div class="deliveryHead">
          <h2>{value(d, "main")}</h2>
          {!rail && d.compare_url && <a class="btn sm" href={d.compare_url} target="_blank" rel="noopener noreferrer">Compare on GitHub ↗</a>}
        </div>
        {d.last_seen && !d.reason && <p>The remote has not been verified recently. These are the last known commits.</p>}
        {!rail && <AssignmentLink d={d} base={base} id="Main" />}
        {d.reason && <p>{d.reason}</p>}
        <dl>
          {d.main && <><dt>Current main</dt><dd><Version hash={d.main_tip} /></dd></>}
          {d.verified_main && d.verified_main !== d.main_tip && <><dt>Last verified</dt><dd><Version hash={d.verified_main} /></dd></>}
          {d.branch !== "main" && <><dt>Working branch</dt><dd><code>{d.branch ?? "Unconfirmed"}</code> · <Version hash={d.tip} /></dd></>}
          {d.base && d.base !== "main" && <><dt>Compared with</dt><dd><code>{d.base}</code> · <Version hash={d.base_tip} /></dd></>}
          {d.base && <><dt>Difference</dt><dd>{d.committed}</dd></>}
          <dt>Product record</dt><dd><code>provost</code> · Specifications and history</dd>
        </dl>
        {!rail && d.primary && review && <a class="btn" href={review}>Review plan</a>}
        {!rail && update}
        {error && <p class="err" role="alert">{error}</p>}
        {status && <p role="status">{status}</p>}
      </section>
      <section>
        <div class="deliveryHead">
          <h2>Release checks</h2>
          {!rail && <a class="btn sm" href={productTab(base, "deploy")}>Check details</a>}
        </div>
        <dl>
          <dt>Last result</dt><dd>{d.production_check.standing === "none" ? "None recorded" : d.production_check.standing === "pass" ? "Passed" : "Failed"}</dd>
          {d.production_check.commit && <><dt>Commit checked</dt><dd><Version hash={d.production_check.commit} /></dd></>}
          {d.production_check.at_ms !== null && <><dt>Checked</dt><dd>{stampOf(d.production_check.at_ms, zone)}</dd></>}
        </dl>
      </section>
      <section>
        <div class="deliveryHead">
          <h2>Recent commits</h2>
          {!rail && <a class="btn sm" href={d.changes_href}>Change details</a>}
        </div>
        {d.commits.length === 0 && <p>No commits confirmed on this branch.</p>}
        {d.commits.map((row) => (
          <div class="deliveryCommit" key={row.commit}>
            <Version hash={row.commit} /><span>{row.subject || "Untitled commit"}</span><time>{stampOf(row.at_ms, zone)}</time>
          </div>
        ))}
      </section>
      {rail && <>
        <div class="detailGroup">
          <AssignmentLink d={d} base={base} id="Main" />
          {d.primary && review && <DetailRow label="Review plan" href={review} />}
          <DetailRow label="Check details" href={productTab(base, "deploy")} />
          <DetailRow label="Change details" href={d.changes_href} />
          {compare && <DetailRow label="Compare variations" href={compare} />}
          {d.compare_url && <DetailRow label="Compare on GitHub ↗" href={d.compare_url} external />}
          <DetailRow label="Delivery settings" href={productTab(base, "delivery")} />
        </div>
        {update && <div class="detailActions">{update}</div>}
      </>}
    </>
  );
}

const stateLabels = { healthy: "Healthy", behind: "Different version", stale: "Stale", unhealthy: "Unhealthy", unconfirmed: "Unconfirmed" };
function Production({ d, base, zone, selected, page }: { d: Delivery; base: string; zone: string; selected: string | null; page: ProductPage }) {
  const rail = useContext(InDetailsRail);
  if (d.primary === false) {
    const href = productTab(base.split("?")[0]!, "production");
    return rail ? <div class="detailGroup"><DetailRow label="View Production on the main line" href={href} /></div>
      : <a class="btn" href={href}>View Production on the main line</a>;
  }
  const rows = (d.destinations ?? []).filter(row => row.configured !== false && d.production !== "Not configured");
  const all = productTab(base, "production");
  const destination = rows.find((row) => row.id === selected);
  const waiting = page.control?.paused
    ? "Automatic status checks are on hold while the Product is paused."
    : page.bring && page.bring.state !== "vetted" && page.bring.state !== "studied"
      ? "Automatic status checks wait until you confirm the Product plan."
      : null;
  if (destination) return (
    <section>
      <div class="deliveryHead">
        <h2>{destination.name}</h2>
        {!rail && <a class="btn sm" href={all}>All destinations</a>}
      </div>
      {!rail && <AssignmentLink d={d} base={base} id={"Production-" + destination.id} />}
      {destination.status_url && waiting && <p>{waiting}</p>}
      <dl>
        <dt>Status</dt><dd>{stateLabels[destination.state]}</dd>
        <dt>Expected</dt><dd><Version hash={destination.desired} /> · {destination.version ? "Pinned" : "Verified main"}</dd>
        <dt>Observed</dt><dd><Version hash={destination.commit} /></dd>
        <dt>Reported</dt><dd>{destination.at_ms === null ? "No report" : stampOf(destination.at_ms, zone)}</dd>
        {destination.healthy !== null && <><dt>Reported health</dt><dd>{destination.healthy ? "Healthy" : "Unhealthy"}</dd></>}
        {destination.note && <><dt>Observation</dt><dd>{destination.note}</dd></>}
        {destination.status_url && <><dt>Status URL</dt><dd>{destination.status_url}</dd></>}
        {destination.instructions && <><dt>Instructions</dt><dd>{destination.instructions}</dd></>}
      </dl>
      {rail && <div class="detailGroup">
        <AssignmentLink d={d} base={base} id={"Production-" + destination.id} />
        <DetailRow label="Destination settings" href={productTab(base, "delivery") + "&destination=" + encodeURIComponent(destination.id)} />
      </div>}
    </section>
  );
  return (
    <>
      <h2>{d.production}</h2>
      {d.production === "Not configured" && <p>Production is optional.
        {!rail && <> You can add a destination in <a href={productTab(base, "delivery")}>Delivery settings</a>.</>}
      </p>}
      {selected && <p>This destination is no longer tracked.</p>}
      {rows.length > 0 && (
        <>
          <p>{waiting && rows.some((row) => row.status_url)
            ? waiting
            : "Healthy means the reported version matches its target and passed a health check in the last 24 hours."}</p>
          <Collection<Destination>
            name="Production destinations"
            tableClass="deployments"
            rows={rows}
            href={(row) => all + "&destination=" + encodeURIComponent(row.id)}
            columns={[
              { title: "Destination", preview: "title", value: (row) => row.name, filter: rows.length > 5 },
              { title: "Status", preview: "note", value: (row) => stateLabels[row.state], filter: rows.length > 5 },
              { title: "Expected", value: (row) => row.desired ?? "", display: (row) => <Version hash={row.desired} /> },
              { title: "Observed", value: (row) => row.commit ?? "", display: (row) => <Version hash={row.commit} /> },
              { title: "Reported", preview: "note", value: (row) => row.at_ms ?? 0, display: (row) => row.at_ms === null ? "No report" : stampOf(row.at_ms, zone) },
            ]}
          />
        </>
      )}
      {rail && <div class="detailGroup"><DetailRow label="Delivery settings" href={productTab(base, "delivery")} /></div>}
    </>
  );
}

export function DeliveryDetail({ tab, base, page, frame, line, again, address }: {
  tab: Stage; base: string; page: ProductPage; frame: Frame; line: number | null; again: () => void; address: string;
}) {
  const rail = useContext(InDetailsRail);
  const d = page.delivery;
  const dev = d?.dev_version;
  const selected = new URLSearchParams(address.split("?")[1]?.split("#")[0]).get("destination");
  const focus = tab === "production" && d?.primary && !frame.banner?.record.read_only;
  const compare = page.lines.length > 1 ? compareHref(page.thing.id, null, line) : null;
  const view = frame.in_view;
  const waiting = view && !view.main && view.dev.his && !devUp(view);
  const see = dev && <SeeOnDev product={page.thing.id} line={line} dev={dev} view={view} />;
  useDeliveryContext(focus ? page.thing.id : null, d?.destinations?.find((row) => row.id === selected));
  return (
    <div class="deliveryDetail">
      <div class="overviewHead">
        <h1>{labels[tab]}</h1>
        {!rail && <div class="tools">
          <a class="btn sm" href={base}>Back to Overview</a>
          {tab === "main" && compare && <a class="btn sm" href={compare}>Compare variations</a>}
          {(tab === "main" || tab === "production") && <a class="btn sm" href={productTab(base, "delivery")}>Delivery settings</a>}
          {tab === "dev" && <a class="btn sm" href={productTab(base, "deploy")}>Environments</a>}
        </div>}
      </div>
      {!d && <p>Restart with the updated kernel to see work and deployment details.</p>}
      {d && tab === "working" && <Working page={page} d={d} base={base} />}
      {d && tab === "main" && <Main d={d} frame={frame} product={page.thing.id} again={again} base={base} compare={compare} />}
      {d && dev && tab === "dev" && (
        <section>
          <div class="deliveryHead">
            <h2>{d.dev}</h2>
            {!rail && see}
          </div>
          {!rail && <AssignmentLink d={d} base={base} id="DEV" />}
          {dev.said && <p>{dev.said}</p>}
          <dl>
            {dev.address && <><dt>Address</dt><dd>{dev.address}</dd><dt>Serving</dt><dd><Version hash={dev.commit} /></dd></>}
            {dev.asked_ms !== null && <><dt>Last checked</dt><dd>{stampOf(dev.asked_ms, frame.zone)}</dd></>}
            <dt>{d.branch ?? "Working branch"}</dt><dd><Version hash={d.tip} />{d.last_seen && " · last seen"}</dd>
          </dl>
          {rail ? <>
            {waiting && <p>{notUpWords(view)}</p>}
            <div class="detailGroup">
              <AssignmentLink d={d} base={base} id="DEV" />
              {waiting && view.state === "live" && view.dev.state !== "putting" && view.dev.state !== "stopping" &&
                <DetailRow label="Put it on DEV…" href={withLine(view.href, { put: view.n })} note="Review costs before deploying" />}
              {d.not_on_dev !== null && d.not_on_dev > 0 && <DetailRow label="Recent commits" href={productTab(base, "main")} />}
              <DetailRow label="Environments" href={productTab(base, "deploy")} />
            </div>
            {!waiting && <div class="detailActions">{see}</div>}
          </> : d.not_on_dev !== null && d.not_on_dev > 0 && <a class="btn sm" href={productTab(base, "main")}>Recent commits</a>}
        </section>
      )}
      {d && tab === "production" && <Production d={d} base={base} zone={frame.zone} selected={selected} page={page} />}
    </div>
  );
}
