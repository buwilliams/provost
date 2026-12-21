#!/bin/sh
set -eu
if [ -n "${PROVOST_BIN:-}" ]; then
    exec "$PROVOST_BIN"
fi
launcher="$HERDR_PLUGIN_ROOT/../../provost"
if [ -x "$launcher" ]; then
    exec "$launcher"
fi
exec provost
