# Provost on a host

Provost can be deployed to Fly.io, behind its own sign-in. These files are what that deploy uses. **The steps, with their commands, are in [RUNBOOK-CLOUD.md](../RUNBOOK-CLOUD.md)**, which is written to a coding agent that has been handed it. This is the detail behind them: what each file does, the notes on each step by the runbook's own numbers, and what is known and not closed. **It was deployed with these files on 2026-12-08**: one app, one Machine, one volume, with the lock key and no other secret. The runbook's steps 1 to 5 are the commands that were run. What that deploy showed, what it changed here, and what is still not tried is at the end.

What is here:

- `Dockerfile`: one image. The one binary (`provost`), the HUD's built pages, git, node, and pinned versions of Codex and Claude Code. Everything runs as the unprivileged user `provost`, never as root. Its home is `/data`.
- `Dockerfile.dockerignore`: keeps what was built on this machine out of the image's build.
- `entrypoint.sh`: gives the volume to the user `provost`, runs the command as that user, and on Fly names the address you open from the app's name.
- `fly.toml`: one app, one Machine that never stops when idle (one shared CPU, 1 GB), one 10 GB volume at `/data`, the health check on `/health`, https forced, and a stop that is waited for (60 seconds).
- `provost.service`: for your own PC, not for a host. See "On your own PC" below.

No secret's value is in any of these files, and none belongs in the repository. Each is given to the host by name (step 3 below).

## The tools on a host

Provost uses whatever command-line tools are set up on the machine it runs on, as they are configured there. It keeps no set-up of its own for them. They are one part of the agent interface (the contract, the agent package Provost hands each agent, and the tools: Provost's commands and the machine's own); the human interface, the HUD and the contract, is the same on a host as on a PC. On your own PC that is everything you already have: Claude Code, git, the GitHub tool, your host's tool, each signed in as you left it, and there is nothing to give Provost.

A host starts with none of that, so there the tools are set up on the host. There are two ways, and both are the host's own, not Provost's:

- **Installed and signed in on the host.** The image installs git, Codex and Claude Code; a further tool a Product needs is one more line of the `Dockerfile`. A tool is signed in from the host's console as the user `provost` (the runbook's step 5 command, with the tool's own sign-in command in place of `provost setup`). That user's home is the folder `home` on the volume, so a sign-in made there outlasts a deploy.
- **Given as the host's secrets.** A key or a token set as a secret is a variable in the Machine's environment, and every run has that environment as it is. `ANTHROPIC_API_KEY` (or `CLAUDE_CODE_OAUTH_TOKEN`) is Claude Code's; `PROVOST_GIT_CREDENTIAL` is git's, handed to it by a helper for its one host; a host tool's own token variable works the same way, with nothing added to Provost.

Either way the agents then use the tools as on a PC, and are asked to give nothing the host already has. Nothing more is built for the cloud here: no wall between a run and the host, and no second user.

The home on the volume and a sign-in made from the console are written here and not yet tried on a host; the secrets' way is the one that was deployed.

## The first deploy: notes on the runbook's steps

The commands are in [RUNBOOK-CLOUD.md](../RUNBOOK-CLOUD.md), steps 1 to 5, and are not repeated here. They are run from the repository's top folder, at a commit (never a working copy with changes). The region is `iad` (with `ewr`, the cheapest listed; both are in the US East).

**The app's name is not written in this repository.** `deploy/fly.toml` keeps the stand-in `REPLACE-WITH-APP-NAME`, and every command names the app with `--app <app>`, which fly takes before the file's own line. A command that forgets `--app` fails on the stand-in and touches no app. `fly apps list` shows the name. What `deploy/fly.toml` does hold is the region (`primary_region = "iad"`) and the zone the days are counted in (`PROVOST_TZ = "America/New_York"`).

**1. The app.** Nothing is deployed and nothing costs yet. `fly launch` is not used: it was tried at the first deploy (`fly launch --no-deploy --copy-config --config deploy/fly.toml ...`) and it rewrote `deploy/fly.toml`. It renamed the volume the Machine mounts from `provost_home` to `data` (which does not exist), dropped the volume's size and every comment, and added a `[build]` section. The file was put back with `git checkout deploy/fly.toml`. The app `fly launch` made was otherwise the same as the one `fly apps create` makes: no Machine, no volume, no address, no Postgres, Redis or Tigris.

