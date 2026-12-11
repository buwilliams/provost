# Runbook: set Provost up on a host in the cloud

**To the coding agent that was handed this file.** A person wants Provost on a machine that stays up when theirs is off. Do the steps in order. Each ends with what you should see; go on only when you see it. Do the work yourself, and ask the person only the questions written here, each at the step that needs it.

Provost uses whatever tools are set up on the machine it runs on. They are part of the agent interface: Provost hands each agent an agent package, and the agent answers with Provost's commands and the machine's own tools. On the person's own machine they are already there ([RUNBOOK.md](RUNBOOK.md)). A host starts with none, so this runbook does two things: it puts Provost on a host, and it sets the same tools up there, signed in: Codex or Claude Code, git with the GitHub tool, and the host's own tool. Provost keeps no set-up of its own for them.

**Fly.io is the preferred host, and the one worked here.** On another host the shape is the same: a Linux machine with a disk that is kept, the image `deploy/Dockerfile` builds, an https address in front of it, and the tools signed in.

**What of this has been run.** Steps 1 to 5 are, word for word, the commands a real deploy was made with on 2026-12-08, and step 4's deploy was run again onto the same app; [deploy/README.md](deploy/README.md) has the account of it and the notes on each step, by the same numbers. That deploy was given the lock key and nothing else. So the rest has not been run on a host: the tools' secrets and `fly secrets deploy` (steps 3 and 6), a real agent at work there, a Product made or taken over there (step 7), and taking it down. Each such step says so. Where one does not show what it should, read what it printed and deploy/README.md, and tell the person plainly what happened.

## Before you start

Work in a clone of the repository, from its top folder:

    git clone https://github.com/buwilliams/provost.git provost
    cd provost

Then:

    fly auth whoami
    openssl version

You should see the person's email and a version. If `fly` is missing, install it (https://fly.io/docs/flyctl/install/). If it is not signed in, that is the person's to do. Ask: **"Please run `fly auth login` in a terminal and sign in to Fly.io, then tell me when it is done. The account needs a payment card."**

Then ask the one question about money, and wait for a yes:

**"Provost on Fly.io costs about $8.20 a month at Fly's listed prices: one small Machine that is always on, and a 10 GB volume. It is charged to your Fly account from the next step until it is taken down. What the agents spend is on top and is not Fly's. Shall I go ahead?"**

Choose the app's name. It becomes the public address `https://<app>.fly.dev`, so it should say nothing of the person or their Products:

    echo provost-$(openssl rand -hex 3)

Put what it prints in place of `<app>` in every command below. A command that forgets `--app` fails and touches nothing, which matters on an account that holds other apps.

The region is `iad` (US East, among the cheapest) and the pages count days in `America/New_York`. For another region or zone, change `primary_region` and `PROVOST_TZ` in `deploy/fly.toml`, commit that, and use the same region in step 2.

## 1. Make the app

    fly apps create <app> --org personal

You should see `New app created: <app>`. Do not use `fly launch`: it rewrites `deploy/fly.toml`.

## 2. Make the volume

It costs from here.

    fly volumes create provost_home --app <app> --region iad --size 10 --yes

You should see the volume's details, with `Name: provost_home` and `Encrypted: true`.

## 3. Give the lock key

The key Provost locks a Product's secrets with. It is made here and sent straight to Fly: it is shown nowhere and kept in no file. Set it once and leave it.

    openssl rand -base64 32 | fly secrets set --stage --app <app> PROVOST_LOCK_KEY=-

You should see "Secrets have been staged, but not set on VMs."

If the person already has the tools' keys to hand, do step 6's secrets now, before the deploy: the Machine then starts with them.

## 4. Deploy

    fly deploy . --app <app> --config deploy/fly.toml --dockerfile deploy/Dockerfile --ignorefile deploy/Dockerfile.dockerignore --ha=false --remote-only

The image is built on Fly's builder, so this machine needs neither Rust, Node nor Docker. The first build takes about four minutes. You should see, at the end, `Visit your newly deployed app at https://<app>.fly.dev/`. Then:

    fly status --app <app>
    curl -s -o /dev/null -w '%{http_code}\n' https://<app>.fly.dev/health

You should see one Machine, `started`, with `1 total, 1 passing` under checks, and `200`.

## 5. The setup link

    fly ssh console --app <app> -C "/app/entrypoint.sh provost setup"

You should see a link beginning `https://<app>.fly.dev/setup?code=` and, under it, "Open it within fifteen minutes to set the password. It works once." The same command makes a new link at any time, and when a password is lost. Step 7 says who opens it.

## 6. The tools on the host

A tool is on the host when it is in the image, and signed in when its key is one of the host's secrets: a secret is a variable in the Machine's environment, and every run has that environment as it is.

| Tool | In the image | Signed in by the secret |
| --- | --- | --- |
| Codex | yes | Set `PROVOST_AGENT = "codex"` in the host environment to make it the default. Give `CODEX_API_KEY` as a host secret for unattended runs or sign in as the service user. |
| Claude Code | yes | `ANTHROPIC_API_KEY`, the model key that pays for the runs. Or `CLAUDE_CODE_OAUTH_TOKEN`, a sign-in token, with `PROVOST_PAID_BY = "sign_in_token"` set in `deploy/fly.toml`. |
| git | yes | `PROVOST_GIT_CREDENTIAL`, for private repositories: `https://<user>:<token>@<host>`. For GitHub, `https://x-access-token:<token>@github.com`, with a fine-grained token limited to the Products' repositories, contents read and write. |
| The GitHub tool | no | `GH_TOKEN`, which is the tool's own variable. |
| The host's own tool (for Fly.io, `fly`) | no | The tool's own token variable. For `fly` it is `FLY_API_TOKEN`. |

