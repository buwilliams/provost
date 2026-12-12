// The report for those who fund the work: six lines made from the kernel's figures as they stand,
// what they rest on beside them, and "Copy", which puts those same lines on the clipboard as plain text.

import { Fragment } from "preact";
import { useState } from "preact/hooks";
import { read } from "../api";
import type { Ms, Report } from "../api";
import type { NavDef, PageDef, PageProps } from "../frame/page";
import { approx, clockOf, money, releaseBudgetWords, stampOf, standingWords, velocityFigure } from "../format";
import { plain } from "./Measures";
import { Section } from "../parts/Section";
import "./figures.css";
import { pageUnder, productTab } from "../router";
import { tilded } from "../parts/Approx";

/** One line of the report: its label and its words, of which the middle part is drawn bold. */
export interface ReportLine {
  label: string;
  before: string;
  bold: string;
  after: string;
}

function line(label: string, bold: string, after: string, before = ""): ReportLine {
  return { label, before, bold, after };
}

function features(count: number): string {
  return count === 1 ? "1 Feature" : count + " Features";
}

/** A share the kernel gives, as a percentage, to one decimal. */
function percent(share: number): string {
  return (share * 100).toFixed(1) + "%";
}

function progressLine(report: Report): ReportLine {
  const p = report.progress;
  const releases = p.releases.map((r) => {
    const end = r.state === "met" ? "met" : r.due !== null ? "due " + r.due : "open";
    return " " + r.id + " " + r.name + ": " + r.done + " of " + r.of + ", " + end + ".";
  });
  return line("Progress", p.done + " of " + p.of + " Features done", "." + releases.join("") + " Outcomes achieved: " + p.outcomes_achieved + " of " + p.outcomes_total + ".");
}

function spentLine(report: Report, zone: string): ReportLine {
  const s = report.spent;
  const cost = report.velocity.cost;
  const by =
    s.figure_cents !== null && s.figure_as_of_ms !== null
      ? " By your figure of " + stampOf(s.figure_as_of_ms, zone) + ", " + money(s.figure_cents) + (s.approx ? ", and an estimate of what was spent since." : ".")
      : s.approx
        ? " By estimate alone: you have given no cost figure."
        : " You have given no cost figure.";
  const total = approx(money(s.total_cents), s.approx);
  // Velocity counts cost against a Release's budget. With none, the Product's own (if he gave one) is the budget there is.
  const own = report.frame.banner?.product_cap ?? null;
  const name = report.frame.banner?.product.name ?? "the Product";
  if (cost === null && own !== null) return line("Spent", total, ". No Release has a budget; " + name + "'s own is " + money(own.cap_cents) + "." + by);
  if (cost === null) return line("Spent", total, ". No budget is set." + by);
  // Both are set: the share is of a Release's budget, not of the Product's own, and says so.
  const whose = own !== null ? releaseBudgetWords(cost.cap_cents, [s.nearest_cap, report.frame.banner?.spent.nearest_cap ?? null]) : "the budget";
  // Where the Product's own budget is the nearer one, it is what stops the work first: it is named, with what is left under it.
  const first = own !== null && own.nearest ? " " + name + "'s own budget of " + money(own.cap_cents) + " comes first: " + (own.room_cents < 0 ? "over by " + money(-own.room_cents) : money(own.room_cents) + " left") + "." : "";
  return line("Spent", total + " of " + money(cost.cap_cents), " (" + percent(cost.value) + " of " + whose + ")." + first + by);
}

function timeLine(report: Report): ReportLine {
  const time = report.velocity.time;
  if (time === null) return line("Time", "", "No Release has both its dates, so no time is counted.");
  return line("Time", "", plain(time.days_gone) + " of " + plain(time.days_total) + " days used. Began " + time.starts + ", ends " + time.due + ".");
}

function velocityLine(report: Report): ReportLine {
  const v = report.velocity;
  const figure = velocityFigure(v.value, v.standing);
  if (figure && v.standing === "completion") return line("Velocity", figure, "of Features complete.");
  if (figure === null) return line("Velocity", "", "no figures yet.");
  return line("Velocity", approx(figure, v.approx), ": " + standingWords(v.standing) + ". 0 is on plan; below 0 is ahead." + (v.quality.measured ? "" : " Quality is not measured and is counted as 1."));
}

function completionLine(report: Report): ReportLine {
  const e = report.estimate;
  const label = "To completion";
  if (e.reason === "no_dated_release") return line(label, "", "No Release has both its dates, so there is no estimate.");
  if (e.reason === "nothing_left") return line(label, "", "All counted Features are complete.");
  const left = features(e.left) + " not done. ";
  const rate = plain(e.rate_per_day) + " a day over the last three days" + (e.needed_per_day !== null ? ", against " + plain(e.needed_per_day) + " a day needed" : "") + ". ";
  if (e.reason === "no_rate" || e.date === null) return line(label, "", left + rate + "There is no date at this rate.");
  return line(label, e.date + " ~", " at this rate" + (e.due !== null ? "; due " + e.due + "." : "."), left + rate);
}

