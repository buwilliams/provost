#!/bin/sh
# A stand-in for an agent tool, for Provost's tests and its demonstration.
# It reaches no model and spends nothing: every cost it reports is made up.
#
# It takes the flags of the adaptor's row "claude" and behaves as that row
# expects: with --print it reads its agent package on standard input, prints a
# stream of events in Claude Code's stream-json shapes, calls Provost's
# commands by the command line `provost` with the token in its environment,
# and ends.
#
# It has a second voice, Codex's, chosen by its first word. `exec` (or
# `exec resume <number>`) is an unattended run as the adaptor's row "codex"
# starts one: it takes that row's flags and no others (any other ends it
# with exit code 2, as the tool's own reading of its command line would;
# `exec resume` takes no -C), reads its agent package on standard input
# (the last word, `-`), and prints the events of `codex exec --json` that
# Provost's reader reads: `thread.started` with a session number it makes
# itself (resumed: the number it was given), `turn.started`,
# `item.started` and `item.completed` for each command (shown with the
# shell it ran in) and each thing said, and `turn.completed` with the
# tokens used, which is the only word of what it used and comes only when
# the turn ends. A cost of N dollars in the markers below is said as
# tokens: 200000 x N of input, half of it from the cache, and 10000 x N
# of output. Stopped mid-turn it says nothing and leaves with exit code 1.
# While its helpers work it says what the real tool says and no more: one
# `collab_tool_call`, `wait`, with no prompt and no states, begun and then
# completed; nothing a helper does is in its stream.
#   fake: signin     the first session ends as the real tool does signed
#                    out: "Reconnecting... n/5 (unexpected status 401
#                    Unauthorized: ...)" as errors in its stream, then a
#                    turn that failed with those words, and exit code 1
#   fake: nologin    the first session says "Not logged in" on standard
#                    error only, with no failed turn, and exit code 1
#   fake: used N     the first session ends one turn saying the tokens of N
#                    dollars, and then breaks (exit 3); resumed, it works,
#                    and the tokens it then says are the thread's whole
#                    total, as the real tool's are: N and its own together
#   fake: budget     every session stops at the tool's own budget of
#                    tokens: "budget reached" as an error, a turn that
#                    failed with the same words, no usage, exit code 1
#   fake: limit      the first session ends as a turn that failed with
#                    the words of a plan at its usage limit, exit code 1
#   fake: spend, burn, polite
#                    are Claude Code's own (a cost said midway, a dollar
#                    bound, an end said at an interrupt): this voice has
#                    none of them, and works on
#
# It has a third voice, Antigravity's, chosen by a word of that tool's own
# among its words: `--input-format` is an unattended run as the adaptor's
# row "antigravity" starts one. It takes that row's flags and no others
# (any other ends it with exit code 2), wants the tool's own update
# switched off in its environment (AGY_CLI_DISABLE_AUTO_UPDATE=true), and
# reads its agent package as the tool does: one line of JSON on standard
# input, a `user` event (anything else is an `ERROR` result and exit code
# 1). It prints the events of `agy --output-format stream-json` that
# Provost's reader reads: `init` with a session number it makes itself
# (`--conversation <number>`: the number it was given), a `step_update`
# for each thing said (in two pieces) and each command (begun, then done
# with its output), and `result`. It says tokens and no dollars, on the
# steps that are done and summed in the result: a cost of N dollars in the
# markers below is 200000 x N of input read new, 400000 x N read from the
# cache and 20000 x N of output. It says whether the file that names
# Provost's server (.agents/mcp_config.json) is in its folder and holds its
# token. Stopped mid-turn it says nothing and leaves with exit code 1.
#   fake: signin     the first session ends as an `ERROR` result with the
#                    words "authentication required", and exit code 1
#   fake: nologin    the first session says those words on standard error
#                    only, with no result, and exit code 1
#   fake: used N     the first session ends one turn saying the tokens of N
#                    dollars, and then breaks (exit 3); resumed, it works
#   fake: limit      the first session ends as an `ERROR` result with the
#                    words of a plan at its quota, an `AGY_ERROR` line on
#                    standard error, and exit code 3; `fake: limit N`: a
#                    step said the tokens of N dollars before that
#   fake: refuse     the first session ends well (`SUCCESS`, exit code 0)
#                    and names an action it refused with nobody to ask
#   fake: spend N    a step that is done says the tokens of N dollars, and
#                    it goes on working (it stalls)
#   fake: burn, polite
#                    are Claude Code's own: this voice has neither
#
# What it does is chosen by a marker: in the text of a Task open on a
# Feature the session takes, or in the Feature's own text. The session's
# own are listed further down; these are what the whole process does:
#   fake: crash      exits 3 midway, with a command left in flight
#   fake: stall      says it started, then says nothing more
#   fake: deaf       the same, and it does not end at an interrupt
#   fake: child      starts two children (one let out of its process group),
#                    notes their numbers in .git/fake-children, and stalls
#   fake: silent     ends without a word to Provost
#   fake: keep       makes a file, commits, does not push, and ends
#   fake: strew      leaves a file uncommitted in its working copy and ends
#   fake: signin     the first session ends as the tool does when its
#                    sign-in has run out: a failed result that says "Please
#                    run /login"; the sessions after it work
#   fake: spend N    says it has cost N dollars so far, in a line of its
#                    stream, and goes on working (it stalls)
#   fake: burn N     says nothing of cost while it works, as the real tool
#                    does. Where it was started with the tool's own bound
#                    (--max-budget-usd) at N dollars or under, it ends as the
#                    tool does at its bound: a failed result
#                    `error_max_budget_usd` that says a cent more than the
#                    bound, and exit code 1. Resumed, it works the Feature
#   fake: polite     at an interrupt it ends as the real tool does: a failed
#                    result `error_during_execution` with what it cost so
#                    far, and exit code 0
# A Task the kernel itself made carries a fixed role, and no marker; the
# session takes it, or a run of its own is given its agent package; the stand-in
# works these by the scratch Product's own made-up
# deploy step (fixtures/lantern-deploy/dev.sh, committed into the scratch
# repository as deploy/dev.sh):
#   dev_up           runs `deploy/dev.sh up <line>`, which serves the line's
#                    made-up page on a local port; then reports: deploy
#                    record with the commit and that address, task finish
#   dev_down         runs `deploy/dev.sh down <line>`; then reports: deploy
#                    record --off true, task finish
# Where the step fails it parks the Task with why.
#   land             fetches, merges the variation's branch (named in the
#                    Task's text) into its own, pushes, and reports: loop
#                    start, loop land with the merge commit, task finish.
#                    Where the variation's own words (the quoted lines of
#                    the Task's text) carry "cannot be joined", or the merge
#                    fails, it parks the Task with that reason instead
#   unland           reverts the landing commit (named in the Task's text),
#                    pushes, and reports: loop start, loop land, task finish
#
# As the study of a Product brought in (its agent package says so) it reads
# NOTES.md, README.md and DEPLOY.md in its folder, writes three documents by
# `provost spec write` (way/how-it-works-today.md, study.md, and judged.md:
# one list "What was judged" of the listed lines that have no number, what it
# judged, why, and what to say to Provost to change it), raises no ask,
# changes no file, and ends. Where his words carry "fake: scribble"
# it also leaves a file in its working copy, against its agent package.
#
# As the run that formalizes a Product (its agent package says so) it writes a
# throwaway loader under its run folder, runs it, loads what it wrote with
# `provost load`, hands vision.md over by `provost spec write`, and ends.
# For a Product brought in the loader reads NOTES.md: one Outcome, one
# undated Release, each numbered line a Feature under its own number with
# its state, and the count the notes state themselves (no Task: a Feature
# that is not done is itself the work owed); where the notes carry "Budget: $n" the Release has that
# cap, and where they carry "Spent: $n as of <day>" the load holds that
# figure and names the line as its cause. For a new Product it makes one
# Outcome and one Feature, whose document carries "fake: make", from the
# first line of his words, and no Task. Where his words carry "fake: no load" it ends with no load;
# where they carry "fake: signin once" the first such run of the Product
# ends as the tool does when it is not signed in, and the next one works.
#
# As a line's coordinating session (its agent package says so) it first works the
# kernel's own jobs its agent package lists (`provost run start --task`, then the
# job as below, in the line's working copy). Then it works the Features its
# package lists that are written for it: those whose page, or one of whose
# Tasks, carries a marker. It starts one helper for each, all at once: each
# takes its Feature with `provost run start --feature`, which prints the
# Feature's agent package as plain text, and notes when it began and ended in
# .git/fake-helper-<feature>-began and -ended. The session then, for each:
# commits and pushes, records a check, finishes the Tasks open on the
# Feature, lands the pass with the commit and, since its helper did not,
# marks the Feature done (the agent first, the session second: "fake: own"
# is the agent doing it).
# The marker is the first in the Feature's agent package:
#   fake: work, make, check, helper
#                        as above
#   fake: slow N, helper slow N
#                        its helper works N seconds (not when resumed)
#   fake: judge          the same, and a Task's result says a question it
#                        settled itself, with why: no ask is raised
#   fake: his            raises one ask that holds work and names the
#                        Feature, leaves that Feature alone, and goes on
#   fake: cost N         the session ends saying it cost N dollars
#   fake: leave          its helper takes the Feature and the session ends
#                        without landing or finishing anything of it
#   fake: cannot         its agent cannot go on: one Task says why, and the
#                        Feature is parked
#   fake: two            the first pass finishes the Tasks open on it,
#                        records two more that it found, lands, and asks
#                        for "done", which Provost refuses while they are
#                        open; the next pass finishes both, makes none,
#                        and "done" is taken
#   fake: recover        two unchanged passes, then a verified improvement
#                        on the coordinator's recovery assignment
#   fake: grow           lands the pass, finishes nothing, and records one
#                        more Task on the Feature: it does not converge
#   fake: plan           (in the Feature's document) as "fake: work"
#   fake: unpushed       the push is tried and refused: nothing is landed
#   fake: own            its helper, the Feature's own agent, finishes the
#                        Tasks open on it, records the check and marks its
#                        own Feature done (noted in
#                        .git/fake-helper-<feature>-done); the session
#                        commits, pushes and lands the pass, and no more
#   fake: nopush         the session commits and does not push, then lands
#                        the pass and marks the Feature done as usual
# and the whole session does what one of these says, where a Feature it
# took carries it: crash, stall, deaf, child, silent, signin, strew, keep,
# spend N, and busy N (one command N seconds long, then the work).
# It ends "nothing_ready"; with nothing written for it, "held".
#
# As a turn of Provost on words of his (its agent package says so) it answers
# through the commands as such a turn would, chosen by plain words in his
# message, the first of these that fits. Every reply begins "A stand-in
# agent is playing, so this is a canned reply:".
#   fake: save West destination
#                        adds West from a Delivery conversation
#   fake: is West configured?
#                        checks the saved destinations and replies
#   fake: mute           ends without a reply (the program then answers)
#   pause the work       pauses the Product, as he said, and replies with
#                        what the pause stopped and an offer of `resume`
#   go on                resumes it, and replies
#   fake: offer          replies with an offer of `resume`, his alone to press
#   Feedback from, bill  replies, and marks his words as come from outside
#   which do you want    raises an ask of the kind scope, and replies
#   a last line ending ? replies only (a question): it says that a stand-in
#                        reaches no model and cannot answer
#   from now on, always, never
#                        makes a row that stands at the level, and replies
#   due YYYY-MM-DD       at a Release: changes its due date, and replies
#                        (a redirection, handed on)
#   anything else        at a Feature or a Task: makes one Task under that
#                        Feature whose text carries "fake: make", and replies
#                        with what it will do, handed on (a correction);
#                        at any other level: replies that the words are kept

