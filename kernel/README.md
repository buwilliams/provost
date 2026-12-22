# The kernel

One Rust workspace. The one binary is `provost`. With no word, in a terminal, it is everything at once: it
starts the kernel (or joins the one running), which serves the UI, and opens the TUI, signed in; leaving the
TUI that started the kernel stops it (item 243; `../provost` at the top of the clone is the same, building
first what is not built). Beside that it is the kernel alone (`provost serve`, for a host or where nobody
sits at a terminal), the link that sets the browser's password (`provost setup`), the runner on another
machine (`provost runner`), the TUI as a client of a kernel elsewhere (`provost tui`), and a subcommand for
every command of the one list, which calls the running kernel.
The HUD is the UI and the TUI: a UI in a browser, whose pages are built apart, in `../hud`, and served
by the kernel (a released program holds them inside itself; one built from source serves them from a folder);
and a TUI in a terminal, which is in this workspace (`crates/tui`).
There are four ways in to the one list of commands, the four Surfaces: the HUD, MCP,
the API and the CLI. The Human Interface is one (items 229, 231, 239, 241).
Where this page or the code says "(item n)", it points to the record of the owner's decisions, and "the audit of 2026-12-08" is an independent audit of Provost against that record; both are kept privately.
"He" on this page and in the code's comments is the owner: the one person a Provost answers to. Where you run it, that is you.

## Upgrade a stopped home

Opening a home upgrades the specifications and Variations of its locally held Products automatically.
To run the same migration offline, stop Provost and run `PROVOST_HOME=/absolute/path/to/home target/release/provost migrate` from `kernel/`.
This command takes the home lock, checks each Product in the local registry and reports the results.
It starts no server or agents and leaves commits local for the next normal push.
A read-only Product needs the machine holding it to migrate it, or an explicit takeover.

## What is here

