// The small drawings, as SVG with attributes only (the kernel's Content-Security-Policy refuses styles written by script).
// They draw the points they are given; nothing is worked out but where a point falls in the box.

import type { LoopFigure, TrendPoint } from "../api";

// The colours are the palette's roles (style.css), named here and never written out: Chrome reads var() in an SVG attribute.
const INK = "var(--ink)";
const SOFT = "var(--chart-soft)";
const RULE = "var(--mut)";
const LABEL = "var(--ink2)";

/** Velocity over time as a line, with the line of zero (on plan) dashed across it. */
export function Sparkline(props: { points: TrendPoint[]; width?: number; height?: number }) {
  const W = props.width ?? 110;
  const H = props.height ?? 28;
  const points = props.points;
  if (points.length === 0) return <span class="spark" />;
  const values = points.map((p) => p.value);
  const low = Math.min(0, ...values);
  const high = Math.max(0, ...values);
  const span = high - low || 1;
  const first = points[0]!.at_ms;
  const length = points[points.length - 1]!.at_ms - first || 1;
  const x = (p: TrendPoint) => 3 + ((W - 24) * (p.at_ms - first)) / length;
  const y = (value: number) => 4 + ((H - 8) * (high - value)) / span;
  const last = points[points.length - 1]!;
  return (
    <span class="spark">
      <svg preserveAspectRatio="none" width={W} height={H} viewBox={"0 0 " + W + " " + H} role="img" aria-label="Velocity, day by day">
        <line x1="0" x2={W - 12} y1={y(0)} y2={y(0)} stroke={RULE} stroke-width="1" stroke-dasharray="2 3" />
        <text x={W} y={y(0) + 4} font-size="11" fill={LABEL} text-anchor="end">
          0
        </text>
        <polygon fill="var(--trend-fill)" points={[x(points[0]!) + "," + y(0),...points.map(p=>x(p)+","+y(p.value)),x(last)+","+y(0)].join(" ")} />
        <polyline
          fill="none"
          stroke="var(--trend)"
          stroke-width="2"
          stroke-linejoin="round"
          points={points.map((p) => x(p).toFixed(1) + "," + y(p.value).toFixed(1)).join(" ")}
        />
        <circle cx={x(last)} cy={y(last.value)} r="3.5" fill="var(--trend)" />
      </svg>
    </span>
  );
}

/** The last loops as bars of their minutes, against his standard dashed across them; the newest is dark. */
export function Bars(props: { loops: LoopFigure[]; standard: number; width?: number; height?: number }) {
  const W = props.width ?? 110;
  const H = props.height ?? 28;
  const loops = props.loops;
  if (loops.length === 0) return <span class="spark" />;
  const most = Math.max(props.standard, ...loops.map((l) => l.minutes)) || 1;
  const bar = Math.min(W > 200 ? 30 : 32, (W - 22) / loops.length - 3);
  const rule = H - ((H - 2) * props.standard) / most;
  return (
    <span class="spark">
      <svg preserveAspectRatio="none" width={W} height={H} viewBox={"0 0 " + W + " " + H} role="img" aria-label="Minutes of the last loops, against the standard">
        {loops.map((loop, i) => {
          const h = Math.max(2, ((H - 2) * loop.minutes) / most);
          return <rect key={loop.id} x={i * (bar + 3)} y={H - h} width={bar} height={h} rx="1" fill={i === loops.length - 1 ? INK : SOFT} />;
        })}
        <line x1="0" x2={W - 18} y1={rule} y2={rule} stroke={RULE} stroke-width="1" stroke-dasharray="2 3" />
        {/* The label is never drawn above the chart's top: with loops far under the standard the line is at the top. */}
        <text x={W} y={Math.max(rule + 4, 10)} font-size="11" fill={LABEL} text-anchor="end">
          {Math.round(props.standard)}
        </text>
      </svg>
    </span>
  );
}