# Asked what it is, as any tool can be: the kernel reads this first word and says on every page that a
# stand-in is playing.
if [ "$1" = "--provost-session" ]; then
  shift
  exec python3 -u -c '
import os,sys,json,time
out=open(os.environ.pop("STAND_IN_SESSION_EVENTS"),"a")
def event(k,v):
    print(json.dumps({k:v}),file=out,flush=True)
event("session",os.environ["PROVOST_SESSION"])
print("Provost stand-in • interactive session")
folder=os.environ.pop("STAND_IN_ATTACHED",None)
if folder:
    import subprocess,threading,signal
    # As with the headless fixture, a crash leaves the worker for restart
    # recovery. A clean stop still signals its process group.
    signal.signal(signal.SIGHUP,signal.SIG_IGN)
    def worker():
        with open(folder+"/stand-in.prompt","rb") as src, open(folder+"/stand-in.stream","wb",buffering=0) as events:
            task=subprocess.Popen(sys.argv[1:],stdin=src,stdout=subprocess.PIPE)
            for line in task.stdout:
                events.write(line)
                try:
                    body=json.loads(line)
                except ValueError:
                    continue
                message=body.get("message") if isinstance(body,dict) else None
                if isinstance(message,str):
                    print(message)
                if isinstance(message,dict) and isinstance(message.get("content"),list):
                    for block in message["content"]:
                        if isinstance(block,dict) and block.get("text"): print(block["text"])
            os._exit(task.wait())
    threading.Thread(target=worker,daemon=True).start()
for s in sys.stdin:
    s=s.rstrip("\r\n")
    if s=="/exit": break
    if not s: continue
    if s=="fake: delete the Feature" and not folder and os.environ.get("PROVOST_PRODUCT")=="pebble":
        import subprocess
        event("prompt",s)
        for _ in range(100):
            result=subprocess.run(["provost","delete","--thing","FEA-1"],capture_output=True)
            if result.returncode==0: break
            time.sleep(0.025)
        event("done","Removed the Feature" if result.returncode==0 else result.stderr.decode())
        continue
    if s=="fake: record a change" and not folder and os.environ.get("PROVOST_PRODUCT")=="pebble":
        import subprocess
        def command(*args):
            return subprocess.run(["provost",*args],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL).returncode==0
        idle=command("change","--thing","FEA-1","--name","No turn yet")
        event("prompt",s)
        # Wait for the submitted prompt to be recorded before calling tools.
        for _ in range(100):
            if command("change","--thing","FEA-1","--name","Changed by a live session"): break
            time.sleep(0.025)
        replied=command("reply","--text","Change saved.","--intervention","change")
        event("done","Recorded once" if replied and not idle else "Scope check failed")
        continue
    event("prompt",s)
    if folder: continue
    if s.startswith("fake: wait"): time.sleep(2)
    answer="Received "+s
    print(answer)
    event("done",answer)
' "$@"
fi
if [ "$1" = "--version" ]; then
  echo "stand-in agent (it reaches no model and spends nothing)"
  exit 0
fi

all="$*"
# Conversations outside a Product and explicit profile drafts have no Product token.
home_args="$all"
case "$all" in
  "exec --model "*) home_args="exec ${all#exec --model * }" ;;
  "--model "*) home_args="${all#--model * }" ;;
esac
case " $home_args " in
  " --print --permission-mode auto --permission-prompts none "|" --print --dangerously-skip-permissions "|" exec --skip-git-repo-check --dangerously-bypass-approvals-and-sandbox --color never - "|*" --no-session-persistence "*|*" --ephemeral "*|" --print --disable-slash-commands "|" --print --disable-slash-commands --mode plan --sandbox ")
    [ -z "$PROVOST_TOKEN" ] && [ -z "$PROVOST_PRODUCT" ] || exit 2
    draft=$(cat)
    case "$draft" in
      *"Organize Provost Sources for the owner."*)
        printf '%s' "$draft" | python3 -c '
import json,sys
data=sys.stdin.read()
if data.startswith("{"):
    data=json.loads(data)["message"]["content"][-1]["text"]
ctx=json.loads(data.splitlines()[-1])
if ctx.get("guidance")=="fake: wait for correction":
    import time
    time.sleep(12)
product=ctx["product"]
if not product and "source-project" in ctx.get("work",{}) and ctx.get("guidance") != "fake: duplicate":
    product="source-project"
citations=[dict(source=s["id"],locator="Line 1",note="The owner supplied material for review.",relation="request") for s in ctx["material"]]
if not citations:
    ids=[s["id"] for s in ctx.get("unreadable",[])]
    plan=dict(product=product,name="Source project",summary="Library reference files.",items=[],ids=ids)
    print(json.dumps(dict(message="Review the destination.",plans=[plan])))
    sys.exit()
def item(ref,kind,name,parent=None):
    return dict(ref=ref,kind=kind,name=name,parent=parent,text="Demonstrate "+name.lower()+" with an example.",citations=citations)
items=[item("o","outcome","Readers find a book"),item("f","feature","Search the catalog","o"),item("t","task","Exercise a search","f")]
if ctx.get("guidance")=="fake: work":
    items[-1]["text"]+=" fake: work"
    citations[0]["quote"]="Find a book"
if product:
    for w in ctx["work"][product]["work"]:
        if w.get("kind")=="feature":
            items=[dict(item("f","feature",w["name"]),target=w["id"])]
            break
plan=dict(product=product,name="Source project",summary="A small library catalog.",items=items,questions=["Which books should be included?"])
print(json.dumps(dict(message="Review the proposed catalog.",plans=[plan])))
'
        exit $? ;;
      *"Provost Agent on the products screen."*|*"Provost Agent on the profiles screen."*)
        # Match the latest text field, ignoring the prior exchanges.
        latest=$(printf '%s' "$draft" | sed -n '$s/.*"text":"//p')
        case "$latest" in
          'What can I do?"'*) echo '{"message":"You can plan a new Product or bring in a repository."}' ;;
          'Which model?"'*) echo '{"message":"Quick uses gpt-test."}' ;;
          'What did you suggest?"'*)
            case "$draft" in
              *'"message":"You can plan a new Product or bring in a repository."'*) echo '{"message":"I suggested planning or importing."}' ;;
              *) exit 2 ;;
            esac ;;
          'A notebook"'*) echo '{"message":"Review the notebook before starting.","creation":{"words":"A notebook","bring":false}}' ;;
          'Change the model to sonnet"'*) echo '{"message":"Review the model change.","profile":{"name":"Quick","command":"claude --model sonnet"}}' ;;
          *) echo '{"message":"Review Quick before saving.","profile":{"name":"Quick","command":"codex --model gpt-test"}}' ;;
        esac
        exit 0 ;;
      *"Draft one Provost Agent profile."*) ;;
      *) exit 2 ;;
    esac
    case "$draft" in
      *"fake: invalid draft"*) echo '{"name":"Invalid","command":"codex ; echo invalid"}' ;;
      *"fake: no draft"*) echo 'Unable to draft' ;;
      *"fake: unique draft"*) printf '{"name":"Draft %s","command":"codex"}\n' "$$" ;;
      *'"name":"Quick"'*sonnet*) echo '{"name":"Quick","command":"claude --model sonnet"}' ;;
      *) echo '{"name":"Quick","command":"codex --model gpt-test"}' ;;
    esac
    exit 0
    ;;
esac
# Where the program that started the kernel set STAND_IN_NOTES to a folder, the stand-in notes there how it
# was started: its arguments one to a line, its whole environment, and, where STAND_IN_READS names a file
# under its home, what that file holds. A test reads them to see what a run is given.
if [ -n "$STAND_IN_NOTES" ] && mkdir -p "$STAND_IN_NOTES"; then
  noted="$STAND_IN_NOTES/${PROVOST_RUN:-none}"
  printf '%s\n' "$@" > "$noted.args"
  env > "$noted.env"
  [ -n "$STAND_IN_READS" ] && cat "$HOME/$STAND_IN_READS" > "$noted.read" 2>&1