**2. The volume.** From here on it costs (see "What it costs").

**3. The secrets, each by name.** `--stage` keeps them until the deploy. Each value is read from standard input (`NAME=-`), so none is in a file or on a command line; `read -rs` waits for the value to be pasted and shows nothing.

| Secret | What it is | Needed |
| --- | --- | --- |
| `PROVOST_LOCK_KEY` | The key the secrets you give for a Product are locked with. Any long random value. Without it the kernel makes a key file on the volume, beside what it locks. | Always |
| `CODEX_API_KEY` | Codex key for unattended runs. For interactive terminals sign in as the service user. | For Codex unless signed in on the host |
| `ANTHROPIC_API_KEY` | The model key that pays for runs and the terminal on the host. Runs have the Machine's environment as it is, so the key is theirs; `PROVOST_PAID_BY = "api_key"` in `fly.toml` only says that a key pays. | For Claude Code runs, unless Claude Code is signed in on the host |
| `PROVOST_GIT_CREDENTIAL` | The cloud's way for git on the host to reach your private remotes, used only where it is set: `https://<user>:<token>@<host>`. For GitHub, `https://x-access-token:<token>@github.com`, with a fine-grained token limited to your Products' repositories, contents read and write. | For a private remote |

Only the lock key was given at the first deploy. A secret given after the first deploy reaches the Machine with `fly secrets deploy --app <app>`, which restarts it; that command was not needed at the first deploy and has not been run. Set the lock key once and leave it: a secret given under one key does not open under another.

A sign-in token in place of a key: give `CLAUDE_CODE_OAUTH_TOKEN` instead of `ANTHROPIC_API_KEY`, and set `PROVOST_PAID_BY = "sign_in_token"` in `fly.toml`.

**4. The deploy.** The image is built on Fly's builder (`--remote-only`: no Docker is needed on this machine, and no builder app is added to the account). The first build took about four minutes, the kernel being compiled there, and the image is 244 MB. `--ha=false` makes one Machine; a second could not share the volume. The first deploy also gives the app its address: one shared IPv4 and one IPv6, neither charged for.

**5. The setup link.** The link is made by the kernel's own user and shown only to the console that asked. It works once, for fifteen minutes. On the host the printed link began with `https://<app>.fly.dev/setup?code=`, as it should (Fly's console carries the app's name). If it ever does not, run it again as `-C "env PROVOST_ORIGIN=https://<app>.fly.dev /app/entrypoint.sh provost setup"`.

**What the host says with no model key and no git credential.** That is how it was first deployed, and it is a whole state, not a broken one: the sign-in and the HUD work, Products can be made from words, and nothing can run or reach a private remote.

