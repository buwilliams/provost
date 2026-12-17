#!/bin/bash
# Deploy the website (promo/site) to the Fly app "provost": https://provost.fly.dev
#
#   deploy/site/deploy.sh
#
# It copies promo/site, and only that folder, into a new scratch folder under
# /tmp and builds the image from the copy on Fly's builder. promo/ is read,
# never written. Nothing else of the repository is sent to the build.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
site="$here/../../promo/site"
[ -f "$site/index.html" ] || { echo "no website at $site" >&2; exit 1; }

ctx="$(mktemp -d /tmp/provost-site-build.XXXXXX)"
# -p keeps each file's date, so a file that did not change keeps its ETag.
cp -Rp "$site/." "$ctx/"

# Only plain files with the endings a website has; no hidden file, no link.
odd="$(find "$ctx" -mindepth 1 \( -name '.*' -o -type l -o \( -type f ! -name '*.html' ! -name '*.css' ! -name '*.js' ! -name '*.svg' ! -name '*.jpg' ! -name '*.webp' ! -name '*.mp4' ! -name '*.vtt' \) \))"
if [ -n "$odd" ]; then
  echo "not deployed: these are not the kind of file the website serves:" >&2
  echo "$odd" >&2
  exit 1
fi

echo "the build's context, $ctx:"
(cd "$ctx" && find . -type f | sort)

fly deploy "$ctx" --app provost --config "$here/fly.toml" --dockerfile "$here/Dockerfile" \
  --remote-only --ha=false --yes

rm -rf "$ctx"