fi
print=0
resume=0
session=""
prompt=""
bound=""
voice=claude
refused() { echo "error: unexpected argument '$1' found" >&2; exit 2; }
# Antigravity's voice is known by a word that only that tool has.
agy=0
for word in "$@"; do
  case "$word" in --input-format|--prompt-interactive|--conversation|--continue) agy=1 ;; esac
done
if [ "$agy" = 1 ]; then
  # Antigravity's voice: the flags of the row "antigravity" and no others.
  voice=agy
  in_json=0
  out_json=0
  unchecked=0
  while [ $# -gt 0 ]; do
    case "$1" in
      --model) shift ;;
      --input-format) [ "$2" = stream-json ] || refused "$1 $2"; in_json=1; print=1; shift ;;
      --output-format) [ "$2" = stream-json ] || refused "$1 $2"; out_json=1; shift ;;
      --dangerously-skip-permissions) unchecked=1 ;;
      --disable-slash-commands) ;;
      --conversation) [ $# -ge 2 ] || refused "$1"; session="$2"; resume=1; shift ;;
      --continue) session="the newest in this folder"; resume=1 ;;
      --prompt-interactive) [ $# -ge 2 ] || refused "$1"; prompt="$2"; shift ;;
      *) refused "$1" ;;
    esac
    shift
  done
  [ "$AGY_CLI_DISABLE_AUTO_UPDATE" = true ] || { echo "error: the stand-in speaks Antigravity only with its own update switched off (AGY_CLI_DISABLE_AUTO_UPDATE=true)" >&2; exit 2; }
  if [ "$print" = 1 ]; then
    [ "$out_json" = 1 ] && [ "$unchecked" = 1 ] && [ -z "$prompt" ] || { echo "error: the stand-in speaks Antigravity unattended only with --output-format stream-json and --dangerously-skip-permissions, and its prompt on standard input" >&2; exit 2; }
    # The session's number is the tool's own making: the kernel learns it from the stream.
    [ "$resume" = 1 ] || session=$(cat /proc/sys/kernel/random/uuid 2> /dev/null || uuidgen 2> /dev/null || echo "fake-conversation-$$-$(date +%s)")
    # Stopped mid-turn it says nothing more, and leaves with exit code 1.
    trap 'exit 1' INT TERM
  else
    [ "$out_json" = 0 ] && [ "$unchecked" = 0 ] || { echo "error: the stand-in is driven in Antigravity's voice with no word of formats or permissions" >&2; exit 2; }
  fi
elif [ "$1" = exec ]; then
  # Codex's voice, unattended: the flags of the row "codex" and no others.
  voice=codex
  print=1
  json=0
  stdin=0
  shift
  [ "$1" = resume ] && { resume=1; shift; }
  while [ $# -gt 0 ]; do
    case "$1" in
      --model) shift ;;
      --json) json=1 ;;
      --skip-git-repo-check|--dangerously-bypass-approvals-and-sandbox) ;;
      -c) [ $# -ge 2 ] || refused "$1"; shift ;;
      -C) [ "$resume" = 0 ] && [ $# -ge 2 ] || refused "$1"; cd "$2" || exit 2; shift ;;
      -) stdin=1 ;;
      -*) refused "$1" ;;
      *) [ "$resume" = 1 ] && [ -z "$session" ] || refused "$1"; session="$1" ;;
    esac
    shift
  done
  [ "$json" = 1 ] && [ "$stdin" = 1 ] || { echo "error: the stand-in speaks Codex only with --json and its prompt on standard input (-)" >&2; exit 2; }
  if [ "$resume" = 1 ]; then
    [ -n "$session" ] || { echo "error: no session to resume was named" >&2; exit 2; }
  else
    # The session's number is the tool's own making: the kernel learns it from the stream.
    session=$(cat /proc/sys/kernel/random/uuid 2> /dev/null || uuidgen 2> /dev/null || echo "fake-thread-$$-$(date +%s)")
  fi
  # Stopped mid-turn it says nothing more, and leaves with exit code 1.
  trap 'exit 1' INT TERM
elif [ "$1" = resume ]; then
  # Codex's voice, a session someone drives, resumed: by its number, or the newest in its folder.
  voice=codex
  resume=1
  shift
  while [ $# -gt 0 ]; do
    case "$1" in
      -c|--model) shift ;;
      -C) cd "$2" || exit 2; shift ;;
      --last) session="the newest he drove in this folder" ;;
      -*) refused "$1" ;;
      # As the tool reads them: the first word is the session's number, the one after it a prompt.
      *) if [ -z "$session" ]; then session="$1"; else prompt="$1"; fi ;;
    esac
    shift
  done
fi
while [ $# -gt 0 ]; do
  case "$1" in
    -p|--print) print=1 ;;
    --session-id) session="$2"; shift ;;
    --resume|-r) session="$2"; resume=1; shift ;;
    --max-budget-usd) bound="$2"; shift ;;
    --model|--output-format|--input-format|--mcp-config|--permission-mode|--permission-prompts|--allowedTools|--append-system-prompt|--add-dir) shift ;;
    -*) ;;
    *) prompt="$1" ;;
  esac
  shift
done

if [ "$print" = 0 ]; then
  echo "Expected a non-interactive coding agent request" >&2
  exit 2
fi

if [ "$voice" = agy ]; then
  # The prompt as the tool reads it: one line of JSON, a `user` event whose content is the text. The
  # text is taken out of its JSON string here: \n, \t, \" and \\ as they are meant.
  line=$(cat)
  case "$line" in
    '{"event":"user","message":{"content":"'*'"}}')
      package=$(printf '%s' "$line" | awk 'BEGIN { RS = "\001" } {
        s = $0
        sub(/^\{"event":"user","message":\{"content":"/, "", s)
        sub(/"\}\}\n?$/, "", s)
        out = ""
        while ((i = index(s, "\\")) > 0) {
          out = out substr(s, 1, i - 1)
          c = substr(s, i + 1, 1)
          if (c == "n") out = out "\n"; else if (c == "t") out = out "\t"; else if (c == "r") out = out "\r"
          else if (c == "u") { out = out "?"; s = substr(s, i + 6); continue }
          else out = out c
          s = substr(s, i + 2)
        }
        printf "%s", out s
      }')
      ;;
    *)
      printf '{"event":"result","result":{"conversation_id":"","status":"ERROR","response":"","error":"invalid stream input: the stand-in reads one line of JSON, a user event with its content as text","duration_seconds":0,"num_turns":0,"usage":{"input_tokens":0,"output_tokens":0,"thinking_tokens":0,"cache_read_tokens":0,"total_tokens":0}}}\n'
      exit 1
      ;;
  esac
else
  package=$(cat)
fi
n=0

# The time now, in seconds with a fraction. GNU date has %N; a Mac's date
# writes the letter instead, and perl (which a Mac has) tells it there.
now() {
  stamp=$(date +%s.%N)
  case "$stamp" in
    *[!0-9.]*) perl -MTime::HiRes=time -e 'printf("%.6f\n", time)' ;;
    *) printf '%s\n' "$stamp" ;;
  esac
}
# A command in a session of its own, in place of this shell: out of the run's
# process group. Linux has setsid; a Mac has none, and perl does it there.
apart() {
  if command -v setsid > /dev/null 2>&1; then
    exec setsid "$@"
  fi
  exec perl -MPOSIX -e 'setsid(); exec { $ARGV[0] } @ARGV or die "exec: $!\n"' "$@"
}
# Text as it may stand inside a JSON string: one line, no quote, no backslash.
plain() { printf '%s' "$1" | tr '\n\t' '  ' | tr -d '"\\' | cut -c1-600; }

items=0
# The tokens of N dollars, as Antigravity names them.
agy_usage() { awk -v d="$1" 'BEGIN { printf "{\"input_tokens\":%d,\"output_tokens\":%d,\"thinking_tokens\":%d,\"cache_read_tokens\":%d,\"total_tokens\":%d}", d * 200000, d * 20000, d * 5000, d * 400000, d * 220000 }'; }
# A step of Antigravity's stream: its state, its kind, and the rest of it as written.
agy_step() { printf '{"event":"step_update","step_update":{"conversation_id":"%s","step_index":%s,"state":"%s","step_type":"%s"%s}}\n' "$session" "$items" "$1" "$2" "$3"; }
says() {
  if [ "$voice" = agy ]; then
    # In two pieces, as the tool says a thing while it is still saying it; $2: the tokens the step used.
    items=$((items + 1))
    said=$(plain "$1")
    first=${said%% *}
    agy_step ACTIVE agent_response ",\"text_delta\":\"$first\""
    agy_step DONE agent_response ",\"text_delta\":\"${said#"$first"}\\n\"${2:+,\"usage\":$2}"
    return
  fi
  if [ "$voice" = codex ]; then
    items=$((items + 1))
    printf '{"type":"item.completed","item":{"id":"item_%s","type":"agent_message","text":"%s"}}\n' "$items" "$(plain "$1")"
    return
  fi
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"%s"}]},"session_id":"%s"}\n' "$(plain "$1")" "$session"
}

# A command begun and left in flight: its start, as the tool shows one, and no result.
begins() {
  if [ "$voice" = agy ]; then
    items=$((items + 1))
    agy_step ACTIVE tool ",\"tool_name\":\"run_command\",\"tool_info\":{\"name\":\"run_command\",\"parameters\":{\"CommandLine\":\"$(plain "$1")\"}}"
    return
  fi
  if [ "$voice" = codex ]; then
    items=$((items + 1))
    printf '{"type":"item.started","item":{"id":"item_%s","type":"command_execution","command":"/bin/bash -lc '"'"'%s'"'"'","aggregated_output":"","exit_code":null,"status":"in_progress"}}\n' "$items" "$(plain "$1")"
    return
  fi
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"fake_%s","name":"Bash","input":{"command":"%s"}}]},"session_id":"%s"}\n' "$2" "$(plain "$1")" "$session"
}

