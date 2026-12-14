import type { Banner, TrendPoint } from "../api";
import { minutes, standingWords, velocityFigure } from "../format";
import { Approx } from "./Approx";
import { Sparkline, Bars } from "./charts";

function day(date: string) {
  return new Date(date + "T00:00:00Z").toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "UTC" });
}

export function Recent({ parts }: { parts: string[] }) {
  return (
    <p class="recent">
      {parts.map((part, i) => <span key={part}>{i > 0 && <span class="separator"> · </span>}{part}</span>)}
    </p>
  );
}

/** The same three destinations and readings on Products and Overview. */
export function Figures({ banner, trend, href, tasksDone }: { banner: Banner; tasksDone?: string[]; trend: TrendPoint[]; href: (tab: string) => string }) {
  const { velocity: v, pace, estimate: e } = banner;
  const points = trend.slice(-12);
  const last = pace.last;
  const done = e.reason === "nothing_left";
  const quality = v.standing !== "completion" && !v.quality.measured;
  return (
    <>
      <a href={href("velocity")} class="metric">
        <small>Velocity</small>
        <b>
          {velocityFigure(v.value, v.standing) ?? "—"}
          {v.approx && <Approx why={banner.approx_why} />} <em>{standingWords(v.standing)}</em>
        </b>
        {points.length > 0 && (
          <>
            <Sparkline points={points} width={180} height={36} />
            <p>
              Last {points.length} {points.length === 1 ? "reading" : "readings"}
            </p>
          </>
        )}
        {quality && v.value !== null && <em>Quality not measured</em>}
      </a>
      <a href={href("pace")} class="metric">
        <small>Pace</small>
        <b>
          {last ? (
            <>
              {minutes(last.minutes).split(" ")[0]} <em>{minutes(last.minutes).split(" ")[1]}</em>
            </>
          ) : (
            "—"
          )}
        </b>
        {last && (
          <>
            <Bars loops={pace.loops.slice(-12)} standard={pace.standard_minutes} width={180} height={36} />
            <p>{minutes(pace.standard_minutes)} standard</p>
          </>
        )}
        {tasksDone && <Recent parts={tasksDone} />}
      </a>
      <a href={href("estimate")} class="metric">
        <small>Estimate</small>
        <b>
          {e.date ? (
            <>
              {day(e.date)}
              <Approx why={banner.approx_why} />
            </>
          ) : done ? (
            "Complete"
          ) : (
            "—"
          )}
        </b>
        {e.due && <div>Due {day(e.due)}</div>}
        {e.reason === "no_rate" && <em>No date at this rate</em>}
        {(e.left > 0 || done) && (
          <p>
            {e.left} Feature{e.left === 1 ? "" : "s"} left
          </p>
        )}
      </a>
    </>
  );
}
