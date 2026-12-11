// His coding agent sessions that are open, over every Product (each Product's is its own tool): where each was opened, since when, and End.
// Read again when one is opened or ended. "Halt everything" is this place's entry of the Menu.

import { read } from "../api";
import type { Runs } from "../api";
import type { PageDef, PageProps } from "../frame/page";
import { SessionRows } from "../parts/OpenClaude";
import { Section } from "../parts/Section";
import { HaltMany } from "../parts/work";

function View(props: PageProps<Runs>) {
  const { frame, runs, more } = props.data;
  return (
    <>
      <div class="hd">
        <div>
          <div class="kind">Your own sessions</div>
          <h1>Coding agent sessions</h1>
          <p class="one">Each is its Product&rsquo;s real coding agent, held by Provost: you find it again from any browser of yours.</p>
        </div>
      </div>
      <Section page="terminals" name="sessions" title="Open coding agent sessions" fact={runs.length === 0 ? "none" : runs.length + (more ? " and more" : "")} first>
        <div class="card runs sessions">
          {runs.length === 0 ? (
            <p class="fine">Open one from the Menu at a Product, a Feature or a Task, or with &ldquo;Open its session&rdquo; on a run that has ended.</p>
          ) : (
            <SessionRows rows={runs} now={frame.now_ms} zone={frame.zone} again={props.again} named />
          )}
          {more && <p class="fine">There are more than are listed here.</p>}
        </div>
      </Section>
      <div class="col">
        <p class="fine">
          What you type in a session reaches that session only. It is not kept as your words; to make a thing stand, tell Provost. No limit bounds a session of yours, and its cost is not
          counted by run.
        </p>
      </div>
    </>
  );
}

export const page: PageDef<Runs> = {
  read: () => read<Runs>("runs", { kind: "terminal", state: "live", limit: 200 }),
  frame: (data) => data.frame,
  // The Menu's entry of this place: "Halt everything", while a session is open. Once it has gone through the list is
  // read again and the Menu closes; a refusal leaves it open, with the kernel's words.
  menu: (data, _route, at) =>
    data.runs.length === 0 ? null : (
      <HaltMany
        label="Halt everything"
        title="End every session here, and stop every agent of every Product; each Product is paused until you press Resume"
        again={() => {
          at.again();
          at.close();
        }}
      />
    ),
  View,
};