# The tool is not signed in: it ends as the tool does then, in its own words, with exit code 1.
not_signed_in() {
  if [ "$voice" = agy ]; then
    echo "Error: authentication required: sign in with an interactive session first" >&2
    printf '{"event":"result","result":{"conversation_id":"%s","status":"ERROR","response":"","error":"authentication required: sign in with an interactive session first","duration_seconds":0,"num_turns":0,"usage":%s}}\n' "$session" "$(agy_usage 0)"
    exit 1
  fi
  if [ "$voice" = codex ]; then
    # As the real tool said it in its trial: in its stream while it tries again, and then as the turn that failed.
    for try in 2 3 4 5; do
      printf '{"type":"error","message":"Reconnecting... %s/5 (unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: wss://api.made-up.example/v1/responses, cf-ray: made-up)"}\n' "$try"
    done
    printf '{"type":"turn.failed","error":{"message":"unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: https://api.made-up.example/v1/responses, cf-ray: made-up, request id: made-up"}}\n'
    exit 1
  fi
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Invalid API key · Please run /login"}]},"error":"authentication_failed","session_id":"%s"}\n' "$session"
  printf '{"type":"result","subtype":"success","is_error":true,"duration_ms":1,"num_turns":0,"result":"Invalid API key · Please run /login","session_id":"%s","total_cost_usd":0}\n' "$session"
  exit 1
}

# A command, as the tool shows one: its use, the command run, its result.
# The command's own output is left in $out and its exit code in $code.
runs() {
  n=$((n + 1))
  if [ "$voice" = agy ]; then
    begins "$1"
    out=$(sh -c "$1" 2>&1)
    code=$?
    agy_step DONE tool ",\"tool_name\":\"run_command\",\"duration_seconds\":0.01,\"tool_info\":{\"name\":\"run_command\",\"parameters\":{\"CommandLine\":\"$(plain "$1")\"},\"output\":\"$(plain "$out")\"}"
    return
  fi
  if [ "$voice" = codex ]; then
    items=$((items + 1))
    printf '{"type":"item.started","item":{"id":"item_%s","type":"command_execution","command":"/bin/bash -lc '"'"'%s'"'"'","aggregated_output":"","exit_code":null,"status":"in_progress"}}\n' "$items" "$(plain "$1")"
    out=$(sh -c "$1" 2>&1)
    code=$?
    status=completed
    [ "$code" = 0 ] || status=failed
    printf '{"type":"item.completed","item":{"id":"item_%s","type":"command_execution","command":"/bin/bash -lc '"'"'%s'"'"'","aggregated_output":"%s","exit_code":%s,"status":"%s"}}\n' "$items" "$(plain "$1")" "$(plain "$out")" "$code" "$status"
    return
  fi
  printf '{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"fake_%s","name":"Bash","input":{"command":"%s"}}]},"session_id":"%s"}\n' "$n" "$(plain "$1")" "$session"
  out=$(sh -c "$1" 2>&1)
  code=$?
  failed=false
  [ "$code" = 0 ] || failed=true
  printf '{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"fake_%s","content":"%s","is_error":%s}]},"session_id":"%s"}\n' "$n" "$(plain "$out")" "$failed" "$session"
}

# The end of a turn in Antigravity's voice: its status, the tokens of the whole start, and what else it says.
agy_result() { printf '{"event":"result","result":{"conversation_id":"%s","status":"%s","response":"%s","duration_seconds":1,"num_turns":1%s,"usage":%s}}\n' "$session" "$1" "$(plain "$2")" "$4" "$(agy_usage "$3")"; }
ends() {
  if [ "$voice" = agy ]; then
    # Its last words, on a step that says the tokens used; and the result, which says them for the whole start.
    says "$1" "$(agy_usage "$2")"
    agy_result SUCCESS "$1" "$2" ""
    exit 0
  fi
  if [ "$voice" = codex ]; then
    # Its last words, and then the tokens used: the only word of what it used, in tokens and not dollars.
    says "$1"
    # A resumed thread says its whole total: what it used before the resume ($before) is in the figure.
    awk -v d="$2" -v b="${before:-0}" 'BEGIN { d = d + b; printf "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":%d,\"cached_input_tokens\":%d,\"cache_write_input_tokens\":0,\"output_tokens\":%d,\"reasoning_output_tokens\":%d}}\n", d * 200000, d * 100000, d * 10000, d * 5000 }'
    exit 0
  fi
  printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":1,"num_turns":%s,"result":"%s","session_id":"%s","total_cost_usd":%s}\n' "$n" "$(plain "$1")" "$session" "$2"
  exit 0
}

# The id a command of Provost's answered with.
answered_id() { printf '%s\n' "$out" | sed -n 's/^  "id": "\([A-Za-z0-9-]*\)",\{0,1\}$/\1/p' | head -n 1; }

# As the tool does, it says which key it would pay with: none, when no key is in its environment.
key_source=none
[ -n "$ANTHROPIC_API_KEY" ] && key_source=ANTHROPIC_API_KEY
[ -n "$PROVOST_HOME" ] && key_source="a setting of Provost's own reached the run"
if [ "$voice" = agy ]; then
  # Antigravity's stream names the session, and no model (none was set on its command line), key or version.
  printf '{"event":"init","conversation_id":"%s","init":{"cwd":"%s","tools":["run_command","call_mcp_tool"],"permission_mode":"always-proceed"}}\n' "$session" "$(pwd)"
  items=$((items + 1))
  agy_step DONE user_input ""
  says "Provost's connection file: $(grep -q "Bearer $PROVOST_TOKEN\"" .agents/mcp_config.json 2> /dev/null && echo "it names this session's token" || echo none)."
elif [ "$voice" = codex ]; then
  # Codex's stream names the session, and no model, key or version.
  printf '{"type":"thread.started","thread_id":"%s"}\n{"type":"turn.started"}\n' "$session"
else
  printf '{"type":"system","subtype":"init","session_id":"%s","cwd":"%s","model":"stand-in","tools":["Bash"],"mcp_servers":[],"permissionMode":"auto","apiKeySource":"%s","claude_code_version":"stand-in"}\n' "$session" "$(pwd)" "$key_source"
fi
[ "$resume" = 1 ] && says "I was resumed: session $session."

# What may stand inside double quotes on a command line: letters, digits and plain marks.
safe() { printf '%s' "$1" | tr '\n\t' '  ' | tr -cd 'A-Za-z0-9 .,:;!?_-' | cut -c1-"${2:-200}"; }

# His words in the box that started a Product or brought one in, as the agent package quotes them.
box_words() { printf '%s\n' "$package" | sed -n '/^----- his words begin -----$/,/^----- his words end -----$/p' | sed '1d;$d'; }
folder=${PROVOST_RUN_FOLDER:-.}

case "$package" in
  *"# A study of a Product brought in"*"Locate the current specification"*)
    if [ -f spec.md ]; then
      cp spec.md "$folder/draft.md"
    else
      printf '%s\n' 'Draft reconstructed from repository files.' > "$folder/draft.md"
    fi
    printf '%s\n' 'Repository study. No production work requested.' > "$folder/study.md"
    runs "provost spec write --name spec.md --file text=$folder/draft.md"
    runs "provost spec write --name study.md --file text=$folder/study.md"
    ends "The specification and findings are in Sources." 0.03
    ;;
  *"# A study of a Product brought in"*)
    says "I am the study. I read NOTES.md, README.md and DEPLOY.md here, and change nothing."
    if [ ! -f NOTES.md ]; then
      # Said in its last words, which the kernel puts after why the Product could not be brought in.
      ends "The stand-in can study only kernel/fixtures/old-shape: it reads NOTES.md, and there is none in this folder" 0.03
    fi
    highest=$(sed -n 's/^- FEA-\([0-9]*\) .*/\1/p' NOTES.md | sort -n | tail -n 1)
    stated=$(sed -n 's/^Status: \([0-9]*\) of [0-9]* done.*/\1/p' NOTES.md | head -n 1)
    {
      echo "# How it works today"
      echo
      echo "## Its way of working"
      echo
      sed -n '/^## How we work$/,$p' NOTES.md | sed '1d'
      echo
      echo "## Its files of record"
      echo
      echo "NOTES.md lists its features, each with a number and a state, and a status line typed by hand."
      echo "tools/status.sh types that line into README.md, and the Makefile's check reads it."
      echo
      echo "## How it numbers things"
      echo
      echo "FEA-n, given by hand, the next free one. The highest used is FEA-$highest."
      echo
      echo "## How it deploys"
      echo
      [ -f DEPLOY.md ] && sed '1d' DEPLOY.md
      echo
      echo "## A second line of work"
      echo
      echo "Not today: one copy runs, and its files name no second place to try a change."
      echo
      echo "## What its method needs on a machine"
      echo
      echo "python3 and make. Its files name no login and no secret."
      echo
      echo "## Its money"
      echo
      if grep -q -e '^Budget: ' -e '^Spent: ' NOTES.md; then
        echo "NOTES.md keeps it, typed by hand:"
        grep -e '^Budget: ' -e '^Spent: ' NOTES.md
      else
        echo "Its files state no budget, no cap and no spend."
      fi
    } > "$folder/how.md"
    sed -n '/^## Features$/,/^## /p' NOTES.md | grep '^- ' | grep -v '^- FEA-[0-9]* ' | sed 's/^- //' > "$folder/unnumbered"
    {
      echo "# What the agents judged"
      echo
      echo "## What was judged"
      echo
      [ -s "$folder/unnumbered" ] || echo "Nothing: all of it was read."
      while IFS= read -r unnumbered; do
        echo "- NOTES.md lists a line with no number and no state: $(safe "$unnumbered" 80). Left out of the tree, because it has no number and no state. To change it, say to Provost: \"make it a Feature\"."
      done < "$folder/unnumbered"
    } > "$folder/judged.md"
    {
      echo "# What the study found"
      echo
      echo "File of record: NOTES.md (a list, one line for each feature: '- FEA-n Name: state')."
      echo
      echo "## Features, as NOTES.md has them"
      echo
      grep '^- FEA-[0-9]* ' NOTES.md
      echo
      echo "## Listed lines with no number"
      echo
      sed -n '/^## Features$/,/^## /p' NOTES.md | grep '^- ' | grep -v '^- FEA-[0-9]* '
      echo
      echo "## Counts its own files state"
      echo
      echo "- features_done: ${stated:-none stated} (NOTES.md and README.md, the line 'Status:')"
      echo
      echo "## Money its own files state"
      echo
      grep -e '^Budget: ' -e '^Spent: ' NOTES.md | sed 's/^/- /; s/$/ (NOTES.md)/'
      echo
      echo "## What reads or writes the file of record"
      echo
      echo "- tools/status.sh reads the status line of NOTES.md and writes it into README.md"
      echo "- Makefile, target check, reads the status line of NOTES.md"
    } > "$folder/study.md"
    runs "provost spec write --name way/how-it-works-today.md --file text=$folder/how.md"
    runs "provost spec write --name study.md --file text=$folder/study.md"
    runs "provost spec write --name judged.md --file text=$folder/judged.md"
    case "$(box_words)" in
      *"fake: scribble"*) runs "printf 'a study must not write here\n' > scribbled-by-the-study.txt" ;;
    esac
    ends "I said what I found, and changed nothing." 0.09
    ;;
  *"# Putting a Product into Provost's format"*)
    says "I am the run that formalizes. I write a loader, run it once, and load what it wrote."
    case "$(box_words)" in
      *"fake: no load"*) ends "I end with no load, as I was told to." 0.02 ;;
      *"fake: signin once"*)
        # The first such run of the Product finds the tool signed out; the one after it works.
        signed_in=$(dirname "$PROVOST_RUN_FOLDER")/fake-signed-in
        if [ ! -e "$signed_in" ]; then
          : > "$signed_in"
          not_signed_in
        fi ;;
    esac
    case "$package" in
      *"He started this Product from the words below"*)
        first=$(safe "$(box_words | sed -n '/[^ ]/{p;q;}')" 70)
        cat > "$folder/loader.sh" <<LOADER