function outsideLine(report: Report): ReportLine {
  const label = "Not in this";
  if (report.outside.length === 0) return line(label, "", "Nothing: every Release has its dates.");
  return line(label, "", report.outside.map((r) => r.id + " " + r.name + ": " + features(r.features) + " with no dates.").join(" "));
}

/** The six lines, in order. What is drawn and what is copied are both made from these. */
export function linesOf(report: Report): ReportLine[] {
  return [progressLine(report), spentLine(report, report.frame.zone), timeLine(report), velocityLine(report), completionLine(report), outsideLine(report)];
}

function headOf(report: Report): string {
  const name = report.frame.banner?.product.name ?? "";
  return (name !== "" ? name + ", as" : "As") + " it stands on " + stampOf(report.at_ms, report.frame.zone).replace(" ", " at ") + " " + clockOf(report.at_ms, report.frame.zone).zone + ".";
}

/** The report as plain text: its head, then each line as "Label: words". */
export function textOf(report: Report): string {
  return [headOf(report), ...linesOf(report).map((l) => l.label + ": " + l.before + l.bold + l.after)].join("\n");
}

/** How old a moment is, in whole days or hours. */
export function ageWords(then: Ms, now: Ms): string {
  const hours = Math.floor((now - then) / 3600000);
  if (hours < 1) return "under an hour old";
  if (hours < 48) return hours + (hours === 1 ? " hour old" : " hours old");
  return Math.floor(hours / 24) + " days old";
}

/** The change an address asks the report at ("?at=412"): the report as it was then. Null: as it stands now. */
export function atOf(address: string): number | null {
  const asked = new URLSearchParams(address.split("?")[1] ?? "").get("at");
  return asked !== null && /^[0-9]+$/.test(asked) ? Number(asked) : null;
}

function View(props: PageProps<Report>) {
  const report = props.data;
  const { frame, spent, estimate } = report;
  const product = frame.banner?.product ?? null;
  const [copied, setCopied] = useState<"no" | "yes" | "failed">("no");
  const asked = atOf(props.route.address);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(textOf(report));
      setCopied("yes");
    } catch {
      setCopied("failed");
    }
  };

  return (
    <>
      <Section page="report" name="report" title="The report for those who fund the work" fact={"as it stood " + stampOf(report.at_ms, frame.zone) + (asked !== null ? " \u00b7 an earlier report" : "")} first>
        <div class="card lead">
          <p class="fine first as">{headOf(report)}</p>
          <dl class="form rp">
            {linesOf(report).map((l) => (
              <Fragment key={l.label}>
                <dt>{l.label}</dt>
                <dd>
                  {l.before}
                  {l.bold !== "" && <b>{tilded(l.bold)}</b>}
                  {l.after}
                </dd>
              </Fragment>
            ))}
          </dl>
          <div class="btns">
            <button class="btn p copy" type="button" onClick={() => void copy()}>
              Copy
            </button>
            <span role="status">
              {copied === "yes"
                ? "Copied, as plain text."
                : copied === "failed"
                  ? "The browser did not let it be copied. Select the lines and copy them by hand."
                  : "Copies these lines as plain text."}
            </span>
          </div>
        </div>
      </Section>
      <Section page="report" name="rests" title="What it rests on" fact={spent.figure_as_of_ms === null ? "no cost figure given" : "your figure of " + stampOf(spent.figure_as_of_ms, frame.zone)}>
        <div class="card rests">
          <dl class="form rest">
            <dt>The cost</dt>
            <dd class="cost">
              {spent.figure_as_of_ms === null
                ? "You have given no cost figure."
                : "Your figure of " + stampOf(spent.figure_as_of_ms, frame.zone) + ", " + ageWords(spent.figure_as_of_ms, report.at_ms) + "." + (spent.approx ? " What was spent since is an estimate." : "")}
              {product !== null && <a href={pageUnder(product.href, "cost")}>Give a new figure</a>}
            </dd>
            <dt>The date</dt>
            <dd class="date">
              {estimate.reason === "ok" || estimate.reason === "no_rate"
                ? "A rate, not a date: the last three days, in which " + features(estimate.done_3d) + " reached done and " + estimate.regressed_3d + " regressed."
                : "There is no date to rest on."}
              {product !== null && <a href={productTab(product.href, "velocity")}>The measures, closer</a>}
            </dd>
            <dt>The record</dt>
            <dd class="record">
              As it stood {stampOf(report.at_ms, frame.zone)}, at change {report.change}. No copy of a report is kept: the record keeps every fact behind it, so{" "}
              {product !== null ? (
                <a class="again" href={pageUnder(product.href, "report") + "?at=" + report.change}>
                  this address gives it again as it was
                </a>
              ) : (
                "it can be given again as it was"
              )}
              .
              {asked !== null && product !== null && (
                <>
                  {" "}
                  This is an earlier report.{" "}
                  <a class="now" href={pageUnder(product.href, "report")}>
                    The report as it stands now
                  </a>
                </>
              )}
            </dd>
          </dl>
        </div>
      </Section>
    </>
  );
}

export const page: PageDef<Report> = {
  read: (route) => read<Report>("report", { product: route.product, at: atOf(route.address) }),
  frame: (data) => data.frame,
  nav: (): NavDef => ({ tabs: [{ key: "report", label: "Report" }] }),
  View,
};
