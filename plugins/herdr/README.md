# Provost in Herdr

Provost runs independently with `./provost`. This optional plugin adds **Open Provost** to Herdr. It opens the same terminal HUD over the active pane. Leaving the HUD restores the previous pane.

From the Provost checkout with Herdr 0.9.5 or later, link the plugin once.

```sh
herdr plugin link "$PWD/plugins/herdr" --enabled
```

In a Herdr workspace, invoke **Open Provost** or run the following command.

```sh
herdr plugin action invoke open --plugin provost
```

To open a dedicated tab instead, run `herdr plugin pane open --plugin provost --entrypoint hud --placement tab`.

Linking the plugin starts no work. Opening it runs the checkout’s launcher and can resume paid work in the configured Provost home. The launcher inherits the Herdr server environment. Set `PROVOST_BIN` there to use a different executable. If the checkout launcher is absent, the plugin looks for `provost` on PATH.

Use [the standalone controls](../../RUNBOOK.md#in-a-terminal-and-from-a-phone) inside the pane. Press **q** from the HUD to leave. To remove the link, run `herdr plugin unlink provost`.