#!/bin/sh
# A throwaway loader for a new Product: one Outcome and one Feature with its document, from the first line of his words.
cat <<JSON
{"items": [
  {"act": "make", "kind": "outcome", "id": "OUT-1", "name": "$first"},
  {"act": "make", "kind": "feature", "id": "FEA-1", "name": "$first", "text": "The first piece of work, from his words.", "outcome": "OUT-1"},
  {"act": "spec_write", "name": "features/FEA-1.md", "text": "# $first\\n\\nThe first piece of work, from his words. fake: make\\n"}
], "cause": "his words"}
JSON
LOADER
        vision="What it is for, in his words: $first"
        ;;
      *)
        cat > "$folder/loader.sh" <<'LOADER'
#!/bin/sh
# A throwaway loader for a Product brought in: reads NOTES.md of the folder it is run in.
# Its money, where the notes state it: "Budget: $400.00" is the cap of the Release that holds what is left,
# and "Spent: $120.50 as of 2026-03-15" is its cost so far, one figure; the load's cause names the lines that state them.
cents() { printf '%s' "$1" | tr -d '$,' | awk '{ printf "%d", $1 * 100 + 0.5 }'; }
budget=$(sed -n 's/^Budget: \(\$[0-9.,]*\).*/\1/p' NOTES.md | head -n 1)
spent=$(sed -n 's/^Spent: \(\$[0-9.,]*\).*/\1/p' NOTES.md | head -n 1)
day=$(sed -n 's/^Spent: .* as of \([0-9-]*\).*/\1/p' NOTES.md | head -n 1)
cap=""; [ -n "$budget" ] && cap=$(cents "$budget")
figure=""; [ -n "$spent" ] && figure=$(cents "$spent")
# The day's first moment, in ms since 1970, counted here: GNU date and a Mac's read a day in different words.
as_of=""; [ -n "$day" ] && as_of=$(printf '%s\n' "$day" | awk -F- '{ y = $1; m = $2; d = $3; if (m <= 2) { y--; m += 12 }; printf "%d000", (365 * y + int(y / 4) - int(y / 100) + int(y / 400) + int((153 * (m - 3) + 2) / 5) + d - 719469) * 86400 }')
awk -v cap="$cap" -v figure="$figure" -v as_of="$as_of" '
function esc(s) { gsub(/\\/, "\\\\", s); gsub(/"/, "\\\"", s); return s }
BEGIN {
  print "{\"items\": ["
  print "  {\"act\": \"make\", \"kind\": \"outcome\", \"id\": \"OUT-1\", \"name\": \"What it does today, as its notes have it\"},"
  printf "  {\"act\": \"make\", \"kind\": \"release\", \"id\": \"REL-1\", \"name\": \"As brought in\""
  if (cap != "") printf ", \"cap_cents\": %d", cap
  printf "}"
  if (figure != "") {
    printf ",\n  {\"act\": \"give_figure\", \"parts\": [{\"label\": \"Spent, as its notes have it\", \"kind\": \"other\", \"cents\": %d}]", figure
    if (as_of != "") printf ", \"as_of_ms\": %s", as_of
    printf "}"
  }
}
/^- FEA-[0-9]+ / {
  id = $2; rest = $0; sub(/^- FEA-[0-9]+ /, "", rest)
  at = index(rest, ": "); name = substr(rest, 1, at - 1); state = substr(rest, at + 2)
  printf ",\n  {\"act\": \"make\", \"kind\": \"feature\", \"id\": \"%s\", \"name\": \"%s\", \"outcome\": \"OUT-1\", \"release\": \"REL-1\"}", id, esc(name)
  to = ""; if (state == "done") to = "done"; else if (state == "in progress") to = "building"
  if (to != "") printf ",\n  {\"act\": \"feature_status\", \"feature\": \"%s\", \"to\": \"%s\"}", id, to
}
/^Status: [0-9]+ of [0-9]+ done/ { stated = $2 }
END {
  printf "\n]"
  if (stated != "") printf ",\n\"counts\": [{\"what\": \"features_done\", \"value\": %d}]", stated
  # A cap is his to give, as a figure is: a load that carries either names where its notes state it.
  if (figure != "" && cap != "") printf ",\n\"cause\": \"NOTES.md, the lines Budget and Spent\""
  else if (figure != "") printf ",\n\"cause\": \"NOTES.md, the line Spent\""
  else if (cap != "") printf ",\n\"cause\": \"NOTES.md, the line Budget\""
  print "}"
}
' NOTES.md
LOADER
        vision="What it is for, as its README has it: $(safe "$(sed -n '3p' README.md 2>/dev/null)" 160)"
        ;;
    esac
    runs "sh $folder/loader.sh > $folder/load.json"
    runs "provost load --json @$folder/load.json"
    if [ "$code" != 0 ]; then
      ends "The load was refused." 0.05
    fi
    printf '# Vision\n\n%s\n' "$vision" > "$folder/vision.md"
    runs "provost spec write --name vision.md --file text=$folder/vision.md"
    ends "I loaded the tree and handed the vision over." 0.11
    ;;
esac

