# Provost as one image: the one binary and the HUD's built pages.
# Built from the repository's top folder:
#   docker build -f deploy/Dockerfile -t provost .
# Nothing here deploys anything; RUNBOOK-CLOUD.md says how.

# The kernel: the one binary.
FROM rust:1-bookworm AS kernel
WORKDIR /src/kernel
COPY kernel/ ./
RUN cargo build --release --locked -p provost

# The HUD: static pages.
FROM node:26-bookworm-slim AS hud
WORKDIR /src/hud
COPY hud/package.json hud/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY hud/ ./
RUN npm run build

# Provost uses whatever tools are set up on the machine it runs on. On a
# host that is this image and the host's own set-up: the tools are installed
# here, and each is signed in on the host (in the home of the user "provost",
# which the entrypoint keeps on the volume) or given its key as one of the
# host's secrets. Provost sets up nothing of its own for them. A tool a
# Product needs that is not here is one more line of this file.
#
# What runs: the binary, the pages, git (the record is pushed to each
# Product's own remote), the certificates git and the host need, and the
# agent tools: pinned versions of Codex and Claude Code. Claude never updates
# itself (it is installed as root's, and its own updating is switched off).
# Node comes with the base image: the tool needs it, and so do agents.
# A newer version of the tool is a change of this one line and a deploy.
# npm runs no package's install step unless it is named: the tool's own is
# (it puts the program in place), and the build fails here if the tool does not start.
FROM node:26-bookworm-slim
ARG CODEX_VERSION=0.177.1
ARG CLAUDE_CODE_VERSION=2.1.339
RUN apt-get update \
 && apt-get install -y --no-install-recommends git ca-certificates curl \
 && rm -rf /var/lib/apt/lists/* \
 && npm install --global --no-audit --no-fund --allow-scripts=@anthropic-ai/claude-code "@anthropic-ai/claude-code@${CLAUDE_CODE_VERSION}" "@openai/codex@${CODEX_VERSION}" \
 && npm cache clean --force \
 && codex --version \
 && claude --version \
 && useradd --system --uid 10001 --create-home --home-dir /home/provost --shell /usr/sbin/nologin provost \
 && mkdir -p /data /app \
 && chown provost:provost /data
COPY --from=kernel /src/kernel/target/release/provost /usr/local/bin/provost
COPY --from=hud /src/hud/dist /app/hud
COPY deploy/entrypoint.sh /app/entrypoint.sh
RUN chmod 0755 /app/entrypoint.sh

# How the process runs: the port and the paths, and nothing of a Product.
# PROVOST_ORIGIN (the address you open) is the host's to set: on Fly the
# entrypoint reads it from the app's name. No secret is set here or in
# fly.toml: the host gives each one in the environment (deploy/README.md).
ENV PROVOST_HOME=/data \
    PROVOST_HUD=/app/hud \
    PROVOST_LISTEN=0.0.0.0 \
    PROVOST_PORT=8080 \
    DISABLE_AUTOUPDATER=1 \
    DISABLE_UPDATES=1
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
  CMD curl --fail --silent --output /dev/null "http://127.0.0.1:${PROVOST_PORT}/health" || exit 1

# The entrypoint gives the volume to the user "provost" and runs as that
# user: a host mounts a volume as root's, and the kernel never runs as root.
# Agents' runs and the terminal are that same unprivileged user's, with that
# user's environment as it is.
ENTRYPOINT ["/app/entrypoint.sh"]
CMD ["provost", "serve"]
