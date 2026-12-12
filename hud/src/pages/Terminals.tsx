// His coding agent sessions that are open, over every Product (each Product's is its own tool): where each was opened, since when, and End.

import { read } from "../api";
import type { Runs } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { SessionRows } from "../parts/OpenClaude";
import { Section } from "../parts/Section";
import { usePagination } from "../parts/Collection";
import "./detailPages.css";

function View(props: PageProps<Runs>) {
  const { frame, runs, more } = props.data;
  const { visible, pager } = usePagination(runs);
  return (
    <>
      <div class="overviewHead">
        <h1>Coding agent sessions</h1>
        <div class="tools"><a class="btn sm" href="/">Products</a></div>
      </div>
      <Section page="terminals" name="sessions" title="Open coding agent sessions" fact={runs.length === 0 ? "none" : runs.length + (more ? " and more" : "")}>
        <div class="card runs sessions">
          {runs.length === 0 ? (
            <p class="fine">Start a session from a Product’s Runs tab or from Record actions on a Feature or Task. You can also reopen a finished Run’s session.</p>
          ) : (
            <SessionRows rows={visible} now={frame.now_ms} zone={frame.zone} again={props.again} named />
          )}
          {pager}
          {more && <p class="fine">Showing the first {runs.length} open sessions.</p>}
        </div>
      </Section>
      <p class="fine sessionNote">Messages here stay in the session. Tell the Provost Agent to keep an instruction. Run budgets and limits do not apply to your sessions.</p>
    </>
  );
}

export const page: PageDef<Runs> = {
  read: () => read<Runs>("runs", { kind: "terminal", state: "live", limit: 200 }),
  frame: (data) => data.frame,
  View,
};