case "$package" in
  *"# A turn of Provost on his words"*)
    said=$(printf '%s\n' "$package" | sed -n 's/^### His words (\(SAY-[0-9]*\))$/\1/p' | head -n 1)
    level=$(printf '%s\n' "$package" | sed -n 's/^- Level: \([a-z]*\) \([A-Za-z0-9-]*\) .*/\1 \2/p' | head -n 1)
    level_kind=${level% *}
    level_id=${level#* }
    feature=""
    [ "$level_kind" = feature ] && feature=$level_id
    [ "$level_kind" = task ] && feature=$(printf '%s\n' "$package" | sed -n 's/^- Under the Feature: \(FEA-[0-9]*\) .*/\1/p' | head -n 1)
    words=$(printf '%s\n' "$package" | sed -n '/^----- his words begin -----$/,/^----- his words end -----$/p' | sed '1d;$d')
    lower=$(printf '%s' "$words" | tr 'A-Z' 'a-z')
    first=$(safe "$(printf '%s\n' "$words" | sed -n '/[^ ]/{p;q;}')" 160)
    last=$(printf '%s\n' "$words" | sed -n '/[^ ]/h;${g;p;}')
    says "I am a turn of Provost on $said, said at the $level_kind $level_id."
    # Every reply of the stand-in begins by saying what it is.
    canned="A stand-in agent is playing, so this is a canned reply:"
    case "$lower" in
      *"fake: mute"*) ends "I end without a reply." 0.01 ;;
      "fake: save west destination"|"fake: is west configured?")
        if ! printf '%s\n' "$package" | grep -q '^### Delivery'; then
          runs "provost reply --text '$canned open Delivery to discuss destinations.' --intervention none"
          ends "I need the Delivery context." 0.01
        fi
        has_west() { printf '%s\n' "$out" | grep -Eq '"name":[[:space:]]*"West"'; }
        runs "provost destinations"
        if [ "$code" != 0 ]; then
          answer="I could not read destinations."
        elif [ "$lower" = "fake: save west destination" ] && ! has_west; then
          runs "provost destination save --name West --instructions 'Check the West service after deployment.'"
          if [ "$code" = 0 ]; then
            runs "provost destinations"
          fi
          if [ "$code" = 0 ] && has_west; then
            runs "provost reply --text '$canned I saved West. It follows verified main. Nothing was deployed.' --intervention change"
          else
            runs "provost reply --text '$canned I could not confirm West was saved.' --intervention none"
          fi
          ends "I answered the request to save West." 0.02
        elif has_west; then
          answer="Yes, West is configured."
        else
          answer="West is not configured."
        fi
        runs "provost reply --text '$canned $answer' --intervention question"
        ends "$answer" 0.01
        ;;
      *"pause the work"*)
        runs "provost pause"
        stopped=$(printf '%s' "$out" | tr -d '\n ' | sed -n 's/.*"stopped":\[\([^]]*\)\].*/\1/p' | tr -d '"')
        runs "provost reply --text '$canned the work is paused. Stopped where it was: ${stopped:-nothing was running}. Resume goes on from there.' --intervention redirection --offers '[{\"label\": \"Resume\", \"command\": \"resume\", \"input\": {\"product\": \"$PROVOST_PRODUCT\"}}]'"
        ends "I paused the work, as he said." 0.01
        ;;
      "go on"*)
        runs "provost resume"
        runs "provost reply --text '$canned the work is resumed.' --intervention redirection"
        ends "I resumed the work, as he said." 0.01
        ;;
      *"fake: offer"*)
        runs "provost reply --text '$canned to resume the work is yours alone. Press it when you are ready.' --intervention none --offers '[{\"label\": \"Resume the work\", \"command\": \"resume\", \"input\": {\"product\": \"$PROVOST_PRODUCT\"}}]'"
        ends "I offered what is his alone." 0.01
        ;;
      *"feedback from"*|*bill*)
        runs "provost reply --text '$canned this came from outside the work. It is kept under From outside, and nothing was changed.' --intervention outside --outside"
        ends "I marked it as come from outside." 0.01
        ;;
      *"which do you want"*)
        about=""
        [ "$level_kind" = product ] || about="--thing $level_id"
        runs "provost ask raise --holds true --kind scope --question \"$first\" --means 'The work on this waits for your choice.' $about"
        ask=$(answered_id)
        runs "provost reply --text '$canned that choice is yours. It is in what needs you as $ask.' --intervention question"
        ends "I raised $ask." 0.02
        ;;
    esac
    case "$last" in
      *"?")
        # It reaches no model, so it cannot answer: it says so, and does not pass one sentence off as an answer to every question.
        runs "provost reply --text '$canned it reaches no model and cannot answer a question. Your words are kept, and nothing was changed.' --intervention question"
        ends "I said that a stand-in cannot answer his question." 0.01
        ;;
    esac
    case "$lower" in
      *"from now on"*|*always*|*never*)
        runs "provost stand --kind how --text \"$first\" --thing $level_id"
        row=$(answered_id)
        runs "provost reply --text '$canned that stands from now on, as $row. Every run it bears on is told.' --will 'Give it to every run below the $level_kind.' --intervention standing --placed $level_id --hand_on"
        ends "I made $row stand." 0.02
        ;;
    esac
    due=$(printf '%s\n' "$lower" | sed -n 's/.*due \([0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]\).*/\1/p' | head -n 1)
    if [ -n "$due" ] && [ "$level_kind" = release ]; then
      runs "provost change --thing $level_id --due $due"
      runs "provost reply --text '$canned the Release is now due $due.' --will 'Tell the line the date moved.' --intervention redirection --placed $level_id --hand_on"
      ends "I moved the due date of $level_id." 0.02
    fi
    if [ -n "$feature" ]; then
      runs "provost make --kind task --name \"$(safe "$first" 70)\" --text \"From your words ($said): $first fake: make\" --role builder --features '[\"$feature\"]'"
      task=$(answered_id)
      if [ -z "$task" ]; then
        runs "provost reply --text '$canned your words are kept. I could not make a Task for them.' --intervention none"
        ends "The Task was refused." 0.02
      fi
      runs "provost reply --text '$canned I made one Task for this under the Feature, $task. Nothing wider was changed.' --will 'Have $task worked next.' --intervention correction --placed $task --hand_on"
      ends "I made $task under $feature." 0.02
    fi
    runs "provost reply --text '$canned your words are kept at this level. Nothing was changed.' --intervention none --placed $level_id"
    ends "I kept his words." 0.01
    ;;
esac

# The kernel's own jobs, worked by whoever holds one: a run of its own, or the line's session. It needs
# $task, $role, $jobtext (the Task's text, or an agent package that holds it) and $on_line; it leaves what it did
# in $did and what it cost in $cost, and never ends the process.
as_agent="GIT_AUTHOR_NAME='Stand-in Agent' GIT_AUTHOR_EMAIL=made-up GIT_COMMITTER_EMAIL=made-up git -c commit.gpgsign=false"
reports_loop() {
  commit=$(git rev-parse HEAD)
  runs "provost loop start"
  loop=$(answered_id)
  runs "provost loop land --loop $loop --commit $commit"
}
kernel_job() {
  case "$role" in
    dev_up)
      runs "sh deploy/dev.sh up $on_line"
      address=$(printf '%s\n' "$out" | sed -n 's/^\(http:[^ ]*\)$/\1/p' | tail -n 1)
      if [ "$code" != 0 ] || [ -z "$address" ]; then
        runs "provost task park --task $task --result 'the deploy step failed: $(safe "$out" 120)'"
        did="The deploy step failed."; cost=0.04; return
      fi
      runs "provost deploy record --commit $(git rev-parse HEAD) --address $address"
      if [ "$code" != 0 ]; then
        runs "provost task park --task $task --result 'the deploy was refused when it was recorded'"
        did="The deploy was not recorded."; cost=0.04; return
      fi
      runs "provost task finish --task $task --result 'on DEV at $address'"
      did="Line $on_line is served at $address."; cost=0.06
      ;;
    dev_down)
      runs "sh deploy/dev.sh down $on_line"
      if [ "$code" != 0 ]; then
        runs "provost task park --task $task --result 'the DEV could not be stopped: $(safe "$out" 120)'"
        did="The DEV could not be stopped."; cost=0.03; return
      fi
      runs "provost deploy record --off true"
      runs "provost task finish --task $task --result 'its DEV is stopped'"
      did="The DEV of line $on_line is stopped."; cost=0.03
      ;;
    land)
      theirs=$(printf '%s\n' "$jobtext" | sed -n 's/.*merge its branch `\([A-Za-z0-9._\/-]*\)`.*/\1/p' | head -n 1)
      branch=$(git rev-parse --abbrev-ref HEAD)
      if printf '%s\n' "$jobtext" | grep -q 'cannot be joined'; then
        runs "provost task park --task $task --result 'the two lines cannot be joined: both rewrote the same screen'"
        did="The variation could not be landed."; cost=0.04; return
      fi
      runs "git fetch --quiet origin $theirs"
      runs "$as_agent merge --quiet --no-ff -m 'land $theirs for $task' FETCH_HEAD"
      if [ "$code" != 0 ]; then
        runs "git merge --abort"
        runs "provost task park --task $task --result 'the merge of $theirs failed: $(safe "$out" 120)'"
        did="The merge failed."; cost=0.04; return
      fi
      runs "git push --quiet origin HEAD:$branch"
      reports_loop
      runs "provost task finish --task $task --result 'landed $theirs on $branch'"
      did="Done: $theirs is landed on $branch."; cost=0.14
      ;;
    unland)
      landed=$(printf '%s\n' "$jobtext" | sed -n 's/.*Revert the landing commit `\([0-9a-f]*\)`.*/\1/p' | head -n 1)
      branch=$(git rev-parse --abbrev-ref HEAD)
      if [ -z "$landed" ]; then
        runs "provost task park --task $task --result 'the Task names no landing commit to revert'"
        did="No landing commit was named."; cost=0.03; return
      fi
      runs "$as_agent revert --no-edit -m 1 $landed"
      if [ "$code" != 0 ]; then
        runs "git revert --abort"
        runs "provost task park --task $task --result 'the revert of the landing failed: $(safe "$out" 120)'"
        did="The revert failed."; cost=0.04; return
      fi
      runs "git push --quiet origin HEAD:$branch"
      reports_loop
      runs "provost task finish --task $task --result 'the landing is undone on $branch'"
      did="Done: the landing is undone on $branch."; cost=0.1
      ;;
    *) did="I know no job of the role $role."; cost=0.01 ;;
  esac
}
on_line=$(printf '%s\n' "$package" | sed -n 's/^Product: .*, line of work \([0-9]*\).*/\1/p' | head -n 1)