Give only what the person's Products need. Each coding agent needs its own credentials. Without credentials the sign-in and every page work and no agent can: a run ends at once having spent nothing, and one ask says "This machine has no key for the agent tool".

**A tool that is not in the image** is one more line of `deploy/Dockerfile`, in its last stage: add the tool's own documented install for Debian there, commit, and it is on the host at the next deploy (step 4's command).

**Each secret is the person's to give, in their own terminal,** so that its value passes through no one else. Ask once for each: **"Please run this line in a terminal in the clone and paste your <what it is> when it waits. Nothing is shown as you paste."**

    read -rs V && printf %s "$V" | fly secrets set --stage --app <app> ANTHROPIC_API_KEY=- ; unset V
    read -rs V && printf %s "$V" | fly secrets set --stage --app <app> PROVOST_GIT_CREDENTIAL=- ; unset V

The line for any other secret is the same with its own name. Given after the first deploy, they reach the Machine with:

    fly secrets deploy --app <app>

which restarts it. Check `/health` again as in step 4.

Not run on a host: these lines are step 3's own line with another name; `fly secrets deploy`, the two tools that are not in the image, and a tool signed in from the host's console and kept in the home on the volume (deploy/README.md, "The tools on a host") have not been tried there. This Machine has 1 GB of memory, and whether that is enough for a run is not known until Claude Code has run there. If runs die for want of memory, 2 GB is `fly scale memory 2048 --app <app>` and about $6 a month more: that is the person's to say yes to.

## 7. A Product on the host

On a host a Product's place is always an https git address (`https://github.com/<owner>/<repo>.git`). The host has none of the person's folders, and no ssh.

**One Provost holds a Product at a time.** A Product that another Provost holds, the one on the person's machine among them, is moved by restoring it from its git remote:

1. On the Provost that holds it now, let its last changes reach the remote. The Product's page says "Record stored on the remote up to change N".
2. On the host, make the Product from that remote and take it over. The record is cloned, everything is built again from it, and the host's Provost becomes its holder. The old Provost's next push is refused and it stops writing that Product.

The plan, the figures, the budgets, the dates, the documents and the history travel with the record. The password, each Product's secrets and the tokens made for agents do not: they are given again on the host.

To do it, sign in and make the Product as "With no terminal to sit at" in [RUNBOOK.md](RUNBOOK.md) does, with `O=https://<app>.fly.dev`, with this runbook's step 5 wherever that one runs `provost setup`, and with one of:

    --data '{"kind":"product","remote":"<its https address>","take_over":true}'
    --data '{"kind":"product","bring_in":true,"remote":"<its https address>","words":"<what they said about it>"}'
    --data '{"kind":"product","words":"<their words>"}'

The first restores a Product another Provost holds. The second brings in a repository Provost has not held. The third starts a new one from words. As in RUNBOOK.md, ask the person which it is and whether they want a dollar limit; agents start work as soon as it is made.

This has not been run through Fly's address. If the sign-in from here does not answer `303`, give the person step 5's link instead and tell them: open it in Chrome, choose a password, then press **+ New Product**, give the remote's https address, and **take it over**.

## 8. Hand it to the person

Make a fresh link with step 5's command and remove your `provost.jar`. Tell the person, in a few lines:

- **Open this link in Google Chrome within fifteen minutes** and choose a password of ten characters or more. Keep the address to yourself: five wrong passwords lock the sign-in for fifteen minutes, for everyone, and a new link gets through the lock.
- **The address** is `https://<app>.fly.dev`, and the app's name.
- **In a terminal instead:** on a machine that has the `provost` program, `PROVOST_URL=https://<app>.fly.dev provost tui` is the same HUD in a terminal (the HUD is the UI in a browser and the TUI in a terminal), and asks for the password once. It is the same numbered menus at every size from 40 columns by 10 lines: a digit opens an item, Esc or `0` goes back one level, Tab types to Provost, `q` leaves the TUI and stops nothing on the host. `./provost`, the one command that starts and stops Provost with the TUI, is for a person's own machine and is not used for a host. To keep the TUI running in tmux and reach it from a phone, see "In a terminal, and from a phone" in [RUNBOOK.md](RUNBOOK.md); the phone then reaches the machine the TUI runs on, not the host. This has not been run against a hosted Provost.
- **What it costs:** about $8.20 a month to Fly (about $14.20 with 2 GB), and what the agents spend on top, which Provost's Cost page shows. What stops the agents is theirs to set: a limit under **Menu**, **Leaving**, or a Release's budget or due date.
- **Which tools are signed in on the host,** and which were left out.
- **How to stop paying:** the next part.
- Anything that did not show what it should, and what of it had not been run before.

## What it costs, updating it, and taking it down

About $8.20 a month at Fly's listed prices for `iad`, read on 2026-12-08: $6.70 for the Machine (one shared CPU, 1 GB, always running) and $1.50 for the 10 GB volume; the address and its certificate are not charged for. With 2 GB it is about $14.20. It is billed by the second. "What it costs" in deploy/README.md has Fly's figures line by line.

**A newer Provost:** `git pull`, then step 4's deploy command again. The pages are down only at the end, while the one Machine is replaced; Products and the password are kept. This was run on 2026-12-08.

**Taking it all down,** after each Product's last changes have reached its remote (its page says "Record stored on the remote up to change N"):

    fly apps destroy <app> --yes
    fly apps list

You should no longer see the app in the list. That removes the Machine, the volume with everything on it, the secrets and the address, and the charges stop. A Product is restored from its remote anywhere, as in step 7. These two commands have not been run on the deploy this was proven on.