- *No model key.* A run starts, the agent tool says at once that it is not logged in, and the run ends having spent nothing; no further run starts. One ask that holds the work says: "This machine has no key for the agent tool, so no run can work here ... Give the host one as a secret (deploy/README.md, step 3), then answer this or resume the work." After the secret is given (the runbook's step 6, then `fly secrets deploy --app <app>`, which restarts the Machine with it), answer that ask or press resume. "Open Claude Code here" opens the tool's own sign-in screen instead.
- *No git credential.* A new Product at a private remote, or a remote attached to a Product, is refused with: "That remote wants a login, and this machine holds none. On a host, give it the secret PROVOST_GIT_CREDENTIAL (deploy/README.md, "A private remote") ...", with git's own line under it. A remote written in ssh form says the same (the image has no ssh). Nothing is made.

**Before the first run there.** This Machine has 1 GB of memory in all, and whether that is enough for a run is not known until Claude Code has run there. 2 GB is `fly scale memory 2048 --app <app>`, about $6 a month more.

## What it costs

Fly's listed prices, read on 2026-12-08 at https://docs.fly.io/about/pricing (and again after the deploy, the same) for the regions `iad` and `ewr` (other regions cost more). The first three lines are what the deploy makes:

| What | Listed | A month |
| --- | --- | --- |
| The Machine, one shared CPU with 1 GB, always running | $6.70 a month | $6.70 |
| The volume, 10 GB | $0.15 a GB a month | $1.50 |
| The address (shared IPv4, IPv6) and its certificate | no charge | $0.00 |
| The volume's daily snapshots | first 10 GB free, then $0.08 a GB | $0.00 at first |
| Data sent out | $0.02 a GB | cents |
| Building the image | no charge today | $0.00 |
| **Together** | | **about $8.20** |

A month there is 30 days of the Machine running; it is billed by the second. The page also says a personal organization "can use the Free plan, with $5 of usage every month"; whether that applies to your account is on its billing page, and is not counted here.

With 2 GB of memory the Machine is about $12.70 and the whole about $14.20. One shared CPU with 256 MB is $2.19, which runs the kernel (about 60 MB) but no agent. There is no monthly fee beside usage. What the model key spends on runs is not Fly's and is not in this figure: it is on Provost's Cost page.

## Taking it all down

The runbook has the command (`fly apps destroy <app> --yes`) and what it removes. Before it, let each Product's last changes reach its remote: the record on the remote is what is kept, and the Product can be restored from it anywhere.

The same piece by piece, to see each go (the ids are in the first two commands' answers):

    fly machine list --app <app>
    fly volumes list --app <app>
    fly machine destroy <machine id> --app <app> --force
    fly volumes destroy <volume id> --app <app> --yes
    fly apps destroy <app> --yes

To stop paying for the Machine and keep the volume: `fly machine stop <machine id> --app <app>` (and `fly machine start` to bring it back). The volume still costs $1.50 a month, and the stopped Machine a few cents for its image.

Each names the app, and none touches another app on the account.

## A private remote

A Product's record lives on the Product's own remote, on the branch `provost`, so the kernel must reach that remote with git: to clone, to fetch, and to push that branch. Agents' runs fetch and push too, and where a pass is landed with a commit that was not pushed the kernel pushes the line's branch itself. A host has none of your logins until git is set up there. `PROVOST_GIT_CREDENTIAL` is the way these files do that; git signed in on the host by hand ("The tools on a host") is the other:

- It is read from the environment and nowhere else (the settings file refuses it). Git is handed it through a credential helper, set for that one host, on each git process the kernel starts and in each run's environment. It is not written to the volume, to a clone's settings, into a remote's address or into a fact.
- It answers for its own host only; git asked by any other host gets nothing.
- Remotes named in ssh form for that host (`git@<host>:owner/name.git`) are read as https, since the image has no ssh key.
- It is one login for every Product on the host, and every run there can read it. One for each Product, given in the box that makes the Product and locked with its other secrets, is what the architecture describes and is not built.

On your own PC nothing is set, nothing of the helper is in any run's environment, and git uses your logins as the machine has them.

## Taking a Product over there

Moving a Product is a restore from its remote; the runbook's step 7 has the steps. Once the Product is taken over, the old Provost's next push is refused and it stops writing that Product. Without "take it over" the Product is shown, read-only, and nothing is written.

Only the record travels with the remote. On the new Provost these are given again: the password; every agent's token (make new ones on the Tokens page); each Product's secrets; the settings of the place (`PROVOST_TZ`). Your cost figures, standards, caps, dates, documents and history are facts in the record and come with it.

When a Product is taken over, its change numbers and the numbers of its things leave a gap of 1,000 after the last ones on the remote. That is on purpose: whatever the old Provost wrote and never stored cannot then be mistaken for something the new one wrote.

## A deploy of Provost itself, afterwards

The runbook's step 4 command again. It replaces the one Machine and takes the HUD down for its length. The kernel is asked to stop and given 60 seconds: it ends its runs and terminals (each run is resumed by its session at the next start), lets calls in hand finish, and pushes what waits to each remote. No database is migrated: each Product's copy is built again from the facts at the start. Going back is the previous image (`fly releases --app <app>`, then `fly deploy --image <that image>` with the same `--app` and `--config`).

A newer Claude Code is one line of the `Dockerfile` (`CLAUDE_CODE_VERSION`) and a deploy.

## Known and not closed

- **Runs are the kernel's own user.** The architecture has runs on a host work as a second system user that cannot read the kernel's clone, its database or its secrets. In this image the kernel, the runs and the terminal are all the user `provost`: unprivileged, but one user, as on a PC. So on a host a run can read what the kernel can. A wall there is the owner's to decide; none is built.
- **The sign-in lock.** Five wrong passwords in a row lock the sign-in for fifteen minutes for everyone, the right password too. Anyone who can reach `/signin` can keep it locked; an open session keeps working meanwhile. Keep the app's address to yourself. The lock is the approved design as it stands ("Wrong tries are slowed, then locked out for a time", architecture section 10); counting wrong tries for each caller instead of for everyone is a change of that design and is not built. Two things stand meanwhile:
  - *You can always get in.* A new setup link (the runbook's step 5) sets a password and signs you in whether the sign-in is locked or not, and lifts the lock. Only someone who can run a command on the host can ask for one.
  - *You can see it.* Each try turned back is one line in the kernel's log, with the caller's address as Fly's proxy names it (`Fly-Client-IP`) and never a password or a code: `fly logs --app <app>` shows them. The lines begin `provost: sign-in:` (a wrong password; the wrong try that locked it; a try turned back untried while it is locked; a try before any password is set) and `provost: setup:` (a code that is not known, was used or has lapsed). A right sign-in writes no line.
- **A runner on another machine** (`provost runner`, the same binary and image) is given neither the key nor the git credential by these files, and no second app is written here.

## On your own PC

    (cd kernel && cargo build --release -p provost) && (cd hud && npm ci && npm run build)
    install -D kernel/target/release/provost ~/.local/bin/provost && mkdir -p ~/.local/share/provost/hud && cp -r hud/dist/. ~/.local/share/provost/hud/
    install -D -m 0644 deploy/provost.service ~/.config/systemd/user/provost.service
    systemctl --user daemon-reload && systemctl --user enable --now provost

After the one line that installs a prebuilt Provost (see the [README](../README.md)), only the last two lines are needed: the program is already at `~/.local/bin/provost` and carries the UI's pages inside itself, so no folder of pages is copied. An installed Provost kept by the service still looks for a newer release at each start and keeps it beside itself; `systemctl --user restart provost` is the start that takes it up. `PROVOST_UPDATE=off` in the service's environment stops the look.

It then serves http://127.0.0.1:8790 from the home `~/.local/share/provost`, is started again if it ends, and is started through your login shell, so every run has your environment as it is: `claude`, your git logins, and each tool as you set it up. Under Windows, the Linux side needs `systemd=true` under `[boot]` in `/etc/wsl.conf`, and the service runs while that Linux is running.

## Trying the image on this machine first

With Docker running, from the repository's top folder:

    docker build -f deploy/Dockerfile -t provost .
    docker run --rm --name provost-trial -p 8080:8080 -e PROVOST_ORIGIN=http://127.0.0.1:8080 -v provost_trial:/data provost
    docker exec provost-trial /app/entrypoint.sh provost setup          # in a second terminal: the link

Secrets are given the same way as on the host, by name: `-e PROVOST_LOCK_KEY -e ANTHROPIC_API_KEY -e PROVOST_GIT_CREDENTIAL -e PROVOST_PAID_BY=api_key` passes each from the shell's environment. `docker stop --time 60 provost-trial` is the clean stop.

## What the first deploy showed

Deployed on 2026-12-08 from this folder's files, by the runbook's steps 1 to 5, to a new app in the personal organization, region `iad`. Only `PROVOST_LOCK_KEY` was given: no model key, no sign-in token and no git credential. No password was set: the setup link was printed once to see its shape and left to lapse unused.

What exists on the host: one app; one Machine (`shared-cpu-1x`, 1 GB, always running); one volume `provost_home` (10 GB, encrypted, mounted at `/data`, with Fly's daily snapshots kept 5 days); one shared IPv4 and one IPv6 address; one secret; the image in Fly's registry (244 MB). Nothing else: no second Machine, no dedicated IPv4, no Postgres, no builder app.

What was wrong in these files, found by deploying:

1. `fly launch` rewrote `fly.toml` (the note on step 1 says how). The step now uses `fly apps create`, and the app's name is no longer written into the file.
2. The deploy command had no `--app` and no `--remote-only`. Both are there now.

The `Dockerfile`, the `.dockerignore` and the entrypoint were built and started as written, the first time: nothing in them was changed. (`useradd` warns that uid 10001 is high for a system user; it is harmless.)

What was wrong in Provost, found on the way and fixed in the kernel and the HUD, with tests:

3. A private remote with no credential was refused in git's words alone ("could not read Username for 'https://...': terminal prompts disabled"). It now says a login is missing and where it is given.
4. A run with no model key ended with an ask to "sign it in again", which a host cannot do. It now says the key is missing and names the secret.

Found by the check of the deploy and closed in the kernel, with tests, then deployed a third time:

5. A wrong sign-in, a lock and a wrong setup code left no line in the kernel's log. Each now writes one, with the caller's address and no secret ("Known and not closed" lists them). On the host, from outside: a sign-in try and an unknown setup code each showed in `fly logs` with the caller's address; a `Fly-Client-IP` header forged by the caller was replaced by Fly's proxy; neither the password tried nor the code was in the log. The lines for a wrong password and for the lock need a password to exist, so they are held by the tests and were not seen on the host.

The sign-in lock itself is as it was (under "Known and not closed", with the way in through it).

Proved on the host, from outside, with curl and in Chrome:

- `/health` answers 200; `http://` is turned to `https://` (301); the sign-in and setup pages draw, with their style and script, and Chrome's console shows one line only: its own request for `/favicon.ico`, which is 404 (the public list has no such address, and it grows only by a decision).
- A sign-in or setup form sent with another site's Origin is turned back ("That did not come from this page"); the same form sent from the page itself in Chrome is taken as the page's own.
- With no cookie: `/`, a Product's page, `/tokens` and `/machines` go to the sign-in (303); `/api/place`, `/api/commands`, `/mcp`, `/stream`, the terminal's socket, `/signout` and the runner's two calls answer 401; anything else is 404. What does answer without a cookie is the public list and no more: `/health`, the sign-in and setup pages with their two files, the window's door (`/window`, `/window/session`, `/dev/provost.js`) and the HUD's built files under `/assets/`.
- The kernel runs as the user `provost` (uid 10001, no capabilities), never root; `/data` is the volume and is that user's; the home it made holds no key file (the lock key came from the secret). The kernel uses about 15 MB; the Machine has 988 MB in all and about 795 MB free.
- The stop is clean: asked to stop, the kernel said "stopped" within a second (60 are allowed), and a restart of the Machine took 5 seconds and came back healthy with its home intact.
- The real Claude Code is in the image (2.1.339) and starts as the user `provost`; with no key it says "Not logged in" and spends nothing, which the kernel reads as described under step 5.
- `provost setup` from Fly's console printed a link beginning with the app's own https address.

Proved on this machine, not on the host (the same kernel and pages, run with the image's settings, an empty home, no key and no git login, and the stand-in agent): the signed-in HUD's pages draw with no error in Chrome's console, and the two cases under step 5 read as written there.

Not tried, because it needs the owner's password or keys:

- The HUD signed in through Fly's proxy: the secure cookie, the live stream and the terminal's connection.
- The real Claude Code with a key: an unattended run, what the tool asks at its first start in the terminal there, and whether 1 GB is enough for a run ("Before the first run there").
- A real token through the credential helper against the real host of a private remote.
- Taking it down (the commands above), and a deploy with a run in flight.

## What was tried before the deploy

On this machine, 2026-12-08, with the stand-in agent and made-up secrets, before any image was built. The same binary, pages, entrypoint and settings were run in a sandbox laid out as the image is: an unprivileged user, an empty home with no logins, a scratch folder as the volume at `/data`, the image's environment, and the secrets given in the environment as a host gives them.

- The kernel answered `/health`; `provost setup` from a second console printed the link; the password was set through the link and the sign-in made in Chrome.
- A made-up Product was brought in from a private remote over http, which refuses every call without a login, by its address alone. Its study and formalizing ran; a worker's run committed and pushed to that remote's main; the record was pushed to its `provost` branch. Runs' rows say an API key paid, and the stand-in reported the key in its environment.
- Neither the git credential nor the model key was anywhere on the volume, and with `PROVOST_LOCK_KEY` given no key file was made.
- Stopped with the stop signal ("stopped", well inside the wait) and started again on the same volume: the Product, its runs and the sign-in were there, a secret given before the stop still opened, and the terminal opened in Chrome.
- Started on an empty volume: the Product was restored from the private remote and taken over.
- The unit's way of starting was run as a passing systemd user service: it found `claude` on its path, came back after being killed, and stopped cleanly.

`docker build` and `docker run` on this machine (the section above) are still not tried: there is no Docker here. The image was built by Fly's builder instead.