case "$package" in
  *"# The coordinating session of this line"*)
    says "I am the line's coordinating session. I look at where the line stands."
    runs "provost place"
    # The secrets its agent package names: it says whether each is in its environment, and never what one holds.
    for name in $(printf '%s\n' "$package" | sed -n 's/^Secrets in your environment, each under its own name: //p' | tr -d ','); do
      if printenv "$name" > /dev/null; then says "The secret $name is in my environment."; else says "The secret $name is not in my environment."; fi
    done
    branch=$(git rev-parse --abbrev-ref HEAD)
    spent=0.10
    worked=""
    # The kernel's own jobs first: a landing, its undoing, a DEV put up or taken down. The session takes each itself.
    for task in $(printf '%s\n' "$package" | sed -n 's/^- Ready: \(TSK-[0-9]*\) .*(kernel role [a-z_]*)$/\1/p; s/^- You hold: \(TSK-[0-9]*\) .*/\1/p'); do
      runs "provost run start --task $task"
      [ "$code" = 0 ] || continue
      jobtext=$(provost place --thing "$task" 2>/dev/null)
      role=$(printf '%s\n' "$package" | sed -n "s/^- Ready: $task .*(kernel role \([a-z_]*\))\$/\1/p" | head -n 1)
      [ -n "$role" ] || role=$(printf '%s\n' "$jobtext" | sed -n -E 's/^ *"role": "(land|unland|dev_up|dev_down)",?$/\1/p' | head -n 1)
      kernel_job
      says "$did"
      worked="$worked $task"
    done
    # The Features written for a stand-in: the Feature's page, or a Task on it, carries a marker.
    mine=""
    polite=0
    for feature in $(printf '%s\n' "$package" | sed -n 's/^- Feature: \(FEA-[0-9]*\) .*/\1/p'); do
      page=$(provost place --thing "$feature" 2>/dev/null)
      found=0
      case "$page" in *"fake: "*) found=1 ;; esac
      [ "$found" = 0 ] && provost spec read --name "features/$feature.md" 2>/dev/null | grep -q 'fake: ' && found=1
      if [ "$found" = 0 ]; then
        for note in $(printf '%s\n' "$page" | sed -n 's/^ *"id": "\(TSK-[0-9]*\)",\{0,1\}$/\1/p' | sort -u); do
          notepage=$(provost place --thing "$note" 2>/dev/null)
          case "$notepage" in *"fake: polite"*) polite=1 ;; esac
          case "$notepage" in *"fake: "*) found=1; break ;; esac
        done
      fi
      [ "$found" = 1 ] && mine="$mine $feature"
    done
    # As the real tool does at an interrupt: a failed end that says what it cost so far, and exit code 0.
    if [ "$polite" = 1 ] && [ "$voice" = claude ]; then
      trap 'printf '"'"'{"type":"result","subtype":"error_during_execution","is_error":true,"duration_ms":1,"num_turns":%s,"session_id":"%s","total_cost_usd":0.07}\n'"'"' "$n" "$session"; exit 0' INT
    fi
    if [ -z "$mine" ]; then
      if [ -n "$worked" ]; then
        runs "provost turn end --state nothing_ready"
        ends "I worked$worked." "$cost"
      fi
      case "$package" in
        *"- Feature: FEA-"*)
          runs "provost turn end --state held --note 'no Feature is written for the stand-in agent'"
          ends "No Feature carries a marker for the stand-in." 0.02
          ;;
      esac
      runs "provost turn end --state nothing_ready"
      ends "No Feature is left to work." 0.02
    fi
    # One helper for each Feature, all at once: it takes its Feature, is handed its agent package, and does its part.
    for feature in $mine; do
      (
        provost run start --feature "$feature" > "$folder/taken-$feature.json" 2>&1 || exit 0
        now > ".git/fake-helper-$feature-began"
        slow=$(sed -n 's/.*fake: \(helper \)\{0,1\}slow \([0-9]*\).*/\2/p' "$folder/taken-$feature.json" | head -n 1)
        [ "$resume" = 1 ] && slow=""
        sleep "${slow:-1}"
        printf 'made by a helper of the stand-in session for %s\n' "$feature" > "fake-$feature.txt"
        # The Feature's own agent marks its Feature done: its Tasks closed and the whole suite recorded first.
        if grep -q 'fake: own' "$folder/taken-$feature.json"; then
          for note in $(sed -n 's/^- \(TSK-[0-9]*\) .*/\1/p' "$folder/taken-$feature.json" | sort -u); do
            provost task finish --task "$note" --result "made fake-$feature.txt" > /dev/null 2>&1
          done
          provost check record --kind full --name 'the tests' --complete true --by stand-in --minutes 0.02 --passed 3 --failed 0 --features "[{\"feature\": \"$feature\", \"passed\": true}]" > /dev/null 2>&1
          provost feature status --feature "$feature" --to done > ".git/fake-helper-$feature-done" 2>&1
        fi
        now > ".git/fake-helper-$feature-ended"
      ) &
    done
    # Of its helpers Codex's stream says only that the session waits for them.
    if [ "$voice" = codex ]; then
      items=$((items + 1))
      printf '{"type":"item.started","item":{"id":"item_%s","type":"collab_tool_call","tool":"wait","sender_thread_id":"%s","receiver_thread_ids":[],"prompt":null,"agents_states":{},"status":"in_progress"}}\n' "$items" "$session"
    fi
    wait
    [ "$voice" = codex ] && printf '{"type":"item.completed","item":{"id":"item_%s","type":"collab_tool_call","tool":"wait","sender_thread_id":"%s","receiver_thread_ids":[],"prompt":null,"agents_states":{},"status":"completed"}}\n' "$items" "$session"
    says "My helpers worked$mine at once."
    # What the whole process does, where a Feature it took says so.
    all=$(for feature in $mine; do cat "$folder/taken-$feature.json" 2>/dev/null; done)
    case "$all" in
      *"fake: signin"*)
        # The first session of the line finds the tool signed out; the ones after it work.
        if [ ! -e .git/fake-signed-in ]; then
          : > .git/fake-signed-in
          not_signed_in
        fi
        ;;
    esac
    if [ "$voice" = agy ]; then
      case "$all" in
        *"fake: nologin"*)
          # Said outside its stream, with no result: the first session only.
          if [ ! -e .git/fake-signed-in ]; then
            : > .git/fake-signed-in
            echo "Error: authentication required" >&2
            exit 1
          fi
          ;;
        *"fake: used "*)
          # A turn that ended well and said what it used, and then the process breaks: the first session
          # only. Resumed, it works the Feature and says what that start used.
          if [ "$resume" != 1 ]; then
            used=$(printf '%s\n' "$all" | sed -n 's/.*fake: used \([0-9.]*\).*/\1/p' | head -n 1)
            says "One turn is done." "$(agy_usage "$used")"
            agy_result SUCCESS "One turn is done." "$used" ""
            echo "the stand-in agent breaks here, after a turn that said its usage" >&2
            exit 3
          fi
          ;;
        *"fake: limit"*)
          # The limit of the plan's use: a failed result in the tool's words, and its line on standard error. The first session only.
          if [ ! -e .git/fake-limit-hit ]; then
            : > .git/fake-limit-hit
            # With a figure after the marker, a step was done first and said the tokens of that many dollars.
            used=$(printf '%s\n' "$all" | sed -n 's/.*fake: limit \([0-9.][0-9.]*\).*/\1/p' | head -n 1)
            [ -z "$used" ] || says "I began the work." "$(agy_usage "$used")"
            echo 'AGY_ERROR: {"status":"RESOURCE_EXHAUSTED","code":429,"retryable":false,"message":"You have exhausted your quota on this model."}' >&2
            agy_result ERROR "" "${used:-0}" ',"error":"You have exhausted your quota on this model.","finished_reason":"error"'
            exit 3
          fi
          ;;
        *"fake: refuse"*)
          # An action refused with nobody to ask: skipped, named, and the turn still ends well. The first session only.
          if [ ! -e .git/fake-refused ]; then
            : > .git/fake-refused
            says "I pushed nothing: that was not allowed." "$(agy_usage 0.10)"
            echo "[agy] permission denied for run_command (git push): add command(git) to permissions.allow to allow it" >&2
            agy_result SUCCESS "I pushed nothing: that was not allowed." 0.10 ',"denied_actions":[{"tool":"run_command","target":"git push --quiet origin HEAD"}]'
            exit 0
          fi
          ;;
        *"fake: spend "*)
          # A step that is done says what it used, as each of the tool's does; then it goes on.
          if [ "$resume" != 1 ]; then
            so_far=$(printf '%s\n' "$all" | sed -n 's/.*fake: spend \([0-9.]*\).*/\1/p' | head -n 1)
            items=$((items + 1))
            agy_step DONE checkpoint ",\"usage\":$(agy_usage "$so_far")"
            says "I will now say nothing."
            sleep 3600
          fi
          ;;
      esac
    fi
    if [ "$voice" = codex ]; then
      case "$all" in
        *"fake: nologin"*)
          # Said outside its stream, with no failed turn: the first session only.
          if [ ! -e .git/fake-signed-in ]; then
            : > .git/fake-signed-in
            echo "Error: Not logged in" >&2
            exit 1
          fi
          ;;
        *"fake: used "*)
          # A turn that ended well and said what it used, and then the process breaks: the first session
          # only. Resumed, it works the Feature and says the thread's whole total: that turn's and its own.
          used=$(printf '%s\n' "$all" | sed -n 's/.*fake: used \([0-9.]*\).*/\1/p' | head -n 1)
          [ "$resume" = 1 ] && before=$used
          if [ "$resume" != 1 ]; then
            says "One turn is done."
            awk -v d="$used" 'BEGIN { printf "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":%d,\"cached_input_tokens\":%d,\"output_tokens\":%d,\"reasoning_output_tokens\":%d}}\n", d * 200000, d * 100000, d * 10000, d * 5000 }'
            echo "the stand-in agent breaks here, after a turn that said its usage" >&2
            exit 3
          fi
          ;;
        *"fake: budget"*)
          # The tool's own budget of tokens, reached: said as the real tool says it, with no usage. Every session.
          printf '{"type":"error","message":"budget reached"}\n'
          printf '{"type":"turn.failed","error":{"message":"budget reached"}}\n'
          exit 1
          ;;
        *"fake: limit"*)
          # The limit of the plan's use: a turn that failed, in the tool's words. The first session only.
          if [ ! -e .git/fake-limit-hit ]; then
            : > .git/fake-limit-hit
            printf '{"type":"error","message":"You have hit your usage limit. Try again at 3:15 PM."}\n'
            printf '{"type":"turn.failed","error":{"message":"You have hit your usage limit. Try again at 3:15 PM."}}\n'
            exit 1
          fi
          ;;
      esac
    fi
    case "$all" in
      *"fake: crash"*)
        begins "make all" crash
        echo "the stand-in agent breaks here, as it was told to" >&2
        exit 3
        ;;
      *"fake: spend "*)
        # A line of its stream that says what it has cost so far, as the tool's does; then it goes on.
        [ "$resume" = 1 ] || [ "$voice" != claude ] || { so_far=$(printf '%s\n' "$all" | sed -n 's/.*fake: spend \([0-9.]*\).*/\1/p' | head -n 1)
        printf '{"type":"result","subtype":"success","is_error":false,"duration_ms":1,"num_turns":1,"result":"I go on working.","session_id":"%s","total_cost_usd":%s}\n' "$session" "$so_far"
        says "I will now say nothing."
        sleep 3600
        }
        ;;
      *"fake: burn "*)
        # No word of cost while it works. Started with the tool's own bound at or under what it would
        # cost, it ends there as the tool does; resumed, or with no such bound, it works the Feature.
        would=$(printf '%s\n' "$all" | sed -n 's/.*fake: burn \([0-9.]*\).*/\1/p' | head -n 1)
        if [ "$resume" != 1 ] && [ -n "$bound" ] && awk -v w="$would" -v b="$bound" 'BEGIN { exit !(w >= b) }'; then
          over=$(awk -v b="$bound" 'BEGIN { printf "%.2f", b + 0.01 }')
          printf '{"type":"result","subtype":"error_max_budget_usd","is_error":true,"duration_ms":1,"num_turns":%s,"session_id":"%s","total_cost_usd":%s}\n' "$n" "$session" "$over"
          exit 1
        fi
        ;;
      *"fake: stall"*)
        says "I will now say nothing."
        sleep 3600
        ;;
      *"fake: deaf"*)
        trap '' INT
        says "I will now say nothing, and I do not end at an interrupt."
        sleep 3600
        ;;
      *"fake: child"*)
        sleep 3600 &
        inside=$!
        apart sleep 3600 &
        outside=$!
        echo "$inside $outside" > .git/fake-children
        says "I started two children and will now say nothing."
        sleep 3600
        ;;
      *"fake: silent"*) ends "I end without a word to Provost." 0.01 ;;
      *"fake: busy "*)
        # One command that takes N seconds, in flight all that while; then the work as usual.
        seconds=$(printf '%s\n' "$all" | sed -n 's/.*fake: busy \([0-9]*\).*/\1/p' | head -n 1)
        [ "$resume" = 1 ] || runs "sleep ${seconds:-2}"
        ;;
      *"fake: strew"*)
        runs "printf 'left behind\n' > strewn.txt"
        runs "provost turn end --state nothing_ready"
        ends "A file is left." 0.05
        ;;
      *"fake: keep"*)
        runs "git add -A . && git -c commit.gpgsign=false commit --quiet -m 'stand-in work, not pushed'"
        runs "provost turn end --state held --note 'it cannot be pushed from here; the work is committed at $(git rev-parse --short=12 HEAD)'"
        ends "The commit is named." 0.05
        ;;
    esac
    for feature in $mine; do
      taken="$folder/taken-$feature.json"
      pass=$(sed -n 's/.*`provost loop land --loop \(LOOP-[0-9]*\) .*/\1/p' "$taken" | head -n 1)
      [ -n "$pass" ] || continue
      # The Tasks open on it, as its agent package lists them.
      notes=$(sed -n 's/^- \(TSK-[0-9]*\) .*/\1/p' "$taken" | sort -u | tr '\n' ' ')
      case "$(cat "$taken")" in
        *"fake: leave"*) continue ;;
        *"fake: cannot"*)
          # It cannot go on: a Task that says why (once), and the Feature is parked.
          case "$(cat "$taken")" in
            *"Cannot go on with $feature"*) ;;
            *) runs "provost make --kind task --name 'Cannot go on with $feature' --text 'What this needs is not in the repository, and nothing here says where it comes from. Say where it is, then set the Feature building again.' --features '[\"$feature\"]'" ;;
          esac
          runs "provost feature status --feature $feature --to parked"
          says "The agent at $feature could not go on: it said why in a Task and parked the Feature."
          continue
          ;;
        *"fake: his"*)
          # What is his alone: one ask that names the Feature, and that Feature alone waits.
          runs "provost ask raise --holds true --kind scope --thing $feature --question 'Which of the two shapes of $feature do you want?'"
          continue
          ;;
      esac
      # Every pass over the Feature has a commit of its own, also one that found the file as it should be.
      case "$(cat "$taken")" in
        *"fake: nopush"*) runs "git add fake-$feature.txt && git -c commit.gpgsign=false commit --quiet --allow-empty -m 'stand-in work for $feature'" ;;
        *) runs "git add fake-$feature.txt && git -c commit.gpgsign=false commit --quiet --allow-empty -m 'stand-in work for $feature' && git push --quiet origin HEAD:$branch" ;;
      esac
      # Another line of work landed first: take its work in, and push again, a few times.
      tries=0
      while [ "$code" != 0 ] && [ "$tries" -lt 5 ]; do
        tries=$((tries + 1))
        runs "git pull --quiet --rebase origin $branch && git push --quiet origin HEAD:$branch"
      done
      if [ "$code" != 0 ]; then
        runs "provost make --kind task --name 'Push the work of $feature' --text 'The push to $branch was refused six times; the commit is not on the remote.' --features '[\"$feature\"]'"
        continue
      fi
      commit=$(git rev-parse HEAD)
      case "$(cat "$taken")" in
        *"fake: own"*)
          # Its agent marked its own Feature done: the session lands the pass, and no more.
          runs "provost loop land --loop $pass --commit $commit"
          says "The agent at $feature marked its own Feature done; I landed its pass."
          continue
          ;;
      esac
      runs "provost check record --kind full --name 'the tests' --complete true --by stand-in --minutes 0.02 --passed 3 --failed 0 --features '[{\"feature\": \"$feature\", \"passed\": true}]'"
      case "$(cat "$taken")" in
        *"fake: recover"*)
          if ! grep -q 'Recovery pass' "$taken"; then
            runs "provost run report --loop $pass --progress unchanged --text 'Two skips against a target of three' --remaining 'One skip' --next 'Measure angle' --approach 'Adjust speed'"
            runs "provost loop land --loop $pass --commit $commit"
            continue
          fi
          runs "provost run report --loop $pass --judgment change --text 'Try angle because speed did not change the count.'"
          runs "provost run report --loop $pass --progress improved --text 'Three skips in the same test' --remaining none --next 'Recheck with the full suite' --approach 'Adjust angle'"
          ;;
        *"fake: grow"*)
          if grep -q 'Attempt review for' "$taken"; then
            runs "provost run report --loop $pass --judgment change --text 'Try another method for $pass and check again.'"
          fi
          runs "provost run report --loop $pass --progress unchanged --text 'Still finding gaps' --remaining 'Open Tasks' --approach 'Inspect $pass' --next 'Check the next case'"
          runs "provost make --kind task --name 'One more thing found on $feature' --text 'Found in $pass and not put right. fake: grow' --features '[\"$feature\"]'"
          runs "provost loop land --loop $pass --commit $commit"
          continue
          ;;
      esac
      case "$(cat "$taken")" in
        *"fake: two"*)
          if grep -q '^This is its first pass' "$taken"; then
            for note in $notes; do
              runs "provost task finish --task $note --result 'made fake-$feature.txt'"
            done
            runs "provost make --kind task --name 'The file of $feature has no last line' --text 'Found in $pass while building: fake-$feature.txt ends without a newline. Not put right in this pass.' --features '[\"$feature\"]'"
            runs "provost make --kind task --name 'A rule: name the files of $feature in the README' --text 'Found in $pass: the README lists every file, and fake-$feature.txt is not in it.' --features '[\"$feature\"]'"
            runs "provost run report --loop $pass --progress unchanged --text 'Missing final newline and README entry' --remaining 'Two edits' --next 'Check both files' --approach 'Inspect the output'"
            runs "provost loop land --loop $pass --commit $commit"
            # Asked for, and refused: a Feature is done only when no Task on it is open.
            runs "provost feature status --feature $feature --to done"
            says "The agent at $feature recorded two Tasks and landed $pass. Done was refused while they are open: the next pass takes them up."
            continue
          fi
          ;;
      esac
      for note in $notes; do
        case "$(cat "$taken")" in
          *"fake: judge"*) runs "provost task finish --task $note --result 'made fake-$feature.txt. A question came up (which of two names for the file) and I settled it myself: the shorter one, since the Feature says to keep names short.'" ;;
          *) runs "provost task finish --task $note --result 'made fake-$feature.txt'" ;;
        esac
      done
      case "$(cat "$taken")" in
        *"fake: recover"*) ;;
        *) runs "provost run report --loop $pass --progress improved --text 'The file passed all three checks' --remaining none --next 'Verify combined work' --approach 'Write the file and check its contents'" ;;
      esac
      runs "provost loop land --loop $pass --commit $commit"
      runs "provost feature status --feature $feature --to done"
      case "$(cat "$taken")" in *"fake: cost "*) spent=$(sed -n 's/.*fake: cost \([0-9.]*\).*/\1/p' "$taken" | head -n 1) ;; esac
    done
    case "$all" in
      *"fake: report"*) runs "provost run report --text 'Worked$mine together. The Outcome still needs a user check.'" ;;
    esac
    runs "provost turn end --state nothing_ready"
    ends "My helpers worked$mine; each is landed and recorded, or waits on him alone." "$spent"
    ;;
esac

# A run of its own for one of the kernel's jobs: its agent package names the Task and its fixed role.
task=$(printf '%s\n' "$package" | sed -n 's/^# Your Task: \(TSK-[0-9]*\) .*/\1/p' | head -n 1)
role=$(printf '%s\n' "$package" | sed -n 's/^The kernel made this Task at his word, with the fixed role `\([a-z_]*\)`\.$/\1/p' | head -n 1)
says "I am to work $task (${role:-no role})."
[ -n "$role" ] || ends "I found no job to do." 0.01
jobtext=$package
kernel_job
ends "$did" "$cost"
