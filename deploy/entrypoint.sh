#!/bin/sh
# Runs a command as the user "provost", never as root: `provost serve` when
# the image starts, `provost setup` from the host's console.
# A host mounts the volume as root's; it is given to "provost" first.
set -eu
# A command run from the host's console may come without the image's settings:
# the same home, pages and port are named here, so `provost setup` writes its
# code into the home the running kernel reads.
export PROVOST_HOME="${PROVOST_HOME:-/data}" PROVOST_HUD="${PROVOST_HUD:-/app/hud}" PROVOST_PORT="${PROVOST_PORT:-8080}"
# The address you open. On Fly it is the app's own unless you set another
# (a domain of yours): Fly names the app in every Machine's environment.
if [ -z "${PROVOST_ORIGIN:-}" ] && [ -n "${FLY_APP_NAME:-}" ]; then
  export PROVOST_ORIGIN="https://${FLY_APP_NAME}.fly.dev"
fi
if [ "$(id -u)" = "0" ]; then
  # The user's own home is a folder on the volume: Provost uses the tools as
  # they are set up on the host, and a tool signed in there by hand (Claude
  # Code, git, the host's own tool) keeps its sign-in in that home, so it
  # must outlast a deploy.
  mkdir -p "${PROVOST_HOME}/home"
  chown provost:provost "${PROVOST_HOME}" "${PROVOST_HOME}/home"
  exec setpriv --reuid=provost --regid=provost --init-groups env HOME="${PROVOST_HOME}/home" "$@"
fi
exec "$@"