- `crates/model`: the contract as types, and the measures (Velocity, Pace, the estimate) as plain functions. No clock, no I/O.
- `crates/store`: the flat files (`.provost/facts`), the documents (`.provost/specs`), the database built from them, git, and `own/`. The only code that writes a fact.
- `crates/front`: the one list of commands (`src/commands/`, one file each) and the one path every call takes; a run's row, its token and its agent package (`runs.rs`, `package.rs`); the port the runner implements (`RunnerPort`); his words, Provost's replies, what stands and "take it back" (`words.rs`); what changed, his marks on it and each line's DEV (`changes.rs`); the caller his window on DEV is (`window.rs`).
- `crates/clock`: every duty with a time on it (the push to the remote, the second look at a claimed landing, asking each registered DEV which commit it serves, counting what a variation's DEV and each machine of a Product cost while they are up, watching a DEV he took off until it no longer answers).
- `crates/runner`: the kernel's fourth part, not a surface: it starts, watches, wakes, stops and ends runs. `adaptor.rs` is the table (one row for each agent tool: `claude`, `codex`, `antigravity`), `stream.rs` reads Claude Code's stream, `codex.rs` Codex's and `antigravity.rs` Antigravity's, `rates.rs` holds the published rates a cost in tokens is counted at, `copies.rs` the working copies, `local.rs` the loop on the kernel's own machine, `wake.rs` the waking of a line's session, `talk.rs` Provost's turns on his words, `restart.rs` what a start puts right, `remote.rs` the loop of `provost runner`, `wire.rs` its two calls, `far.rs` the kernel's side of them and the machine not heard from.
- `crates/rest`: the routers: `/api` made from the list, `/stream`, each terminal's output, the runner's two calls, the HUD's files, and the door of his window on DEV (`window.rs`).
- `crates/mcp`: `/mcp`, the agents' tools made from the same list (token only).
- `crates/cli`: the command line, made from the list.
- `crates/tui`: the TUI, the HUD in a terminal: the same words, counts and acts as the UI, as numbered nested menus read from the top down (items 243 to 245). It is a client of a running kernel over the API, signed in as him, and names the front door and nothing else of the kernel. `client.rs` and `live.rs` speak to the kernel, `place.rs` reads the HUD's addresses, `app.rs` is the state and the one loop, `menu/` the one screen every page is drawn as (`draw.rs` the drawer and what gives way in a short window, `keys.rs` the keys, `stack.rs` the way he came, `status.rs` the one status line, `text.rs` long text by the screenful), `colour.rs` the dark and the light colours and how the mode is known, `say.rs` typing to Provost and its replies, `dev.rs` "See it on DEV", `host.rs` what the program that started it gives it (its sign-in, the web address, what runs, the stop), `pages/` one file for each of the HUD's 25 routes, `parts/` what pages share, `words/` the HUD's sentences held in Rust, `app/sessions.rs` the session tabs and terminal pane, `leave.rs` the terminal given back as it was found.
- `crates/provost`: the binary, and the end-to-end tests. `start.rs` is the bare command (find the kernel or start it, sign the TUI in, the last words), `terminal.rs` the kernel's side of it (`<home>/own/terminal.sock`), `serve.rs` the kernel, `setup.rs` the setup link, `update.rs` the update on opening (a released program looks for a newer release at each start of the kernel, keeps it beside itself as `provost.new`, and the next start takes it up; item 252).
- `fixtures/lantern.json`: the made-up Product the tests and the demonstration load.
- `fixtures/fake-agent.sh`: the stand-in agent of the tests and the demonstration. It takes Claude Code's flags, reaches no model and spends nothing. It plays a line's coordinating session and the agents it starts, one for each Feature (each takes its Feature, reads the agent package it is handed, records Tasks and marks its own Feature done, or says why it cannot go on; the session lands each pass, and marks done a Feature whose agent did not), a run of the kernel's own for one of its jobs, a turn of Provost on his words, the study of a Product brought in and the run that formalizes one; the words and roles it answers to are listed at its top.
- `fixtures/made-up-dev.mjs` and `fixtures/dev-page/`: a made-up DEV for the scratch Product (node, no packages): one product screen, and `/version`, which answers the commit a file names.
- `fixtures/lantern-deploy/dev.sh`: the scratch Product's own made-up deploy step. Committed into a scratch repository as `deploy/dev.sh`, `up <line>` serves that line's made-up page on a port of this machine and `down <line>` ends it. Nothing is deployed anywhere.
- `fixtures/old-shape/`: Thimble, a made-up recipe box in an older shape, for bringing a Product in: a few files of code, `NOTES.md` (its file of record: features under its own numbers, one line with no number, and a hand-typed "3 of 5 done" that its own list contradicts), a tool and a build that read that line, and a deploy done by hand. It is plain files here; the tests and the demonstration make a git repository of a scratch copy.

## Build

From the repository's top folder:

    (cd kernel && cargo build --release)        # the binary: kernel/target/release/provost
    (cd hud && npm ci && npm run build)         # the pages: hud/dist

## Test

A few of the runner's tests are timed (a run waiting for room, a line landing, a second machine). On a busy
machine one may fail; it passes when run again alone: `cargo test -p provost-runner --test <name>`.

    (cd kernel && cargo test --workspace)                    # every crate; about two minutes
    (cd kernel && cargo test --workspace --no-fail-fast)     # the same, going on past a failure to show them all
    (cd kernel && cargo test -p provost-model)               # one crate (also provost-store, provost-front, provost-clock, provost-rest, provost-cli, provost)
    (cd kernel && cargo test -p provost --test e2e_watch)    # the first step through the binary: load, read every view, check the figures
    (cd kernel && cargo test -p provost e2e_restore)         # a second home built from the remote alone
    (cd kernel && cargo test -p provost-front --test runs_rows)        # a run's row and token; a Feature taken, its pass and its agent package
    (cd kernel && cargo test -p provost-front --test runs_money)       # work stopped at a budget, a limit of his and a due date, and going on when he raises or moves it
    (cd kernel && cargo test -p provost-runner --test runs_bounds)     # a remote that is gone tried three times; a limit lifted wakes the line; his take-over waits for the halted process
    (cd kernel && cargo test -p provost-runner)                        # the runner with the stand-in agent: runs, trouble, his word, restart, a second machine
    (cd kernel && cargo test -p provost-runner --test remote_machine)  # a line moved to a second runner and back; not heard, lost, the ask
    (cd kernel && cargo test -p provost-runner --test last_pass)       # a Feature with no Task is taken and done; a sign-in that ran out is one ask; a run's row names its model
    (cd kernel && cargo test -p provost-runner --test runs_session)    # one session, an agent for each Feature at once; stopped at the budget and going on when he raises it
    (cd kernel && cargo test -p provost-mcp)                           # the agents' tools
    (cd kernel && cargo test -p provost --test e2e_runs)               # a session, a Feature taken, a landing, through the binary
    (cd kernel && cargo test -p provost --test e2e_two_machines)       # `provost serve` and `provost runner` as two processes with two scratch homes
    (cd kernel && cargo test -p provost --test e2e_step)               # unattended work whole through the binary: a Feature worked on Lantern read back on every view, his session, a halt
    (cd kernel && cargo test -p provost-front --test speak_words --test speak_stands --test speak_package)   # his words kept, replies, what stands, take back, the turn's agent package
    (cd kernel && cargo test -p provost-front --test needs_asks --test needs_give)   # the list, decide, park, give, defaults, standing answers, secrets
    (cd kernel && cargo test -p provost-store --test own_secrets)      # a secret locked in own/, and in no file as it was given
    (cd kernel && cargo test -p provost-runner --test talk_turns)      # a turn of Provost by the stand-in; his words reach the work; held picked up
    (cd kernel && cargo test -p provost-front --test vet_changes)      # what changed, seen, vetted, on DEV
    (cd kernel && cargo test -p provost-clock)                         # the duties, the DEV ask among them
    (cd kernel && cargo test -p provost-clock --test clock_machines)   # a Product's machine recorded up, counted under the caps, the ask at a cap; no ask for a cap where none is set
    (cd kernel && cargo test -p provost-front --test money_figures)    # machines in the agent packages and a load; "no figures yet"; "~" until he vets; a Release made from his words
    (cd kernel && cargo test -p provost-rest --test window)            # the window's door: the frame, the code, what its session may and may not
    (cd kernel && cargo test -p provost --test e2e_speak)              # speaking, through the binary: answered, placed, worked, stands, decided, taken back
    (cd kernel && cargo test -p provost --test e2e_vet)                # vetting, through the binary, with the made-up DEV (needs node; skipped without)
    (cd kernel && cargo test -p provost --test e2e_views)              # speaking and vetting read back view by view, by the API and the CLI: one figure everywhere
    (cd kernel && cargo test -p provost-front --test lines_make --test lines_aside)       # a variation started, seen, set aside, brought back, deleted
    (cd kernel && cargo test -p provost-front --test dev_choice && cargo test -p provost-clock)   # his control of a variation's DEV: forms, preview, press, off, cost, the asks
    (cd kernel && cargo test -p provost-front --test choose_main --test choose_compare)   # choosing, landing, going back; the side-by-side read
    (cd kernel && cargo test -p provost-store --test facts_variations)                    # the database built again from the flat files, with variations
    (cd kernel && cargo test -p provost-front --test bring_rows)                          # a Product from a spec and one brought in: the rows, the refusals, the remote
    (cd kernel && cargo test -p provost-runner --test lines_runs --test lines_dev --test lines_land --test bring_runs)   # the same with the stand-in agent
    (cd kernel && cargo test -p provost --test e2e_variations)         # variations whole, through the binary, with the made-up deploy step (its DEV parts need node; skipped without, and said)
    (cd kernel && cargo test -p provost --test e2e_bring)              # Thimble brought in through the one box, vetted, deleted with its code untouched; a Product from a pasted spec
    (cd kernel && cargo test -p provost-front --test secrets_struck)   # a secret's value struck from the facts, the remote, the stream and every read
    (cd kernel && cargo test -p provost-front --test record_ruled --test restore_runs)   # the remote's branch moved: both ends, his ruling; live runs closed at a take-over
    (cd kernel && cargo test -p provost-front --test delete_preview --test speak_file --test lines_asks --test setup_links)
                                                             # what a delete would remove; a file given with words; asks and tokens on a variation's line;
                                                             # setup links made since the password
    (cd kernel && cargo test -p provost --test e2e_host --test deploy_files)   # as on a host: a private remote reached by the credential given, a key that pays; the files under deploy/
    (cd kernel && cargo test -p provost-runner --test runs_copies)     # a copy of a run's own is made only where he opens a terminal on a run; one that still stands is closed at the next start
    (cd kernel && cargo test -p provost-front --test product_showed)   # which kinds of speed check count
    (cd kernel && cargo test -p provost-tui)                 # the TUI: each page drawn from a kernel started in the test, walked by keys; the HUD's words held
    (cd kernel && cargo test -p provost --test tui_pty --test tui_motion --test tui_run --test tui_stops --test tui_talk --test tui_brought --test tui_program)
                                                             # the built `provost tui` driven by real bytes in a pseudo-terminal, ended and stopped from outside,
                                                             # and followed with the stand-in agent at work
    (cd kernel && cargo test -p provost --test start_program)          # the one command: first start, joining, each way of leaving, a killed terminal, the script that builds
    (cd kernel && cargo test -p provost --test update_program)         # the update with the built program: a build from source asks nothing; what waits is taken up at the two
                                                             # places and nowhere else; what waits and is no newer Provost is removed; two starts at one moment
    scripts/release.sh build /tmp/provost-n && scripts/test-install.sh /tmp/provost-n/$(scripts/release.sh asset)
                                                             # (from the top folder) the one-line installer and a released program against a stand-in release on
                                                             # this machine, in a scratch HOME; without the program, the installer alone
    scripts/test-update.sh <program n> <program n+1>         # the whole path a person takes, with two released programs of two versions: the one line pasted,
                                                             # provost typed, a newer release published, the line in the TUI and the UI's frame, the take-up
    scripts/tui-walk.sh                                      # (from the top folder) the TUI and the one command walked in a tmux server of its own, every screen kept under /tmp/tui-menu-walk
    (cd hud && npm test)
    node hud/dev/browser-check.mjs http://127.0.0.1:8791 <the password> /tmp/provost-shots glance=/ product=/p/lantern window=/p/lantern
                                                             # against a running kernel (the demonstration): signs in, photographs
                                                             # the views named and signs out, by the pages' own forms in a real Chrome
    node hud/dev/browser-check.mjs http://127.0.0.1:8791 <the password> /tmp/provost-shots-use use=/p/lantern/f/FEA-9
                                                             # speaking and vetting used by the pages' own controls (it changes that Lantern)
    node hud/dev/browser-check.mjs http://127.0.0.1:8791 <the password> /tmp/provost-shots-6 variations=/p/lantern/variations 'feature=/p/lantern/variations?of=FEA-9' brought=/p/thimble/brought 'flip=/p/lantern/f/FEA-9?v=4' use6=/p/lantern
                                                            # flip: the window over variation A's DEV, its switch pressed, arriving on the
                                                            # main line's DEV; use6: step 6 used by the pages' own controls
                                                             # the side-by-side pages and what Provost made of Thimble
    node hud/dev/browser-check.mjs http://127.0.0.1:8791 <the password> /tmp/provost-shots-last last=/p/lantern
                                                             # what the last pass added, used by the pages' own controls: the glance saying
                                                             # whose work is held, Pause and Resume, Emergency stop with confirmation, the mic's
                                                             # notice, a file given with words, a document edited and saved, "Delete…" opened
                                                             # to the kernel's preview and cancelled, the machines on Cost, the record's
                                                             # notices on History, a token's line, a run's model, Leaving (it changes that Lantern)

Tests use made-up data and scratch folders only; none touches the real home, and none starts a real
agent tool: the program started is `fixtures/fake-agent.sh`, or a path that does not exist.

## Run

    ./provost                                          # from the top of the clone, in a terminal: builds what is missing, then everything below

    H=$(mktemp -d)
    PROVOST_HOME=$H kernel/target/release/provost      # the same, built already: the kernel, the UI and the TUI; q leaves and stops it

**The bare command** (`crates/provost/src/start.rs`, item 243). In a terminal, `provost` with no word reads the
kernel's own settings and connects to `<home>/own/terminal.sock` (mode 0600, inside `own/`, 0700). If nothing
answers it starts `provost serve --for-terminal` in a process group of its own, with its output appended to
`<home>/serve.log`, and waits for the socket; if the kernel ends first, the log's last lines are printed and the
command stops. It says `hello`, and is answered with a session, the address to show, whether a password is set, and
its role; then it opens the TUI on the first screen, which says the web address. The socket's other requests are
`session` (a fresh one, after the kernel ended the old: setting the password ends every session), `setup` (the
link that sets the browser's password, as `provost setup` prints), `leave` (what runs, as the kernel counts it),
`stop` and `keep`. No public route was added: whoever can open `own/` could already take a setup code.

- **The one that started it stops it.** A kernel started `--for-terminal` has one starter's place, taken by the
  first `hello`. Leaving that TUI (`q`, Ctrl+C) stops the kernel cleanly, as Ctrl+C on `provost serve` does. While
  an agent works or an interactive session is open it asks first: stop the work and leave, keep Provost running in
  the background, or stay (item 244).
- **Every other TUI joins,** and leaving it stops nothing (item 245). A kernel started by hand with
  `provost serve` has no starter's place: every TUI joins it.
- **Kept in the background, or the starter's terminal gone with work running:** the place is empty, and the next
  `hello` takes it; the first screen then says since when Provost was left running.
- **The starter's terminal gone with nothing running,** or a kernel started for a terminal that never says
  `hello` within 30 seconds: the kernel stops itself.
- **Not in a terminal,** the bare command prints the command line's usage and starts nothing, as before.

**The update on opening** (`crates/provost/src/update.rs`, item 252). Only a released program does any of the
looking: one built by `scripts/release.sh`, which sets `RELEASE_ASSET` on its one build command and so also puts
the UI's pages inside the program. One built from source asks nothing of anybody.

- **The look.** Once at each start of the kernel, in a thread nothing waits for, after everything answers: it asks
  the releases for `VERSION`; where that is newer by number it downloads `SHA256SUMS` and its own program beside
  itself, compares the SHA-256, writes the file through to the disk, runs it once (`--version`), and keeps it as
  `provost.new`. Whatever goes wrong, the file is deleted, the program stays, one line goes to the kernel's log
  and nothing is shown. `PROVOST_UPDATE=off` stops the look. A folder that cannot be written downloads nothing,
  and a program that waits in one is not said to be ready.
- **How he is told.** Every `frame` carries `"update": "0.2.0"` from then on, and the stream's `hello` names it
  too; open pages are told to read again (`products`, and each Product's `record`), so a screen where nothing
  else changes still comes to say it. The UI says in its top bar, and the TUI on its first screen and on the
  question asked on leaving: "Provost 0.2.0 is ready. Quit and start provost again to use it." A TUI whose
  leaving stops nothing (it joined, or it is `provost tui`) says "Stop Provost and start it again to use it."
  The last words of the TUI that stops the kernel: "Provost 0.2.0 is ready: the next start uses it."
- **The take-up,** in any build, at two places only: the bare command when no kernel answers for the home and
  none holds it, before it starts one; and `provost serve` once it holds the home's lock. What waits is asked
  its version first: a Provost that is not older than this one is renamed over the program, and the program is
  run afresh at its resolved path with the same words; anything else (an empty or cut file, a text, an older
  Provost) is removed, one line says why, and this program goes on. Never under a running kernel, which puts
  its own folder first on every run's PATH; never where a kernel is joined. A start that finds its own file
  replaced by another start at the same moment runs the program now in its place.

**The kernel alone,** for a host, a test, or an agent with no terminal:

    PROVOST_HOME=$H kernel/target/release/provost serve     # http://127.0.0.1:8790; the pages are found in hud/dist of the clone
    PROVOST_HOME=$H kernel/target/release/provost setup     # in a second terminal: prints the one-time link that sets the password

`setup` asks the running kernel through `<home>/own/setup.sock`, which hands over a fresh code and the origin it
really serves on, so the link opens whatever port this terminal's own settings name. With no kernel running it
prints no link and exits 1. Just after a start it waits up to five seconds for the socket. `serve` stops cleanly
on Ctrl-C, on `kill -TERM` and when its terminal is closed (a hang-up). `provost --version` prints the build.
The oldest Rust that builds it is 1.89 (`rust-version` in `Cargo.toml`).

**A stand-in agent.** At its start `serve` asks the agent program its version; one that answers `stand-in ...`
(as `fixtures/fake-agent.sh` does) is a stand-in, and anything else, a program that is not there or does not
answer in three seconds among them, is taken as real. With a stand-in, every frame carries `stand_in: true`, the
UI says "A stand-in agent is playing" in the left rail and the TUI on its first screen, and the cost of
each run it worked is marked "(made up)" (a run's `model` is `stand-in`). A home a stand-in served holds
`own/served-by-stand-in`; `serve` refuses to start it with a real agent, with a sentence, unless it is started as
`provost serve --after-stand-in`, which takes the mark away.

**The TUI** (`crates/tui`, items 227 and 243 to 245). In the [terminal workspace](../RUNBOOK.md#in-a-terminal-and-from-a-phone),
choose **Provost** or a Product in the left rail. Its menu opens above the list of live sessions across Products.
Collapse either section independently. The live agent fills the remaining space, with tabs for the current Product.
Use **Ctrl+]** to switch between the menu and agent. To connect to a kernel elsewhere, run

    PROVOST_URL=https://<its address> kernel/target/release/provost tui    # asks for the password once; q leaves, and stops nothing

The following notes describe the classic numbered layout (`PROVOST_TUI=classic`).

- **One layout at every size** from 40 columns by 10 lines (inside tmux, which keeps a line, 40 by 11); smaller, it
  draws one sentence. Text is never wider than 76 columns. Line 1 is the way he came
  (`Products > Lantern > Needs you`), cut from the left when long. Line 2 is the one status line: Velocity, Pace,
  the Estimate and what needs him, in short. Then what the screen says, the numbered items, a line of lettered
  acts where the screen has them, and the keys.
- **The keys.** A digit opens its item at once. Esc, or `0`, goes back exactly one level. Up and Down, or `p` and
  `n`, turn the page of a list (nine rows a page) or a text. Tab opens the line to type to Provost at that level;
  Enter sends, and the reply opens on a screen of its own. A letter of the acts line opens a field, a screen or a
  `1 Yes` / `2 No`, and never changes anything by itself. `q` or Ctrl+C leaves. Nothing is highlighted, and no
  mouse is captured, so the terminal's own selecting and Ctrl+click work.
- **The colours.** No ground is ever painted and nothing is reversed; plain text is the terminal's own colour.
  Four roles take tints of the website's walnut, for a dark and for a light terminal: quiet words, headings and
  links, what needs him (always with `!`), a refusal (always with `×`). The mode is `PROVOST_TUI_MODE` (`dark`,
  `light`) if set; else what the terminal answers when asked its ground colour before the TUI takes the screen;
  else dark. 24-bit values where `COLORTERM` says so and not under tmux, the 256 colours otherwise. `NO_COLOR`
  gives none, with bold and underline kept.
- **Budgets.** A Product's own budget is shown, set, changed and lifted under the Product's "Cost and limits",
  item "Budget and dates"; each open Release's row there opens that Release's form. A box that opens on what
  stands is typed over: the first key takes the place of the figure, and Backspace empties it. A spent budget
  does not stop a turn on his words (item 246): "Provost Agent" says so, with the item that goes to where the
  budget is raised.
- **A Markdown document** is read plain (`parts/markdown.rs`): headings bold with their `#`, bullets, strong in
  bold, code in its ticks or behind `│ ` on every row, links as their words and then the address. Edit shows
  the source.
- **Sessions** open below the menus at 76 columns by 28 lines or larger. F6 expands or restores the split.
  Ctrl+] switches focus. In smaller windows the focused view fills the screen. The pane follows the current
  Product, Variation and record. Navigation can show a live session without starting or resuming one.
  From a menu, press / for Sessions, + for a new conversation, [ or ] to switch live sessions here and - to detach.
  The first message names the conversation. Choose **View Runs** next to its title to inspect that conversation
  without resuming it. Press f to see all Runs again. Use the terminal's paste command for text. Shift+Enter
  inserts a line break when the terminal reports that key separately and the agent supports it.
- **Its sign-in.** Under the bare command the kernel gives it, with nothing typed. Under `provost tui` it asks for
  the password and keeps the sign-in in `~/.local/state/provost/tui-session` (or under `XDG_STATE_HOME`), mode
  0600, one line for each address, emptied at "Sign out". It does not send a password in the clear to an address
  that is not this machine.
- **What it replaced.** The first TUI was a frame of three columns (a rail of stops, the page, "Provost Agent")
  under a banner, on a painted ground, with a highlight moved by the arrows and Tab going round the parts, and a
  narrow form showing one part at a time. He called it unusable (item 243). All of that is removed: `src/frame/`,
  `src/palette.rs`, `src/pages/sheet.rs`, the two forms, the parts bar, the highlight and the mouse. What speaks to
  the kernel, the words, the reads and the acts were kept.

Make a Product, and make a token on the Tokens page. With the token:

    export PROVOST_URL=http://127.0.0.1:8790 PROVOST_TOKEN=<the token>
    kernel/target/release/provost commands            # the list: who may call each, and which are not built yet
    kernel/target/release/provost place --product <id>
    kernel/target/release/provost feature status --product <id> --feature FEA-1 --from planned --to building

Settings, each from the environment or `<home>/settings.json`: `PROVOST_HOME` (default `~/.local/share/provost`),
`PROVOST_PORT` (8790), `PROVOST_LISTEN` (127.0.0.1), `PROVOST_ORIGIN`, `PROVOST_HUD` (with none: a released program serves the pages it holds inside itself; one built from source looks for `hud` beside the binary, `../share/provost/hud`, then `hud/dist` of the clone it was built in),
`PROVOST_UPDATE` (`on`; `off`: a released program does not look for a newer release when the daemon starts. One built from source never looks), `PROVOST_RELEASES` (where releases are asked for, in place of the public repository's: for proving the update against a stand-in release),
`PROVOST_TZ` (with none: this machine's own zone, from `/etc/timezone` or where `/etc/localtime` leads; UTC if neither names one),
`PROVOST_BILLING` (`metered` or `subscription` for new Products, see [payment and retries](../RUNBOOK.md#how-you-pay)),
`PROVOST_PUSH_SECONDS` (10), `PROVOST_UNPUSHED_MAX` (1000), `PROVOST_AGENT` (configured program, initially
`claude`, with the environment taking precedence over the [saved system default](#agent-profiles)),
`PROVOST_STARTS_PER_MINUTE` (none), `PROVOST_DEV_SECONDS` (60: how often a registered
DEV is asked which commit it serves), `PROVOST_DEV_COST_MINUTES` (60: how often a variation's DEV that is up is
costed), `PROVOST_LOCK_KEY` (the key his secrets are locked with, at least 16
characters; with none the kernel makes `<home>/own/lock.key`, mode 0600, at the first secret given), `PROVOST_PAID_BY` (who the place says pays for
runs on the kernel's machine, as each run's row records it: `sign_in`, the default, the tool's own sign-in; `api_key` and
`sign_in_token`, for a host, a key or a token given as the host's secret; it changes nothing a run is given),
`PROVOST_GIT_CREDENTIAL` (from the environment only, `https://<user>:<token>@<host>`: the cloud's way for git to reach a private
remote on a host where git has no login of its own; where it is not set, nothing of it is used and git works as the machine has
it; `crates/store/src/credential.rs`, and `deploy/README.md`). The command line reads `PROVOST_URL`,
`PROVOST_TOKEN` and `PROVOST_KEEP`. `provost tui` reads `PROVOST_URL` (with none: `http://127.0.0.1:8790`); the bare
command does not, and goes by the kernel's own settings. Both read `PROVOST_TUI_MODE` (`dark` or `light`). The TUI signs
in as him and carries no token. A setting the kernel does not know is refused at start; `PROVOST_BRIEF_BYTES`
(`brief_bytes` in the file), which it once read and reads no more, is left alone, so a home or a launch environment
that still carries it starts. The limits he sets
(a sum for a stretch away, the minutes a run may be silent, a machine's runs at once, its floors of memory and
disk, the minutes after which it is lost) are not settings: they are rows, changed with `limit`.

## Sources

Sign in with `provost tui` to use the owner CLI. `provost source --path FILE` saves the original in 2 MiB chunks, then automatically asks the default Agent to organize it. **This can use credits.** Each file can be up to 1 GiB. Add `--text` for guidance or `--product`, `--thing` and `--line` for existing work. Add `--background true` to get a saved `source` and a `job` immediately after transfer. Follow it with `provost sources --jobs true`. By default the command waits and returns the saved `source`, a `message` and the resulting `plans`. If organizing fails, the error includes the saved Source ID so you can try again without uploading the file.

```sh
provost source --path ./walkthrough.mp4 --text 'A new reader should be able to share a book in under a minute.'
provost sources --plan PLN-…
provost source --action apply --plan PLN-…
provost source --path ./feedback.md --product library --thing FEA-1 --line 1
provost sources --product library --thing FEA-1
```

To organize several saved Sources together, choose up to 40 IDs. Use `--plan` to revise an open proposal.

```sh
provost source --action add --text 'Readers want to share books by link.'
provost sources
provost source --action organize --ids '["SRC-…","SRC-…"]'
provost source --action organize --ids '["SRC-…","SRC-…"]' --plan PLN-… --text 'Only plan sharing by link.'
```

The signed owner API uses `GET /api/sources` and `POST /api/source` with an `Idempotency-Key` header on changes. Use `provost source --help` for fields. For example, to add a note before making any Product send `{"action":"add","text":"Readers need to share a book."}`. To upload bytes send `action=upload`, a filename in `name`, total byte `size`, byte `offset` starting at zero and standard base64 `data`. Until the final response includes `source`, send the returned `upload` and `offset` with the next chunk. Give each chunk a new key and reuse it when repeating that chunk. A caller supplies no server path. `GET /api/source/file?id=SRC-…` streams one original to the owner and supports byte ranges.

For background organization, include the same client-generated `job` (`JOB-` followed by 32 hexadecimal digits), `total` (1–40 files) and work context on every upload request. Set `part` to the file’s zero-based index. The last chunk of the last file saves the receipt and queues the batch together. To queue previously saved Sources, send `{"action":"organize","background":true,"ids":["SRC-…"]}`. Use `GET /api/sources?unassigned=true` to find material awaiting a Product.

Read `GET /api/sources?jobs=true` or run `provost sources --jobs` to see progress, errors and IDs for saved Sources and proposals. Once queued, a batch continues after the browser closes. On restart, the daemon resumes queued batches and marks interrupted reading or organization as failed to avoid repeating a billable turn. A transfer idle for five minutes appears interrupted. Send `{"action":"retry","job":"JOB-…"}` to organize the files already saved with the current system default. Upload any unfinished files again. Use `dismiss_job` to remove the status while keeping Sources and proposals.

Saving keeps original bytes in `own/sources/` and readings, metadata, proposals and receipts in the installation database. Organizing runs the default agent on selected material and a bounded description of existing work. This can use credits. For a new destination, Provost creates a paused Product using the system default. The returned plan has `status: "applied"`, `created_product: true` and the new `product` ID. Its work, citations and links to the originals are saved. For an existing Product the owner can revise, dismiss or apply the proposal. Applying it records the work and citations on the selected line. A direct link carries the owner's attribution without creating work. See [local readers](../docs/sources-media.md) and [working with Sources](../RUNBOOK.md#working-with-sources).

### Reading Sources with a Product token

A Run can revisit the material behind the work. The starting package includes a bounded inventory and excerpts, with a pointer to anything left out. Agents [judge relevance](../design-process.md#where-judgment-belongs) in light of the owner's goal. A generated document remains an agent interpretation when the owner applies a plan or makes a variation. `provost spec read --name spec.md` identifies the author of the current revision.

- `provost sources` lists IDs, names, types, origins when known, sizes, availability and reading warnings. Add `--thing FEA-1` to narrow the list to that record.
- `provost sources --id SRC-…` returns the saved reading, links on this line and any guidance shared with this selection. Guidance for a batch split across Products stays private to the organizer. Warnings describe incomplete readings. Use a pipe or a private temporary file to examine long responses.
- `provost sources --id SRC-… --offset 0` returns up to 2 MiB of original bytes as base64 `data`. Decode each chunk separately. Request the next returned `offset` until it equals `size`. The original can be longer than its reading.

These reads use the token's Product and variation, including direct saves, explicit links and all inputs of applied plans visible at the fork. A proposal by itself grants no access. An agent cannot use this command to list unassigned material, jobs or plans, follow another line, or change the library. The owner download endpoint still requires a signed-in owner. Restoring the Git record alone can leave a citation whose original is unavailable on this machine.

Run packages and tool output can include Source material. Agents can read a Run’s details on their own line and compare activity through `provost runs`. Owners can open Runs on every variation.

### Organizing work

When a new plan includes Features, each Feature has an Outcome in `parent` and can name the Release by its local `release` reference. If a plan omits a Release, Provost creates an undated initial Release from the cited Features. Its citations label this grouping as an inference. Filing reference material alone creates no planned work.

If an earlier version split an upload into pending new Products, the owner can combine the whole batch in an empty, paused Product created from a spec. Run `provost source --action combine --job JOB-… --product PRODUCT_ID` or send the same fields to `POST /api/source`. Optional `text` supplies a unified description. Provost keeps the spec, original files, questions and citations, uses the saved plans and retires a waiting first planning Run. It refuses a repository import, work already underway or an existing plan. No Agent turn is needed.

## Agent profiles

The owner manages reusable commands in [Agent profiles](../RUNBOOK.md#agent-profiles). Provost seeds the local list once, even if the owner later deletes every entry. `GET /api/agents` lists the profiles and `default_agent`. `POST /api/agent/save` takes `name` and `command`, plus the profile ID for an edit. `POST /api/agent/delete` takes its ID.

Use `provost agent default --id PROFILE_ID` or send `{"id":"PROFILE_ID"}` to `POST /api/agent/default`. The saved choice applies to Sources, conversations outside a Product and new Products unless explicitly overridden. Existing Products keep their settings. Use `provost agent default --reset` or `{"reset":true}` to return to the configured program. Choose another default or reset before deleting the selected profile.

The default agent works in the Provost workspace without a Product token when no Product is selected. In a Products conversation, a new Product request returns `created_product` with `id`, `name` and `href`. The kernel creates it locally with the system default and work paused. The owner’s message and the generated spec are stored separately. Repository imports return `creation` with `bring: true` for review. On Agent profiles the agent can return a validated `profile`. Only saving writes the profile. Source organization and the standalone `agent draft` command run in temporary directories.

When `frame.home_runs` is true, the signed-in owner can send `{"text":"What can I do?","home":{"scope":"products","queue":true}}` to `POST /api/say`. Use the same idempotency key to retry a lost receipt. The response contains a saved `turn` with a local Run number. Use `scope: "profiles"` with an optional selected `profile` to discuss Agent profiles.

Read `GET /api/conversation?home=products` or `?home=profiles` for `turns` and `more`. Add `&before=31&limit=30` for an older page or `&run=RUN-31` for one Run. The owner’s local database (`own/own.db`) keeps the two histories separate from Product records. The read shows the attachment name and omits its contents. States are `queued`, `working`, `answered` and `failed`. A single worker takes messages in order and supplies up to ten earlier successful exchanges from that scope. Restarting resumes queued messages and marks an interrupted Run failed to avoid repeating work. Older clients that omit `queue` still supply their own recent history and wait for a synchronous reply.

The owner’s `configure` returns `profiles` and the matching `agent_profile` ID, or null if the current settings have no match. Both `make` and `change` accept `agent_profile` and copy the tool, executable and optional model. A profile with no model clears any previous model. Local profile names and IDs stay out of the Product record. Agent tokens cannot select a profile or read the owner’s list. Billing defaults apply at creation. Switching profiles preserves billing unless the owner also changes it. Restores keep their recorded settings.

## From the working branch to production

For owner delivery and planning commands, sign in with `provost tui` first and use a shell without `PROVOST_TOKEN`. An agent token always uses its own permissions.

The Product has one integration branch for agent work. New plans use `provost-work`. Bringing in a repository normally creates `provost-main-line` from its default branch. Existing working branches stay in place. The destination for code is always Git `main`. Selecting a variation as the new line of work and advancing `main` are different operations.

The coordinator combines wanted changes on the working branch, preserves unfinished work and runs the release checks there. Record the full suite last, with its actual counts. For example, if all 42 tests passed on the pushed commit, the agent can run

```sh
provost check record --product library --kind full --name "Release suite" --by coordinator \
  --bar prod --complete true --passed 42 --commit "$(git rev-parse HEAD)"
```

**Overview → Main** shows what is ready and what still blocks it. The owner can use `delivery promote --product library --commit <full-hash>` to approve just that version. `delivery automatic --product library --enabled true` opts this installation into background updates. The default is approval. If the Product is restored elsewhere, review automation there before enabling it again.

The kernel uses the results recorded by the Product’s agents or CI. It requires the selected line, a writable repository, a reviewed import, an active Product and a passing PROD group for the exact working tip. The group must include a complete full suite with measured passing tests. Each current result must identify the entire commit. The kernel checks the branches and owner policy again before pushing. It can create `main` or advance it by a fast-forward. If the histories have diverged, integrate `main` into the work and retest. Git protections still apply. An existing Product that works directly on `main` has no separate approval step for Git writes.

**Overview → Production** compares the intended and observed versions of each deployment. A Product starts with one Production destination following verified `main`. Use **Settings → Delivery** to add a customer or service only when it needs its own version or health check.

- `destinations` lists the Product's destinations. The owner can manage them directly. The Provost Agent can save destinations during the owner’s Delivery conversation on the main line. It cannot delete them, promote a commit or change automatic updates. `destination save` takes a name, optional ID for edits, optional instructions, an optional status URL and an optional full commit in `version`. An empty version follows verified `main`. On an edit, omitted fields keep their values. A new monitoring URL must come from the owner’s message or the selected destination’s form.
- A status URL returns a JSON object with a full hash in `commit` and a boolean `healthy`. The kernel checks it about once a minute while the Product is active. It accepts HTTPS and loopback HTTP, follows no redirects and limits replies to 4096 bytes and five seconds. An owner must save the URL again after restoring to another installation.
- Without a URL, a Product agent or owner can use `destination report` with the ID, observed commit and health. Missing or failed observations are unconfirmed. Reports expire after 24 hours. A healthy match requires the observed version to equal the intended version. Repeated identical readings refresh the saved observation after 12 hours to keep the record small.
- Removing a destination stops tracking it. These commands do not deploy or stop services. Check what your own CI does on a push to `main` before enabling automatic updates.

## Planning pauses

The owner can choose **Start paused** on a new Product, Outcome, Release or Feature. `make --paused true` records that choice in the creation transaction. Even the initial study and planning jobs wait. `--halted true` on a Product remains available for planning with an agent before building.

`pause --product library --thing REL-1` holds that Release, including work added later. `resume --product library --thing REL-1` is **Start**. Omit `--thing` for the Product. A Feature inherits pauses on its Product, Outcome and Release. Starting a parent preserves independent pauses. A shared Task waits if any of its Features is paused. A running session covering held work pauses as a unit. Other eligible sessions continue. The owner can still edit the plan and talk to the Provost Agent.

`place` returns `page.control.paused` for the selected item's own pause and `page.control.inherited` for a parent that still holds it. Scheduling and finishing current Runs before pausing apply to the whole Product only.

## Release completion

The clock checks open Releases when it starts and after a Product changes. On the main line, at least one Feature must remain in scope. Each must be done, have a complete passing full check and have no open Task. Linked Outcomes must pass their latest acceptance tests. A blocking question about the work, a red PROD check, an unreviewed import or an active Run doing the work keeps it open. `place --thing REL-1` returns the first blocker as `page.open_reason`.

On a separate working branch the latest pushed commit also needs the passing full PROD suite described above. Paused work keeps the Release open. The kernel records `release met` and freezes the figures under the same lock as a manual change. Reopening waits for a new relevant passing result. This action never deploys or publishes anything.

## Runs

The kernel supplies the same six Run states to every client. Filter `runs` by
`waiting`, `running`, `paused`, `finished`, `stopped` or `failed`. The group
filters `live` (first three), `ended` (last three) and `all` still work.
See [Run states in the HUD](../docs/hud/README.md#using-the-hud) for examples.

- `waiting_for` explains a queue or hold. A subscription retry keeps the same Run waiting.
  The kernel reports a held Run as paused and preserves its place so work can resume.
- While work is running, `warning` can be `stalled` or `not_heard`. A warning alone does not mean the Run has ended.
- `end.how` records the cause of a terminal state. A normal coordinating turn finishes even if
  its agents are still working. Older records with `working` read as `running`. For an older
  `ended` record, the kernel uses the recorded reason and falls back to `stopped` if none was saved.

`provost serve` starts agents itself. A Feature that is not done, or his `resume`, wakes the line's coordinating
session. It chooses which eligible Features belong together, which to work on directly and which to delegate.
The agent doing the work takes each Feature with `provost run start --feature <id>` and is handed that Feature's agent package (see "What each
agent is told" below). Each run is the agent tool started as a child process in the line's working copy
(`<home>/work/<product>/line-<n>`, a clone of the Product's remote, or of the repository that stands
in for one where a Product was started from his words; a Product made with a name alone and no remote has no
runs), with its agent package on standard input and the machine's environment as it is (see "A run inherits the machine"
below). Its stream is kept at
`<home>/work/streams/<product>/<run>.jsonl`. It reports with the same commands, by the command line or by
MCP (`/mcp`). With the real tool this spends money: `PROVOST_AGENT=$PWD/kernel/fixtures/fake-agent.sh`
runs the stand-in instead, which works any Feature that carries a marker such as `fake: work` (on its page, in
its document, or in the text of a Task on it).

**Agents work at the Feature level, and money and time are watched at the macro level (items 189 to 197).**

- **A session takes Features.** One Run can take several Features. Each Feature has its own status, checks and passes. `run start --feature <id>` from its token takes the Feature: it answers
  `{feature, loop, package}`, the Feature's own agent package (`package::feature_package`) and the pass it opened. No run of
  Provost's is made for a Feature. A Feature has one open pass at a time; taking it again from the same session
  answers the same pass.
- **Feature attempts.** Each distinct Feature loop counts once by launch time, including active and interrupted loops. Resuming that loop adds nothing. `place` includes rolling 24-hour, 7-day and 30-day counts. At launch the experimental thresholds are 3, 5 and 10 respectively. A recorded review covers the thresholds it met for their respective windows. The next attempt requests any outstanding review, including after an interruption or an upgrade.
  The coordinator records its evidence and next check with `provost run report --loop LOOP-3 --judgment continue --text "…"`. It can also choose `change` or, for a consequential owner decision, reuse or raise a question with `ask raise` and record `--judgment ask --ask ASK-2`. The question must concern the same Feature on the same line. The judgment stays with its attempt and leaves the shared Run report intact. Counts alone never hold work or create questions.
- **One comparison per Feature pass.** Before landing, the coordinator reports how the result compares with the best demonstrated result under the same requirements. This report stays separate from the attempt review and the shared Run report. For example, an agent working on finding a friend in under ten seconds could record

  ```sh
  provost run report --loop LOOP-3 --progress unchanged \
    --approach "Cache the contact list after the first request" \
    --text "A new reader still waited 30 seconds in the cold-start test" \
    --remaining "First lookup exceeds the ten-second target" \
    --next "Measure server search with the same directory"
  ```

  Use `improved` for a new best, `unchanged` for no gain, `regressed` for a worse result and `unverified` when evidence is missing. Describe trade-offs and cite checks or measurements. An improvement needs a commit at landing. Provost keeps the earlier best until the landing is confirmed. The assessment is the agent's judgment and carries no authority to relax a requirement or mark work complete.
- **One report per coordinating Run.** `provost run report --text "…"` replaces the current account
  on the calling Run. Only its own active coordinating token can do this. Report what changed, evidence
  against intent, uncertainty, next action and any decision needed. The report survives interruption.
  It does not finish Tasks, land passes, change Feature status, prove an Outcome or count as progress
  for the guard against repeated work. End the turn separately with `provost turn end`.
- **Evidence stays with the work.** A shared full check lists individual results in `--features`.
  An acceptance check records the actual user result against the Outcome. The latest check must be
  complete with at least one pass, no failures and nothing unmeasured. Every linked Feature that has not been dropped must also be done for the Outcome to count as achieved. An Outcome without Features needs only passing acceptance. The Run page
  links to the current state of all Features it took. Its checks describe that Run. The list under
  `run.features` still means active passes. `work` on the Run detail includes past passes too.
- **A pass is one go of an agent at a Feature.** It is a loop that names its Feature (`loop.feature`), opened when
  the Feature is taken and landed with `loop land --loop <id> --commit <commit>`. Pace's loop is a pass.
- **Pace** measures launch to landing, less time waiting on you and time the Run lost to system interruptions.
  It counts overlapping waits once. A normal shutdown records when each active local Run stopped.
  A restart closes the interval when the same Run starts again. The runner records clock jumps separately.
  After an abrupt stop, a heartbeat written every 30 seconds lets the kernel estimate a gap longer than a minute.
  Ordinary retries and periods without messages still count.
  On legacy records without shutdown markers, a local Run restarting within a minute of a machine cost
  update after over an hour without any Product entries provides an estimate. Only whole minutes inside
  that interval are excluded. Without supporting records, the elapsed time remains in Pace.
- **Landed work is pushed (item 225).** `loop land` looks for the commit on the Product's remote, on the line's
  branch. Not there, and the line's working copy on this machine holds it on that branch: the kernel pushes the
  branch itself (`provost_store::git::push_line`: never by force, with the machine's git as it is set up or
  `PROVOST_GIT_CREDENTIAL`), then looks again, and the pass is landed at its commit's time. A push that fails is
  said once for the line, with git's reason: `work.not_pushed` (`pass`, `commit`, `branch`, `reason`, `since_ms`)
  on the Product's page and on Leaving, and one line of the kernel's own. Nothing waits on it: the landing stays
  claimed and the clock's next look tries again. Nothing is committed by the kernel: what a run left uncommitted
  stays in the working copy. A Product with no remote has nothing to check. A line that works on another machine
  has its working copy there, and is not pushed from here.
- **A Task is something that needs to be done on a Feature**, recorded along the way by whoever finds it (an agent,
  a check, his words): open, finished, or dropped with a reason (`drop --thing <id> --cause <why>`: an agent's
  drop is refused without one, and the reason is kept as the Task's result; his own drop is his decision). A Task
  he makes himself while a pass is open is not counted as made by that pass. No run is made for one: `run start --task` on an
  ordinary Task is refused (`not_a_job`). The kernel's own jobs (`land`, `unland`, `dev_up`, `dev_down`) keep their
  shape: the session takes one itself with `run start --task`, or the kernel starts a run of its own for it.
- **A finding is a Task (item 197).** The commands `finding open` and `finding close` are gone, and so is
  `place --findings`. A finding in a stored record is kept as it is and read as a Task on what it was tied to: an
  open one as an open Task, a closed one as finished, its words kept. It goes through the Task's commands under
  its own id: `place --thing FND-1` is its page, `task finish --task FND-1` closes it and `drop` keeps it as a
  known limit; the stored row stays a finding.
- **A Feature is done only when its Tasks are complete.** `feature status --to done` is refused while a Task on the
  Feature is open (`open_tasks`, with their ids); finishing each, or dropping one with a reason, is the way. A
  Feature's own agent marks it done, first; where it did not, the line's coordinating session does, acting for Provost (item 225: both agent packages say so, once each). The kernel marks no Feature done by itself. `load` holds the same rule; only what records a Product's own history
  (an act that says when it happened, or a load while the Product is being brought in) is taken as its files
  state it. A Task made on a Feature that is done sets it building again. An agent
  that cannot go on parks the Feature (`feature status --to parked`), and he sets it building again with
  `change --thing <feature> --state building`.
- **What is owed is counted in Features.** `work.owed` counts the Features a line owes with no session at work
  (`ready`, `his`, `stopped`, `idle_sessions`); a session that ends with a Feature owed that nothing of his holds
  is started again, after the brake where it settled nothing.
- **Feature recovery.** Only landed passes count toward a stall. Two successive passes without a new best trigger an investigation, including when evidence is missing on new passes. In older histories two passes with open work and as many or more Tasks added or left open can also trigger an investigation. A smaller Task count, a new Run or an answer alone cannot establish improvement.
  The coordinating agent claims an open investigation with `provost run start --assignment Recovery-FEA-1`. Taking FEA-1 also claims its investigation. Check eligibility and respect pauses, limits and permissions. For a decision outside the agent’s authority, use `ask raise --assignment Recovery-FEA-1` with the usual question fields. The answer returns responsibility to the agent if work remains.
  On a recovery pass the coordinator must record progress before landing. After four passes without improvement it must also record a review with `--judgment change` describing the change and next check, or `--judgment ask --ask ASK-2` for a genuine decision. After six, seek independent judgment or compare alternative solutions. These thresholds are experimental. The agent chooses the method.
  After a stall, mark Done only after a confirmed landing with an `improved` or `unchanged` report. This applies to later passes in that cycle too. Close all open Tasks and record a fresh full check covering the Feature. It must be complete, pass for that Feature and have nothing unmeasured. Record it at or after the latest pass began, matching the landed commit when a commit is provided. Older histories can trigger an investigation without agents having to reconstruct missing reports.
- **How to evaluate recovery.** Read `page.progress` and `page.passes` with `provost place --thing FEA-1`. Compare attempts, elapsed time since first launch, the last reported improvement, attributable Run cost, decisions and full checks. An unfinished, missing, shared or unpriced Run can leave cost unknown. Decisions count direct answers on that Feature. Check the history for other interventions.
  `provost measures` returns `recovery`. The rate divides the number of investigated Features now Done with passing evidence by all Features that reached investigation on that line in their current cycle, including dropped ones. Reopening starts a new cycle. Earlier attempts stay in history. The rate excludes Features whose only attempts predate progress reporting. Their Task history can still prompt an investigation when work resumes.
- **Repeated work across Runs.** Two consecutive coordinating Runs without recorded progress also trigger a warning.
  The `needs` and `leaving` reads expose the same `thrashing` object. It includes `problem`, a brief
  `reason` and, when the last two idle Runs report a common outcome, a `cause`. Each affected Feature
  includes its two `recent` passes, earlier first, with landing time, Tasks added (`made`), Tasks left
  open (`left`, null when unrecorded) and the Run link where available. `idle_runs` lists the consecutive
  idle Runs newest first, with the recorded `result` when known. The Provost Agent receives this evidence when asked about the warning.
- **Nothing is set aside.** No session, run or agent is bounded at a sum or at minutes: `fit_cap`, a run's
  `cap_cents` and `cap_minutes`, `limit`'s `run_cents`, `run_minutes`, `study_cents`, `study_minutes` and
  `turn_cents` are gone (a stored run that carries the fields still loads). A session cut off is counted at
  what the tool last said it had cost, and at nothing where it had said nothing.
- **The watch.** Provost adds up what the work really cost, as the agent tool reports it (and, while a session
  runs, its latest reported figure), against the Release's budget and dates and the Product's, and against a limit
  he set for a stretch. When a budget, a limit of his or a Release's due date is reached, the work it covers
  stops: the sessions at work on it are stopped where they are, as his pause stops them (resumable by session
  id), nothing new starts on it (a Run made meanwhile reads as Paused, `waiting_for: "product_cap"`, `"stretch_limit"` or `"due"`), and
  he is told once, by one ask of the kind `reached` that names the one place to raise or move it. When he raises
  the budget or moves the date they go on from where they were, with no further press, and the ask lapses with
  his act. The stop comes at the first cost report at or past the budget. The real tool says what a session cost
  only as it ends, so each unattended session is also started with the room really left under the budget and his
  limit as the tool's own bound (`--max-budget-usd`, to the cent, nothing set aside; none where neither is set):
  the tool ends itself there, and the session reads as Paused at the budget and is resumed by its session id
  like any other. A session on a second machine is handed the same bound; ended by it there, its run is ended
  with that as its note, he is told, and the next session starts when he gives the work room. If the tool reports failure during a pause, the Run stays Paused and keeps its session. A budget and a limit of his cover the whole Product; a due date covers its Release's Features, and
  work on another Release goes on. His own pause and halt still stop at once. A second line's session does not
  wait on the first.
- **A repository brought in with no branch named is worked on a new work branch**, `provost-main-line` (used as it
  stands where the repository has it already), never the repository's own main branch; the bring-in's answer says
  so (`bring.branch`, `bring.branch_made`, and `bring.apart_from`, the main branch left alone).
- **The line's session is handed the secrets he gave** in its environment, as a run of its own for a job is, and
  its agent package names them.

**The work goes on (items 103 choice 9(b), 128, 176 to 179; the audit of 2026-12-08, findings 1, 2, 4, 10, 11, 12).**

- **One coordinating session works a line.** The run of the kind `coordinating` is the line's session. It chooses
  how to divide work, lands each pass, tells Provost what happened and goes on until
  nothing is left or what is left is his. A session that ends leaves its Features as they are: building, and
  still owed. A pass left open by a session that has ended is never landed and never counted; the next agent to
  take the Feature opens a new one.
- **Nothing waits for a press.** There is no "wake the work" state. A session that ends with a Feature owed that
  nothing of his holds is started again by the kernel, whatever it said as it ended; at a start of the kernel
  too. The one brake: after a session that settled nothing (it recorded no Task, finished none and marked no
  Feature; taking a Feature and landing a pass settle nothing by themselves) the next waits a minute, and each further one in a row twice
  as long, up to thirty minutes (`work.again_at_ms`). Two or more in a row read as thrashing on `leaving`
  (`thrashing.idle_sessions`). His own words pass the brake. A Feature made, a Task made on a Feature that is
  done, and a parked Feature he sets building again are each work owed, and wake the line where no session is
  at work.
- **Pause and Resume.** The kernel supplies one status and action in `work.overview`. The owner can still talk to the Provost Agent during a pause. `pause` reports local Runs in `stopped` and remote Runs awaiting confirmation in `pausing`. Remote runners acknowledge the pause on their heartbeat. The runner and kernel must both use the new protocol (0.8.0). `pause --after-current true` lets the Runs already working finish and lists them in `goes_on`. No new autonomous work starts. `--until 'YYYY-MM-DD HH:MM'` schedules a resume in the configured time zone, including for an existing pause. The stored schedule survives a restart. `resume` lifts the pause now.
- **Stopping work.** `halt --run <id>` ends one attempt. `halt --under <id> --park true` also sets aside unfinished Features in scope, including ones that have yet to start. Interrupting a shared Run leaves unrelated work eligible. The owner can confirm an installation-wide stop on `/emergency-stop`. This holds every Product, including idle ones, until each is resumed separately. It leaves DEV running.
- **What the agents parked is said.** A Feature an agent parked with no ask of his is not started again by
  itself. `work.parked_features`, `work.parked` (the newest five) and `work.features_left` name them, and
  `leaving` gives the stop `paused_by_agents` in place of `nothing_left`. `work.short` says what is reached
  (the nearest budget, his limit, or a due date) with its Release. An ask an agent raised about scope, money,
  dates or a choice that names nothing holds nothing, and reads so (`holds: false`, not in `needs.holding`).
- **What is his holds only the piece it touches.** An open ask that holds work holds the Feature it names
  (`--thing`; a Task named holds its Features); the other Features go on. A question the session can settle it
  settles: no ask.
- **Money is set at the Product (item 128), and nothing is set by default.** A machine's runs at once, its starts
  a minute and its memory floor are 0, which reads "none", until he sets one (`limit` with 0 lifts it; the disk
  floor and the minutes of silence stay). The ask `no_cap` is gone: `leaving` says `unbounded: true` on the page
  and he is not asked.
- **A Release's days.** A Release given a due day and no start day starts the day it was made (`starts` is filled
  in at `make` and at `change`), so its figures and the Product's are worked at once; a start day he gives stands.
- **Item 179.** An agent marks its own Feature done (item 225: the session second, where the agent did not); a check's minutes are the agent's to say (the refusal
  `longer_than_the_run` is gone); a machine left up is counted, named in the next agent package and not asked about (the ask
  `machine_left_up` is gone). The commit author "Provost run" stays.
- **The agent package is context.** It is laid out as the three things it transfers (below); a part that does not
  apply is left out, head and all; each command is shown once, under "The tools you answer with". It forbids only
  what he has said (the branch rule of item 179). Each kind is measured on two made-up Products
  (`crates/front/tests/package_kinds.rs`).
- **Less bookkeeping.** The kernel opens a Feature's pass when the Feature is taken, and a Task made under the
  Feature meanwhile is tied to that pass. `loop start` is still taken, for the kernel's jobs, and is in no
  package.

**The two interfaces** (items 210 to 215). `Human <- (Human Interface) -> Provost <- (Agent Interface) -> Agent`.

- **The human interface** is the HUD and the Contract: `hud/`, and the structure and the measures the kernel keeps.
  The HUD is the UI in a browser (`hud/`) and the TUI in a terminal (`crates/tui`): the
  same words, counts and acts, and the one interface (items 229, 231, 239).
- **The agent interface** is the Contract, the agent package and the Tools. The agent package is everything an
  agent is handed for its work (`crates/front/src/package.rs`). The Tools are Provost's own commands (the one list,
  by the CLI or the MCP server) and the tools the machine already has, as it is set up.
- **Provost Agent** opens the selected coding agent with the [Agent package](../docs/agent-sessions.md#how-the-agent-gets-its-context) as context.
  [Session lifecycle](../docs/agent-sessions.md) describes when a Run begins, how to enter it and what survives a restart.
  `runner/src/local/sessions/` holds the terminal and connects native turn events to the record.
  `runner/src/adaptor/native/` adapts the coding tools. The owner can list, open and type through
  `/api/sessions`, `/api/session/open` and `/api/session/type`. `/session/{id}/stream` replays a bounded
  screen buffer and streams live output. Terminal input bypasses the command journal. Submitted words,
  provider references and work history survive detaching or closing the browser.

**The agent package** aims "to transfer three things (situational awareness, user intent, and the current body of work)"
(item 217). To inspect examples from two sample Products, run
`PROVOST_PACKAGE_DUMP="$PWD/target/sample-packages" cargo test --locked --test package_kinds` in `kernel/`.
The test writes the packages and a table showing each section's size. Product packages follow this order and
omit sections that have no content.

1. `## Situational awareness`. The Opening explains why Provost holds the owner's intent as a contract and
   hands the work to agents. It names this agent's role. The View up places the selected record in that work.
   Specific Tasks, passes and requests follow later (item 219).
2. `## His intent`. His words that made the thing and that stand at it and above, and the Documents: the agent's
   own level whole, the levels above named with where to read them (item 191).
3. `## The current body of work`. The Standing: the specifics, with the errors and findings among them.
4. `## The tools you answer with`. Provost's commands in their exact form, each once, and that the machine's own
   tools are the agent's to use as they are set up.

Send what affects the next choice. The coordinator sees eligible and held work, the goal and latest
acceptance evidence once per relevant Outcome, and a short account from the previous Run when available.
Use `provost place --thing OUT-2` for the full intent and current evidence, `provost run --run RUN-42`
for the report and checks, and `provost spec read --name outcomes/OUT-2/spec.md` for a named document.
The Feature package carries its own Tasks and instructions when the agent takes it.

Each Variation stores `spec.md` at the root of its specifications folder. Other records use
`outcomes/OUT-2/spec.md`, `releases/REL-2/spec.md`, `features/FEA-9/spec.md` and `tasks/TSK-1/spec.md`.
A shared Task has one specification for all of its Features in that Variation.
Omit the revision when creating a missing specification. For an edit, send the revision you read.
If someone has saved a change in the meantime, read their version before trying again.

Documents go in by level (items 191, 216): what is at the agent's own level is put in whole (for a Feature's
agent, that Feature's document; for the line's session, the Product specification and the Product's way of working), and what is
above or beside it is named with its size and the command that reads it. No size of the package decides what an
agent sees, and there is no setting for one. One figure is left, a plain constant (`WHOLE_MAX`, 100,000 bytes, about
an eighth of an agent's context): a single document larger than that is named with its size, and the agent is told
to save it to a file and read the parts it needs. That figure is the builder's, not his: whether any figure should
stand there is his to say. A document that goes in whole is headed by who wrote its newest
revision, in every kind of package: "written by him", or "written by an agent: its account, not his words". A
Feature's agent, his own terminal at a Feature and a turn on his words at one are each handed his own words that
made the Feature, whole, above its document.

Three more things make a hand-off exact (item 216). No session is started with nothing to do: news of the record
(`wake.rs`, `NEWS`) starts one only where the line owes work, and a Feature that an open ask of his holds is not
work owed: an ask holds the thing it names, which for a Release is every Feature of it. A command
that only records (`task finish`, `loop land`, `check record`, `deploy record`, `feature status`, `run report`, `turn end`,
`make`, `drop`, `change`, `ask raise`) answers an agent with what was recorded and its id, and not the thing whole.
A refusal an agent can meet says the rule it broke and what would be accepted
(`crates/front/tests/refusals_agents.rs` meets each one); a thing that had moved on is refused an agent in the
words that say how it stands, without its row, and the command line prints a refusal once, as its one line (the
kernel's body goes before the line only where it holds a detail the line does not). And what the agent tool
reports of tokens (input, output, cache read, cache written) is kept on the run's row, one figure for each
attempt, as `tokens_used`: each end line of the tool is one turn's own figure, so the ends of an attempt are added
up, and an end that names no token (the tool ended at its bound) adds nothing. `provost run --run <id>` and
`provost runs` read it back, and no page shows it. The agents a session starts for its Features are not in these
figures: they are the session's own requests only, while the cost the tool reports includes its agents. (Whether
the tool's end line carries the agents' tokens under another name has not been looked at with the real tool.)

A session that is started again is told the one thing that stopped it (his pause, the budget, his limit for the
stretch, the due date), or that it was cut off. A line's coordinating session whose own session is resumed
(`--resume`) still holds the package it began with, so it is handed only that and "Where the work stands", not a
second whole package; what it was handed then is kept under its first package, and `provost run --run <id>` reads
both back. A session started again from nothing, and every other kind of run, is handed its package whole.

The test he gave is held on every kind: each of the three is there, in his order, with something in it where the
record has something to say, and nothing of the body of work is under situational awareness. Each kind is also
held against the six ways a hand-off fails (item 190): the wrong role, too much, statements that pull apart, too
little, a view too narrow to see a fault that is not one's own, and rules nobody asked for.

- **A Feature's agent** is handed its agent package by Provost when it takes the Feature. Awareness: the Opening,
  its role in three sentences, and where the Feature sits (its Outcome and its Release in a line each, the other
  Features being worked beside it on the line). Intent: his words that made it and that stand at it and above;
  its document whole, headed as his intent, or as written by an agent with his words above it as what it must
  meet, or, where it has none, its text; the documents above it (its Outcome's, its Release's, the Product specification) and the
  Product's way of working, named. The agent receives open Tasks in full, including the person's own words where available.
  The pass history covers Tasks made and remaining, the latest and best reported results, interrupted work and earlier decisions.
  During recovery the agent also sees earlier approaches and obstacles shared across Features.
  The package supplies commands with the Feature and pass IDs filled in and explains where to read more.
  A shared fault needs one Task linked to every Feature it holds. In the Thimble fixture the first pass receives about 5 KB.
  With eighteen open Tasks the package stays under 8 KB.
- **The coordinating session** chooses the order, grouping and delegation within the Product's limits.
  Each agent starts work on each Feature with `provost run start --feature <id>`
  and works from what it prints. The agent package then reaches the agent whole and exact, as the answer of a command
  in its own context. A session that passed an agent package on would have to type it out again, and a model that types a
  text out again shortens and rewords it (the first trials showed a document's "prints nothing, or one line"
  reach a helper as a settled wording). The session's own agent package: awareness is the Opening, its role and
  that one line, what woke it, and where the line sits (the Product in a line and its open Releases); intent is
  his words since the last session, his words that stand at the Product, the Product specification and the Product's own way of
  working whole and the other documents by name (the study's account, `way/how-it-works-today.md`, is named, not
  put in); the body of work is the Features with their open Tasks counted, the measures, what holds or repeats
  across the Features, DEV and the machines; the tools are the few things only the session tells Provost. The
  host's bill is asked for only where the Product has a machine or a DEV. For the last landed pass it is given
  each step recorded in it with its minutes and what it caught, the Tasks it made and the change in that count. Open recovery assignments carry the evidence needed to compare results across Runs.
- **A native conversation** starts with the Opening and a short explanation of how the HUD connects intent,
  work and evidence. On Products, `Front::products_package` includes the Product list and creation instructions.
  In a Product, `Front::interactive_package` gathers the record, the owner's words, Sources, documents and current work.
  Both wait for a request. The first submitted message starts a Run. Queued requests and the Sources organizer
  share the Opening and keep their own instructions for answering.
- **A turn on his words** is oriented as Provost for that one message, with where he said it; his message whole,
  what he pointed at, the last three messages about the same thing (a line each), what stands and the thing's
  documents are his intent; the ask he had open and where the thing and the work stand are the body of work; how
  it answers is the tools, in about 3 KB: a new thing to build is a Feature, shown in full (`make --kind feature
  ... --cause`), and no Task is made so that it can start; a correction of a Feature that exists is one Task on
  it. How a budget or a date is offered is put in only at a Release, or with an ask about money or dates open.
- **Planning from his words** (a new Product) has his words as its intent, no body of work (nothing is built
  yet, so the part is left out), and for tools the acts that make Outcomes, Features with a document each, and a
  Release where his words give one. **Formalizing** a Product brought in has what the study found and judged as
  its body of work, and keeps the whole load among its tools. Neither makes a Task so that work can start; a Task
  brought in is something the source itself lists as owed on a Feature.
- **The study** has his words in the box as its intent and what to find in the repository as its body of work;
  among its tools it is told what becomes of what it writes in the folder (it is put back, and he is told), and to
  run a tool that writes on a copy or leave it unrun.
- **A kernel job** (a landing, its undoing, a DEV put up or taken down) is oriented to what it is and what it
  serves; the documents it may need are named; its own text is the body of work; the one command that ends it is
  its tool. Where DEV is goes only to the two DEV jobs.
- **Started again**, a session is told so first in the body of work: the Features its agents had taken and not
  landed, and the commands it had made. **His own terminal** is the direct way: its title names the thing he was
  looking at, and at a Feature the body of work names the Tasks open on it.

Every agent package names, among its tools, the secrets he has been asked for and has not given, as information and
not as a fence (see "A run inherits the machine" below), and ends with where to read more.

**Names kept from before the agent package had its name** (items 212, 213), so that old records still load: a
run's row stored with `brief_of` reads as `package_of`, and a package kept as `<run>.brief.md` is still read (new
ones are `<run>.package.md`). Nothing else in the program says "brief".

**What an agent reads back.** A read on the command line prints its answer alone, as JSON, so that it can be piped
into a parser; its `ok <command>` line goes to the error stream. An agent's read carries no `frame` (the banner
and the rail of his page are the HUD's). `run start --feature` prints the agent package as the plain text it is, then its
fixed line.

**What an agent package says of DEV where nothing is recorded.** "No DEV address has been recorded with Provost for this
line yet" and "No deploy to DEV has been recorded with Provost on this line yet", each with the words that this
says only what Provost was told, not that nothing is deployed: a run is told to look (the Product's own files, DEV
itself) before it takes the work as not on DEV, and to record what it finds with `deploy record`.

**A job's run that has said its end and does not end.** When a job of the kernel's own is finished or parked
(`task finish`, `task park`) while the process of the run the kernel started for it is still there (the agent
tool set itself a wake-up, or waits on something of its own), the runner gives it a short grace
(`Tuning::report_grace`, 60 seconds) and then ends it as it ends any run: the interrupt, then the ask to end,
then the kill. The grace is counted from the later of the report and the tool's last end line. A run that has
printed no end line since its report is still in the turn that reported, at its closing work (a push, a machine
recorded down): it is not ended for this. The run reads "finished" or "parked" as its own report left it, with
the note "its Task was settled and its process had not ended by itself: Provost ended it". Its cost is the
figure of the last end line the tool printed, taken once: each end line carries the whole session's cost so far,
and they are never added up. Where the tool had said no figure at all, it is counted at nothing and marked, as
any run cut off is. This is the kernel's own machine only.

**Where a Run works.** Each line of work has one branch for its code. A variation gets its own branch.
For a repository brought in beside its original branch, the agents work toward the separate branch chosen at
setup. The `provost` branch holds the Product record and specifications.

Agents take Features and record Tasks within them. On this machine, coordinating Runs, studies, built-in
jobs use `work/<product>/line-<n>` under the Provost home. A session that used a
separate copy on the same branch opens in `work/<product>/line-<n>-run-<k>`. Provost can keep a parked
commit under `refs/kept/` in the line's checkout or preserve a copy if removing it would lose work.
Open **Working** on Product Overview to see what remains.

**Who a run's commits are by.** Every working copy's own git settings (`user.name`, `user.email`, written at each
start by the runner, never the machine's or his global ones) name the author as `Provost run`, with the address
`noreply@provost.invalid`, which is nobody's. The committer is `Provost run RUN-<k>` as before, set in the run's
environment, with the same address. So a commit a run makes carries no person's name unless the agent sets one
itself. His own terminal is him: its process is given his name and address from his own git settings as the
author, for that process only, and its committer still names the terminal's run.

**Three agent tools.** Choose a saved profile for Claude Code, Codex or Antigravity. The tool must be installed and signed in on the machine. The runner reads the selected tool, command and model when starting a new session. A resumed session keeps its original selection.

**A run's model, and a sign-in that ran out.** The agent tool names its model when it starts: the run's row keeps it
(`model`, in `runs` and `run`), and a start that names another is an entry. A run that ends with the tool's own words
that it is not signed in (`authentication_failed`, "Please run /login") is no crash: it ends `not_signed_in`, is not
tried again, and is costed at what the tool said (nothing); no further run is started on
this machine; and one ask that holds the work (kind `agent tool not signed in`) says so. His answer to it, or his
resume, starts runs again. On a second machine such an end still reads as a crash.

**The glance, across every Product.** Each row also carries `leaving` (the verdict of that Product's own
Leaving page, whether work goes on with no limit set, whether its agents are thrashing, and that page's address)
and `asks` (its open asks, what pauses work first). The glance says "is it safe to leave" and "what needs you"
for all of them in one line each, and lists what needs him in one press, on the same page (the audit's finding 9).

**The banner's Velocity is the Product's on every page of it.** It was the Release's at a Release and below, so
one Product could read "ahead" on one page and "behind" on the next; a Release's own Velocity is now on its own
page (`page.velocity`), term by term (the audit's finding 6).

**Product Overview.** Each Product's row of `place` carries `work`, including `owed` and `again_at_ms`.
For the owner, `place --product <id>` also returns `page.delivery` for the selected line. The Working,
Main, DEV and Production summaries link to the Runs, checkouts, branch comparison, recent commits and
checks behind them. The active status names the working branch. Each Feature counts once across active Runs.

The HUD reads the last observation immediately. The clock refreshes the local Git status and branch refs in
the background and signals open pages when they change. A failed fetch leaves the comparison marked as last
seen. Counts are unknown when Git cannot compare the branches. A DEV version must be observed before it can
be compared with the working branch. Production checks establish release readiness only.

**A run inherits the machine (items 171, 173; the audit of 2026-12-08, finding 3).** His words: "I expected
Provost to use whatever CLI and tools were set up on the machine. For example on this machine it would inherit
claude code, fly.io, and gh cli tools all already configured." So:

- Product Runs and conversations start with the kernel's own
  environment as it is: his home, his PATH, every variable, as a shell on the machine has them. Nothing is
  cleared and nothing is picked. Provost sets only what makes it Provost's run: the folder of its own command
  first on `PATH`, `PROVOST_URL`, `PROVOST_TOKEN`, `PROVOST_PRODUCT`, `PROVOST_RUN`, `PROVOST_SESSION`,
  `PROVOST_KEEP`, `PROVOST_RUN_FOLDER`, `PROVOST_PREVIEW_SCOPE` (local only), and `GIT_COMMITTER_NAME` (the run's number, item 179). An unattended
  run also has `GIT_TERMINAL_PROMPT=0`, since nobody is at a terminal to answer git. The kernel's own settings
  (`PROVOST_HOME`, `PROVOST_PORT`, `PROVOST_LOCK_KEY` and the rest) are not handed on: they are the kernel's,
  and a run's own `provost` command reads the same names for the run.
- Claude Code is used as he set it up: its own folder, sign-in, settings, memory, skills, hooks and MCP
  servers. Provost keeps no folder of its own for it (`<home>/work/claude` is no longer made or read), links
  or copies no sign-in, and passes nothing that narrows it. Each start passes only what Provost must: print
  mode and the stream format for an unattended run, the session's number (`--session-id` or `--resume`), the
  permission mode for unattended work, `--mcp-config <file>` (Provost's
  MCP server, added to his), and `--allowedTools "Bash(provost *),mcp__provost"`.
- Git and the host's tools are used as the machine has them. `PROVOST_GIT_CREDENTIAL` and its helper are in a
  run's environment only where that variable is set for the kernel (the cloud's way); locally nothing is set.
- No agent package keeps a run from a login, an account or a tool the machine has, and the study of a Product
  brought in raises no ask for one. An ask to give something is for what truly is not on the machine and only
  he has (a secret, or a tool not signed in there). A secret he gave through an ask still reaches a run in its
  environment and is still struck from what is recorded (item 179).
- A model key in the kernel's environment reaches a run as any variable does; the tool then pays as it would
  for him in a shell.

Proved with the stand-in, by the real program (`crates/provost/tests/e2e_inherit.rs`): with a scratch home and
a made-up host tool's variable set for the kernel, a run's environment and a file in that home read exactly
as in a shell started the same way; the only names added are the ones above; the tool's command line carries
`--mcp-config` and nothing that narrows; and no helper of the git credential is there when none is set.

The Provost Agent works in the Provost checkout for a source build. Installed builds use a managed
working folder. Product conversations use the Product’s profile. Products and Agent profiles use the
installation default. The browser and TUI share this interface.

The tool's own notes in a run's stream are kept in plain words: a retry of its model, a change of its working
copy's branch, and any other by its name. Its running count of thinking is not kept.

## Speaking, what needs him, and what changed

Use `provost commands` for the current command list, fields and permissions.

- **His words.** `say` keeps them exactly, with the level and the place, and starts a turn of Provost: a short
  run (`RunKind::Conversation`) in `<home>/work/<product>/talk-<line>`,
  a folder with no code, with an agent package the kernel puts together. The turn answers only through the commands:
  `reply` (once; what it will do, the intervention, the thing placed, offers of what is his alone), `stand`,
  `ask raise`, `make`, `change`, `move`, `drop`, and, where his words plainly say so, `pause`, `resume`, `halt`
  and `limit`: telling Provost in words to pause, halt, resume or set a limit does it (item 92; the audit's
  finding 8), and the reply says what was done and offers the button that takes it back (Resume after a pause or
  a halt, Pause after a resume). A halt by a turn does not end the turn itself. A reply handed on wakes the line's session (`his_words`); a turn that changed something wakes it only where there is work for a session (a Feature owed), so words carried out whole (a pause, "go on" with nothing left) start no session with nothing to do.
  Where no turn can run (a halt, a budget reached) or it ends without a word, the program replies. `conversation` reads
  them back; `take back` puts back what a turn changed on his words.
- **Screen context.** For a Product conversation, `say` can carry one of `view_run` (the Run ID), `thrashing: true` (the evidence from Needs you) or `delivery` (the selected destination and any unsaved fields, or `{}` for the list). The kernel keeps this context separately from the owner’s words. Only a live turn on that owner’s Delivery message can use `destination save`. A configuration change alone does not wake workers or deploy software. The conversation shows one receipt per save. Its `take back` action restores the prior settings only if all the latest destination writes were made by that turn, without intervening edits or reports.
- **What stands.** `stand` (a turn's) and `standing` (his: new, change, lift) keep rows with the words that made
  them; every agent package they bear on carries them.
- **What needs him.** `needs` (the list, `vet.defaults`, a row's `detail`), `decide`, `park`, `dismiss` (he says it does not need him: not answered, pausing nothing, kept last in the list; `back` brings it back), and `give` (a
  figure, a date, a budget, a secret; `ask` settles that row). `give` with `what: "budget"`, a `release` and
  `cap_cents` sets that Release's budget, settles the money ask it names and wakes the line: it is what a button
  "Raise the budget to $X" calls. Where his answer in words settles an ask while no session can start (his
  pause, the budget or his limit spent), the program's reply says so and where to lift it, in place of "The
  work is told." An offer that answers an ask is shown no longer once that ask is answered. A kind that is his alone is always asked of him, and holds unless the agent raised it with `--holds false` and a
  default to go on by; a budget he gives a Release settles the money asks about that Release. Any other ask with a
  default runs on it and is listed under "Yours to vet". When he settles an ask, the Feature it held is owed
  again, and the line is woken. A secret is locked with ChaCha20-Poly1305 into
  `own/own.db` and is in no flat file, answer, entry, event or log.
- **Making and configuring.** `make` takes `words`; `configure` is the read behind Configure; `change` on the
  Product takes `dev_address` and `dev_commit_at`.
- **What changed.** `changed` reads a line's changes from the agents' commits on the landing branch, the
  documents' revisions and the entries; `seen` and `vetted` are his marks. It is "a easy way to see what was
  changed" (item 52), not a ledger: his own acts (a variation started, chosen, set aside, put on DEV) and the
  agents' bookkeeping (a Task made or reworded) are not rows; what the agents made is, and the page groups it by
  the Feature he would look at. A line's DEV is registered by him
  (`change` with `dev_address`) or once by the agent that deploys (`deploy record --address`); the clock asks
  `<address>/version` (plain text or JSON naming a commit) and each commit reads "on DEV" or "not on DEV yet".
- **Rules the kernel holds here.** A reply may offer only `decide`, `park`, `resume`, `pause`, `give` and `dev` (never
  a secret, never a delete); the page says in its own fixed words what each offer does. A Release's dates and
  cap, the Product specification and the way are changed by him, or by a turn of Provost whose `cause` names words of his that
  are there (a SAY not taken back, a row that stands, an ASK he decided); an agent's token is refused. `give`
  with `ask` is refused unless that row takes what is given. A secret's ask is not answered in words. One this
  machine already holds he may leave where it sits (`decide --in_place true`, by his cookie; the HUD has no
  button for it): nothing is given to Provost, and the ask is settled in the program's own fixed words. A secret he
  gave is put into the environment of the line's session and of a job's own run on this machine under its own name (reserved names such as
  `PATH` or `PROVOST_*` are refused), and the agent package names it. A Task he makes names its Feature. The window's
  session may not vet an ask. What was taken back is not listed as changed. Words said while no turn could run
  get their turn at `resume` and at the next start; a wake lost with the process is found again at the start.

## The record, secrets, and who may do what

No command was added: each act is a field on a command that was there.

- **A secret's value is struck from everything the kernel records** (`crates/front/src/strike.rs`). The values he
  gave are kept unlocked in memory, by Product (read at the start, learned at `give`, forgotten with the Product).
  Each is replaced by `[secret NAME]` in: the input and the key of every call at the front door, before anything
  reads them (so the entry, the answer, a refusal and the events carry the struck text); every thing, changed field,
  document and answer a change writes, the kernel's own changes too (a run's end note comes from its tool); a run's
  kept stream, its kept package and the command shown in flight; and what the kernel says unasked. The one text let by
  is the `value` of a secret he is giving. A value is looked for as given, trimmed, as JSON text writes it, and, where
  it has several lines, line by line. Not seen: a value shorter than 8 characters, a value the agent changed before
  writing it (encoded, split), and what an agent writes into the Product's own code or commits. What the place hands
  every run is struck the same way for every Product, named by its variable: the token of `PROVOST_GIT_CREDENTIAL`
  and each key of the agent tool that is set (`crates/runner/src/host.rs`, `held`; told to the front door when the
  runner is made).
- **What the kernel notices about a record reaches a read.** `history` answers `record`: `said` (what the kernel
  did or found unasked since it started: a file put back, an entry cut off, entries found waiting, a push refused,
  a take-over; oldest first, the newest thirty, `said_before` counting the rest) and `moved`.
- **Provost's branch moved on the remote by another hand.** The Product takes no change (`record.state`
  `remote_moved`). The remote's branch is fetched once to `refs/provost/theirs`, and `history`'s `record.moved`
  gives both ends: `ours` and `theirs` (`change`, `commit`, `at_ms`), `ours_only` (changes written here that the
  remote does not hold) and `theirs_only`. He rules with `change --thing <product> --record ours|theirs`, his
  alone. `ours`: the branch on the remote is put at this machine's commit, only while the remote is still at the
  commit he was shown (`--force-with-lease`), changes are taken again, and one entry says he ruled. `theirs`: this
  machine's record is set aside, the Product is restored from the remote alone, and what was written here only is
  gone (`dropped`); where the remote cannot be fetched the record that was here is put back.
- **A take-over ends the runs the stored facts show as live.** `make ... --take_over true` writes, right after the
  take-over's own entry, one change (`runs lost`) for each line that had such runs: each is ended `machine_lost`,
  its token struck, counted at what it had said it cost, and a job's Task made ready. The answer names them
  (`runs_lost`). Nothing is left for this machine's runner to start again.
- **`delete --preview true`** writes nothing and answers what a confirm needs. For a Product: `name` (what he
  types), `removes` (`record_here`, `remote_branch`: removed / no_remote / left_to_its_holder / not_ours /
  left_as_it_is, `code_here`: the code is on this machine only and goes too, `work_folders`, `tokens`, `secrets`,
  `runs_ended`, `unpushed`, and `work_branch`: the work branch Provost made when it brought the Product in, by `name`, with its `fate`, `removed` only where nothing was landed on it; null where it made none) and `keeps` (`code`, `remote`, `devs_up` and `machines_up`: what is still up and that a
  delete does not stop). For a thing: `kind`, `id`, `name`, `removes` (`thing`, `asks_lapsed`) and `keeps`
  (`history`, `named_by`: what still names it, `runs_live`).
- **A file he gives** comes with his words: `say --file_name <name> --file_text <its text>`. It is text, at most
  200,000 characters, kept whole as the document `given/<SAY-n>/<name>` of the line, written (its own entry, then
  its commit) before the entry of his words. His words' row carries it (`file`: `name`, `bytes`, `revision`), the
  turn's agent package says where it is, and nothing else writes under `given/`.
- **A token for another line.** `token --act make --line <n>` was there; a line that is not live is now refused.
  `tokens` answers `lines` (each open Product with its live lines, the main line first: `n`, `main`, `letter`, `of`,
  `words`) and `setup_links` (each setup link made since the password was first set: `made_ms`, `used_ms`,
  `good_until_ms`), so a new way to a password made on the kernel's machine is shown to him.
- **An ask he settled on the line a variation was made from.** A variation reads the line it was made from as it
  stood when it was made, but for asks: an ask that reaches it from that line is read as that line has it now, so
  one he parked or decided there does not go on holding work in the variation. Once the variation has an entry of
  its own for the ask, that entry stands.
- **A change's link to a Task of a landed variation** opens the Task on its own line (`/p/<product>/t/<id>?v=<n>`).

## Variations, their DEVs, and bringing a Product in

No command was added for this step: the list is held small, so each act is `main`, `dev`, or a field on a command
that was there.

**A variation** is another line of work on a Product, an Outcome or a Feature: a row `Line` with its number, its
letter (A, B, ... by thing, never used again), his words, its branch `variation-<n>`, its own copy of the documents
(`.provost/specs/<n>/`) and its own facts. It reads its own facts first, then those of the line it was made from up to
the change it was made at.

- `make --kind variation [--of OUT-n|FEA-n] --words "..."` starts one, from his words alone. The kernel makes the
  row, copies the documents, puts the branch on the remote as a ref at the newest commit of the line it is made from
  (a ref, never a commit), and wakes the line. It deploys nothing. His, or a turn of Provost whose `cause` names
  words of his; an agent's token is refused.
- `place` takes `line` (the HUD's `?v=`): the line in view. `frame.in_view` names it, `page.lines` lists the base
  line first and then the thing's variations, and the banner shows a Product's variation's own figures
  (`banner.of_line`). `place --compare true`, for the Product, an Outcome or a Feature, answers the side-by-side
  read: one column for each of `page.lines`, each with what it tries, where it stands, what differs, its DEV, and
  what he may do with it.
- `dev` is his alone, by his cookie: never a token, a turn or the window. `--preview true` writes nothing and answers
  the forms a DEV can take with their prices, the room under the Product's caps and what the last loop cost.
  `--form <name>` puts the variation on DEV: the kernel makes one Task with the fixed role `dev_up` on that line and
  the row reads "putting" until the kernel itself has seen the address serve the line's commit. `--off true` takes
  it off: one Task `dev_down`, started by the kernel with no turn between and let past a pause and a cap, and the
  row reads "stopping" until the address has gone silent. The forms are recorded by the Product's agents:
  `change --thing <product> --dev_forms '[{name, text, month_cents, hour_cents, leaves_out, source, as_of}]'`.
- `deploy record --commit <c> --address <a>` is how the agents say a line is deployed, and `deploy record --off true`
  that a variation's DEV is stopped. A deploy recorded from a variation he has not put on DEV is kept, said, and
  raised as one ask (`deploy_unasked`).
- `main` is his alone. For a Product's variation it is the main line at once: nothing is merged, no branch is
  renamed, the earlier main line is set aside and kept. For an Outcome's or a Feature's it reads "chosen, not yet
  landed": the kernel makes one Task with the fixed role `land` on the line it was made from, agents merge it in an
  ordinary loop, and the landing commit is a change for him to vet. The others of that thing are set aside.
  `--preview true` says first what would be set aside and come off DEV. `--back true` goes back: the earlier main
  line again, or the choice taken back, or (once landed) one Task `unland` that reverts the landing.
- `drop --variation <n>` sets one aside with the lines made from it: its runs are ended, its DEV is taken off, its
  working copy is pushed and removed; its branch, rows, history and costs stay. `change --variation <n> --state live`
  brings it back, not on DEV. `delete --variation <n> --name <its letter>` is the only thing that removes: the
  branch, the documents and the working copy; its entries and costs stay in the record.
- `window open --line <n>` opens his window over that line's DEV. The window's own session may call it for another
  line of its Product: that is the flip, with a new one-time code. A line with no DEV up is refused, field `line`,
  reason `not_on_dev`, and the window dims it.
- Elsewhere: the glance's `variations_live`; `variations` on an Outcome's or a Feature's row; `needs.vet.variations`
  ("ready for you to check": live, not chosen, a finished Task of its own, none open and nothing of its own running);
  `variation` on a row of `changed` (started, chosen, landed, set aside, brought back, on DEV asked or off, deleted).

**Rules the kernel holds here.** Starting a variation deploys nothing, and nothing of a variation deploys or goes on
costing without his act. A variation's runs and its DEV are counted against the Product's caps: the clock counts a
DEV that is up at its form's hour price each `PROVOST_DEV_COST_MINUTES` and at its stop, once a whole cent is owed.
A press with no room under the caps is refused (`no_room`); where forms are recorded one must be picked
(`pick_one`). The four roles `dev_up`, `dev_down`, `land`, `unland` are written by the kernel only. A session on a
variation's line takes only Features of that variation's own thing. A variation that is chosen is not dropped, one on
DEV is not deleted, and a line others were made from is not deleted while they are kept. A landing that parks
reads "could not be landed" with the agents' reason and is one ask (`landing`). A DEV that still answers ten
minutes after its stop is one ask (`dev_stop`); a cap reached with a variation's DEV up is one ask (`dev_cap`).
A variation's DEV is asked for no token of its own, and none is struck after `dev --off`: agents deploy with the
logins the machine has.

**Temporary local DEV previews.** The agent that starts a disposable preview passes
`PROVOST_DEV_PREVIEW="$PROVOST_PREVIEW_SCOPE"` to the server in a clean environment. Keep the Run token and
other secrets out of the server. The scope identifies this installation. A normal shutdown with marked processes
left makes one request to the system default agent. It checks ownership and stops the previews. Provost checks
again and warns if cleanup failed or any remain. The request has a 20-second limit and can use credits.
An address alone never selects a process for cleanup. Shared services, persistent deployments and remote
machines keep their own lifecycle. Starting Provost does not redeploy previews.

**A new Product from his words, and bringing one in.** One box each; nothing else is asked.

- `make --kind product --words "<his words or a pasted spec>"` (the name may be left out: the first line of his
  words). No remote is asked: a bare repository of Provost's own stands in for one, the record says `no_remote`,
  and the Product says it is on one machine only: one quiet line on its pages, in no count, and no ask (the
  audit of 2026-12-08, finding 7). `change --thing <product> --remote <address>` (his; the line's own button
  opens its box in place) puts the code and the whole record there. His words are kept as the document `spec.md`. There is no study: one run, of the kind
  `formalize`, makes the tree from his words through `load` and hands the documents over.
- `make --kind product --bring_in true --words "<where it is, and what he wants>"` brings an existing Product in.
  The kernel takes the place from the first word of his that is a path (`/`, `./`, `../`, `~/`) or a git address,
  with no judgement, and refuses if there is none (`no_place`). Two runs follow. The `study` reads the
  repository and changes no file of it (a file it writes is put back, and noted): it writes how the Product works
  today (`way/how-it-works-today.md`, `study.md`) by `spec write`. What it had to judge is one list in a
  document of its own, `judged.md`, under the head "What was judged": what it judged and why, each with what to
  say to Provost to change it, written to him. It is not under `way/`, so an agent package names it and does not carry it. It is no ask and is counted nowhere in "Needs you": only what is his becomes an ask (scope, money, dates,
  taste, a thing only he has; the audit's finding 5). The `formalize` run goes by that list, adds to it what it
  judges itself (for a new Product from his words too), makes no Task so that work can start (a Task brought in is
  something the source's own plan lists as owed on a Feature; what reads or writes the Product's old files of record is
  left working and named in the list), and writes a throwaway loader and calls `load`: the tree
  with the Product's own numbers kept as ids, the documents, and (`counts`) each count the Product's own files state,
  which Provost shows beside its own figure for the same thing. A study's token may read and `spec write`, and
  nothing more.
- A Product brought in may be given three things more, each a field of the same `make`, none of them needed:
  - `--main_branch <name>` selects the working branch for an import. It defaults to `provost-main-line`.
    The kernel uses an existing branch or creates it at the repository's default commit. The agents work
    there. The owner controls updates to `main` through [Delivery](#from-the-working-branch-to-production).
    `provost` and `variation-<n>` are reserved.
  - `--halted true`: it is made halted, in its first entry. The study and the run that formalizes it run all the
    same; no line is woken and no other run starts until his `resume`, which lifts the hold and wakes the line.
    A halt of his own after that (`halt --product <id>`) holds the study and the formalizing too. A new Product
    from his words takes it too. Without it the main line is woken the moment the load is in.
  A place that already carries Provost's record is restored, and refuses these (`restored`).
- A secret he has been asked for and has not given (an open ask of the kind `secrets` that holds work) is
  named at the head of every agent package of the Product, so that work which truly cannot be done without it is
  parked with the ask named and not started only to stop. It keeps nothing from a run: whatever the machine
  is set up with is the run's to use as it is, a thing named there among it (items 171, 173). Once he has
  answered, the words are gone.
- Its money comes in with it (item 129). The study's agent package asks, as a seventh head, where the Product's files keep
  a budget, a cap, what was spent and as of when; the formalizing run's agent package says how they are loaded: a cap as
  the `cap_cents` of a Release (`make`, inside the load), and what was spent so far as one `give_figure` item
  (`as_of_ms` or `as_of_day`, `parts` with `kind` model, hosting or other), which the kernel takes from a run only
  where the load names its `cause` (the file and the line). What had been spent when a Release began is a figure
  of its own, as of that Release's start day: a Release's cost is counted from it. They are then the Product's
  caps and Spent like any other, and he vets them with the rest. A cap is a figure on the Product's whole spend:
  caps are never added up, and Configure shows the one the Product's Velocity takes.
- What else a load carries from the Product's own files, each only where they state it:
  - the day a Feature came to its state (`happened_ms` on `feature_status`), which the rate and the estimate are
    worked from; without it every Feature reads as done at the moment of the load;
  - a met Release: `{"act": "change", "thing": "REL-1", "state": "met", "happened_ms": ..., "met_with":
    {spent_cents, spent_at_start_cents, features_done, features_of, passed, speed}}`: the day it was met and the
    figures it was met with, kept frozen on it by the same formula. `met_with` is taken in a load only;
  - its checks, as `check_record` items: the newest full check (each Feature, passed or not), the newest speed
    check of each kind, and one acceptance item for each Outcome that has acceptance tests. With them Quality is
    measured; without them it counts as 1 and every page says "quality not measured";
  - `speed_kinds`: the kinds of speed check the Product's own measure counts, `["server", "screens"]`; a check of
    another kind is then shown and not counted (see "Which kinds of speed check count" below);
  - `dev`: where its DEV already is and what it serves, `{"address": "https://...", "commit_at": "/version",
    "commit": "<the commit it serves now>"}`: the address is registered for the line while it has none (as a
    run's first `deploy record --address` would), `commit_at` is the path there that answers the commit
    (`/version` where none is named), and `commit` is recorded as one deploy, claimed until the kernel has asked
    DEV and seen it. The study is asked for each DEV address, whether a DEV runs and which commit it serves,
    under a head of its own; the run that formalizes is told to give it. A line holds one DEV address: a
    Product's further DEV addresses go into its way of working, in words;
  - `highest`: the highest number of each kind its files have used, by prefix (`{"TSK": 412}`), where those
    things are not all brought in. Provost's counter for the kind starts past it, in that load and after;
  - `counts` under words Provost has a figure for (`provost commands` lists them under `load`): features and
    their states, those in dated Releases, outcomes counted and achieved, releases met and dated, open Tasks.
    A count under any other word is shown with "nothing yet" beside it.
- Every Outcome counts, including one without Features. Its latest acceptance check must be complete, with at least
  one pass, no failures and nothing unmeasured. Feature completion is tracked separately.
- The study raises no ask for a tool, a sign-in or an account the machine has; for what truly is not on the
  machine and only he has, each is an ask of its own: a second open ask of the kind `logins` or `secrets` is
  taken where it names another secret or asks in other words.
- The page of what was made says where the one list of what was judged is (`page.bring.judged_doc`), then its own counts, what only he can give, **the
  work that stands ready** by Release (what his resume starts; a Release with no dates, and work on no Feature,
  are said as such), and then the documents, those of the tree folded to one line for each kind. It says what
  the two runs cost; that cost is counted in the Product's Spent.
- The model a run uses is not Provost's to pick: the agent tool reads its own setting from the environment the
  kernel was started in (for Claude Code, `ANTHROPIC_MODEL`), which reaches every run unchanged.
- `place --product <id>` answers `page.bring`: where it stands (`studying`, `formalizing`, `to_vet`, `vetted`,
  `could_not`), the two runs, what was made, the document that holds what was judged (`judged_doc`), what is still
  asked of him, the counts, the documents. `vetted --brought true` is "It reads right" (his alone; `--undo true`
  takes it back). Work does not wait on it: the main line is woken as soon as the Product is brought in.
- `delete --product <id> --name <its name>` undoes it: Provost's branch on the remote, its clone, its working
  folders, and its runs' own folders and kept streams are removed, and the code is left as it was. A work branch the kernel made when it brought the Product
  in is removed with it where it still names the commit it was made at; one that has moved holds work, and is
  left, and the answer says which.
- One door for every existing Product: nothing in the kernel, the agent packages or the stand-in is made for any one.

**The stand-in's new roles** (`fixtures/fake-agent.sh`): `dev_up` and `dev_down` run the scratch repository's
`deploy/dev.sh` and record the deploy or its stop; `land` merges the variation's branch into the line's own, reports
its loop and finishes, or parks where the variation's words say "cannot be joined"; `unland` reverts the landing
commit; as the study it reads `NOTES.md`, `README.md` and `DEPLOY.md` and reports through the commands; as the run
that formalizes it writes a loader, runs it once and loads what it wrote; where the notes carry a line `Budget:
$n` or `Spent: $n as of <day>`, the loader gives the Release that cap and loads the spend as one figure.

**Which kinds of speed check count.** Quality is correctness times speed, and speed is the average of the pass
rates of the kinds of speed check that count. A load states them (`"speed_kinds": ["server", "screens"]` beside
its items: the kinds the Product's own measure counts), and they are taken while the Product names none. After
that they are his: `provost change --thing <the Product's id> --speed_kinds '["server"]'` by him, or by a turn of
Provost that names the words of his it comes from as the cause (any other agent's token and a token of no run are
refused); an empty list means every kind counts again, which is also how a Product stands with none named. The
measure shows what it counted: each kind in `quality.speed.kinds` carries `counted`, a kind not counted is listed
with its figures and left out of the average, and the Measures page writes "not counted" in its row. With kinds
named and no check of any of them, speed is not measured and counts as 1.

**Tried once with the real agent tool** (the small model, a scratch bare copy of `fixtures/old-shape`): the study
read the repository, wrote its two documents and (as it then was) raised what it judged through the commands, changing no file; the
run that formalizes loaded four Features under their own numbers with its counts beside Provost's; the row read to
vet. Work did not wait on the vetting: the line was woken at once. This was before agents worked at the Feature
level (items 189 to 197) and has not been run again since.

**Tried with the real agent tool on a real Product** (a large private repository, brought in on a new branch,
halted): the notes of that trial are kept privately.

**Tried with the stand-in, by the real program** (a scratch bare repository named by a `file://` address, the
agent a wrapper that noted its environment): brought in on a new branch, made halted. The branch was on the
remote at once at main's commit; the two runs saw the model named in the kernel's environment; the Release took
the cap and Spent the figure its notes state; the working copy stood on the new branch; and thirty seconds after
the load no other run had started.

**Not tried:** a real host's deploys, prices or tokens; a DEV that no longer answers
on a real host; the flip between two DEVs in a browser other than the one Chrome of `hud/dev/browser-check.mjs`; a
variation worked on a second machine. A folder brought in to be worked on the very branch it has checked out (he named it) can be
studied and vetted, but git refuses the agents' pushes to it; one ask says so.

## Money, caps and a Product's machines

No command was added: each act is a field on a command that was there (`crates/front/src/money.rs`).

- **A Product's machines.** A large Product builds, tests and is hosted on more than a working copy and a DEV. Its
  agents start and stop those machines by the Product's own steps, and that is not asked of him each time: the
  Product's cost governs. An agent records one with `deploy record --machine <name> [--what <what it is for>]
  [--host <where>] [--hour_cents <its price by the hour>]` when it is up and `deploy record --machine <name> --off true`
  when it is down; a `load` brings them in beside its items (`machines: [{name, what, host, hour_cents, up}]`, down
  unless `up` is true). They are kept on the Product (`machines`, at most 24), whichever line said so. While one is
  recorded up with a price, the clock counts its hour price times its time up each `PROVOST_DEV_COST_MINUTES` and
  when it is recorded down, exactly as for a variation's DEV: one cost row of the source `machine`, hosting. So it
  is in Spent (`hosting_since_cents`), in Velocity's cost, under the Product's caps and under his limit for a
  stretch. A cap reached with one up is one ask that holds (`machine_cap`), raised once and lapsed when it is no
  longer so. `cost` answers them (`machines`, those up first); `leaving` names those up (`machines_up`). A
  package that bears on them has the part "What this Product builds and runs on":
  each machine, where the Product's own notes on them are (`way/machines.md`, where it has them), and how to record
  one. The study of a Product brought in is asked for them, and the run that formalizes it is told to write the
  notes and to give the list in its load.
  It is all the agents' word: Provost starts nothing, stops nothing and reads no host's bill, and a machine started
  and not recorded is seen only when his next figure covers it. One with no price is listed and not counted.
  A machine keeps the run that recorded it up (`up_by`, while it is up) and an agent package names the machines that are
  up ("recorded up by RUN-n"). A machine a run leaves up is not asked about (item 179): it goes on being counted.
- **A Product with no cap.** `leaving` says `unbounded: true` while no open Release has a cap and he has set no
  limit for a stretch, whatever its verdict. He is not asked (item 128).
- **The Product's one cap.** `configure`'s `budget.cap_cents` is the figure Velocity's cost is measured against on
  the banner, the measures page and the report (the largest cap among the dated Releases; where none is dated, the
  nearest cap of an open Release), and `budget.capped` is the one Release that carries it. Caps are each on the
  Product's whole spend and are never added. The cap that stops the work first is `budget.spent.nearest_cap`.
- **A Product's variation with no loop of its own** has no figures yet, by one rule (`Seen::no_figures_yet`): the
  banner and `measures` both say `no_figures_yet: true`, give the Product's Velocity with no value, no Pace, no
  trend, no Release's Velocity, and an estimate with no date and the reason `no_figures_yet`.
- **Not yet vetted.** While what Provost made of a Product (brought in, or from his words) waits for his "It reads
  right", every Velocity and Spent is marked `approx`, and the banner and `measures` say why (`approx_why`:
  "brought in, not yet vetted" or "made from your words, not yet vetted").
- **A Release made from his words.** `make --kind release --words "..."` with no date and no cap in its fields
  starts a turn of Provost on those words, after the program's "Made". The turn's agent package has the part "These words
  made REL-n" and tells it to set the dates and the cap his words give (`change ... --cause <his words>`), which he
  can take back. Made with a date or a cap in its fields, or with no words, no turn follows.

## The window on DEV

The [Overlay](../RUNBOOK.md#leave-feedback-on-dev) is a Provost frame on the Product’s DEV page. Include one tag in the DEV layout, using Provost’s own origin as in `fixtures/dev-page/index.html`. Marks and labels are optional.

    <script defer src="http://127.0.0.1:8790/dev/provost.js"></script>

- `window feedback` appends a note to a Source scoped to this Product and line. The first note opens the walkthrough. The session and walkthrough UUID select the Source. A repeated note UUID returns the saved receipt. The frame cannot choose a Source ID, read other Sources or apply an arbitrary proposal.
- The owner sets `change --product ID --thing ID --feedback collect|analyze|build`. New Products use `analyze`. Records without the field use `collect`. An older frame's mode can only reduce the Product's permissions.
- With analysis enabled, the note and its Sources job commit together. A three-second quiet period groups nearby notes, up to fifteen seconds or 96,000 bytes. The default agent sees the batch, recent context and existing work. It can propose a replacement for the previous open proposal on this walkthrough. Only quotations from the current batch's owner text can support automatic work. The kernel rechecks permissions and work controls before applying.
- `window progress` returns the current feedback permission. With a walkthrough and note UUID it returns progress for that batch in the current session. DEV readiness requires matching work and commit evidence.
- `window open` (his, by cookie only) answers the DEV address with `#provost=<one-time code>`: 64 hex
  characters, kept as a hash in `own/`, good once, for 60 seconds, for that Product, line and DEV origin.
- Three public addresses: `GET /dev/provost.js` (the script, readable by another site's page), `GET /window`
  (the frame's page: the only answer without `X-Frame-Options: DENY`, and its `frame-ancestors` lists the
  registered DEV origins of every Product's live lines, read at each request), `POST /window/session` (the
  frame trades the code; its `Origin` must be Provost's own). `/assets/*` is public too, because the frame loads
  the HUD's built files with no cookie.
- The session is a fourth kind of caller (`Caller::Window`, `who.kind: "window"` in the entries): a Bearer token
  kept as a hash for 12 hours, ended when he signs out or the line's DEV moves to another origin. It may call
  `place`, `needs`, `changed`, `conversation`, `since`, `say`, `seen`, `vetted`, `window feedback`, `window progress` and `window open` (for a flip), for its own Product, from
  Provost's own page; everything else, `/stream`, the terminal and MCP refuse it.

## A second machine

    PROVOST_HOME=<a folder of its own> PROVOST_URL=<the kernel's address> PROVOST_TOKEN=<a runner's token> \
      kernel/target/release/provost runner

The token is made on the Machines page ("Add a machine"), which shows this command. The runner holds no
record and listens on nothing: every five seconds it asks the kernel what to start or end
(`POST /runner/hello`) and it passes each run's stream on (`POST /runner/stream`). A line of work is moved
to it, and back, on the Machines page (`move` with `machine`). It also reads `PROVOST_AGENT`. It must be
the kernel's own version, or it is refused and shown. A machine not heard from for its minutes (30) is
lost: its runs are ended, counted at what they last said they cost, and its line asks him. A session there is
not stopped at a budget or a date, as it is not by his pause. Tried with two processes on one
machine; never on two machines.

## What the HUD draws from what the last pass added

Each is read from the kernel's own field; `hud/dev/fake-kernel.mjs` and its made-up data give the same shapes.

- The glance: `page.products[].work` (the Product page's own sentence) with `owed` and `again_at_ms`.
- A run: `model` on its page; `end.how` `not_signed_in` in words, loud.
- The banner: `no_figures_yet` (the three cells say it alike) and `approx_why` (one sentence on the record's line).
  The measures page takes `no_figures_yet` from its own read.
- Cost: `machines` (name, what it is for and its host, price, up or down since, cost so far with "~").
- Leaving: `unbounded` (loud: nothing bounds the spend) and `machines_up`.
- History: `record.said` at its head, and while `record.moved` is there both ends with "Keep this machine's…" and
  "Keep the remote's…", each confirmed once with what is lost, sent as `change` with `record`. The banner's record
  line links there while the state is `remote_moved`.
- Delete: `delete` with `preview` is asked when he presses "Delete…", and what it answers is what the confirm says
  (for a Product: the code kept and where, the branch, unpushed changes lost, DEVs and machines not stopped; for a
  thing: asks that lapse, what still names it, runs not ended).
- Tokens: `lines` (the line of work a token is for, by the name he knows it by) and `setup_links`.
- His words: "Give a file with your words" under the box sends `file_name` and `file_text`; a row's `file` is named
  on it and read among the documents.
- A Task row: `open` (still owed: neither finished nor dropped). A Feature's page: `passes`, each with the Tasks
  it made and how many of those are open, and `runs`, the sessions with a pass open over it.

## The demonstration

    scripts/demo.sh

Builds both, makes a scratch home and a scratch bare repository as a made-up Product's remote, loads the made-up
Product through the commands, and serves the HUD on http://127.0.0.1:8791. Then, with the stand-in agent as
`PROVOST_AGENT`, it writes a line for the stand-in into three Features' documents and resumes: the line's one
coordinating session starts an agent for each of the three at once, and each takes its Feature with `run start
--feature` and is handed its agent package. One builds, records two Tasks, lands its pass and is refused "done" while they
are open; the next session's pass closes both and "done" is taken. One builds and is done. One cannot go on, says
why in a Task and parks its Feature. Later it tells two passes over a fourth Feature by hand, the second making
more Tasks than the first, so Leaving names a Feature that is not converging. Then speaking and vetting: it starts the made-up DEV on
http://127.0.0.1:8792 (`PROVOST_DEMO_DEV_PORT`) and registers it as Lantern's; says, as he would, a rule that
stands, a correction at a Feature (answered, placed as one Task, closed by the Feature's next pass, whose agent is handed the rule), a
question and a paste from outside; raises, with the agent's token, a choice that runs on its default and a key that holds; answers
Lantern's dates ask as he would; vets one change; and proves the window's door by hand (a code traded once, a
second trade refused, words sent with the thing pointed at). No model is called and nothing is spent; the
script says what the stand-in's made-up costs do to Lantern's figures. `PROVOST_DEMO_RUNNER=1` also starts a
second `provost runner` with a scratch home of its own.

Then variations and a Product brought in, still with the stand-in and nothing spent. The scratch repository's main
carries `deploy/dev.sh`, so "on DEV" for a variation is its made-up page on 127.0.0.1:(8793 + its line's number)
(`PROVOST_DEMO_VAR_PORT` is the base). The agent's token records two forms of DEV with made-up prices. As he would,
the script starts a variation of the Product (A, not on DEV), of the Outcome OUT-3 (A, not on DEV, with one Task
of its own done: "ready for you to check"), two of the Feature FEA-9 (A put on DEV in the small form after the
preview; B not on DEV) and one of the Feature FEA-11, which does a Task of its own and is chosen and landed by
the stand-in's merge, the landing a change to vet. The window's flip from A's DEV to the main line's is proved by
hand. A scratch copy of `fixtures/old-shape` is made a git repository under the scratch folder and brought in
through `make` as the one box sends it; it is left awaiting his vetting. To see it: `/p/lantern/variations`,
`/p/lantern/variations?of=OUT-3`, `/p/lantern/variations?of=FEA-9`, `/p/lantern/variations?of=FEA-11`,
`/p/lantern/f/FEA-9?v=4`, `/p/lantern/changed`, `/p/thimble/brought`. The variation's DEV is costed at a made-up
4 cents an hour while it is up, and the landing's loop becomes the last loop Pace shows; the script says so.

Before Thimble it shows passes that do not converge: with the agent's token it tells two passes over FEA-12 as
an agent would, the first making one Task and the second two, so Leaving names the Feature and its page shows
each pass with the Tasks it made.

Then what the last pass added, in the same breath: Lantern's agents record two made-up machines with
`deploy record --machine` (build-1 at a made-up $36.00 an hour, a cent a second, recorded down a few seconds later so
its cost shows as cents of hosting under Lantern's caps; preview-1 left recorded as up; nothing is started anywhere);
Provost's branch is taken off the scratch remote, and Lantern's way of working is read and edited as he would with the
revision shown, so the kernel's next push finds the branch gone, pushes it again and says so (the saying is at the head
of `/p/lantern/history`); and a Feature no stand-in is written for is left owed: its sessions settle nothing, the
brake holds the next one back, and the glance says when Provost starts it. To see it: `/`, `/p/lantern/cost`, `/p/lantern/leaving`,
`/p/lantern/configure?tab=documents`, `/p/lantern/history`.

It prints the password it set and the addresses to open, and stops everything it started (the made-up DEVs, the
variations' among them by the pid files the deploy step wrote; the runner; the kernel) on Ctrl-C or `kill -TERM`
of its pid, by pid only. Stopping takes about ten seconds, because the kernel pushes what waits first. The files
for a host are in `../deploy`; nothing is deployed.
