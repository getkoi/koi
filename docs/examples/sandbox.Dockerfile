# Sample / reference for `.mugen/Dockerfile.sandbox` (ADR-0028).
# `mugen init` (sandbox enabled) scaffolds an agent-aware copy into the project home.
# Bake your coding agent + gate tools into THIS image — mugen does not ship kits or
# a published image catalog.
#
#   docker build -f .mugen/Dockerfile.sandbox -t mugen-<repo>-sandbox .
#   # set image: in .mugen/sandbox.yml to that tag
# After rebuilding, recreate the named sandbox (sbx rm / container rm).
#
# Docker Sandboxes (`backend: docker`): prefer a sandbox template base so
# `sbx create --template … shell` works:
#   https://docs.docker.com/ai/sandboxes/customize/templates/
# Apple Container (`backend: apple`): any OCI image works; node:22-bookworm + agent
# install is a common starting point.

# --- docker backend example ---
# FROM docker/sandbox-templates:shell-docker
#
# --- apple backend example ---
FROM node:22-bookworm

USER root
RUN apt-get update -qq \
 && apt-get install -y -qq curl ca-certificates git \
 && rm -rf /var/lib/apt/lists/*

# Pick ONE agent (init scaffolds the matching block for your config.yml agent):
#
# OpenCode:
RUN npm install -g opencode-ai@latest && command -v opencode
#
# Claude (Node/npx for ACP adapter):
# RUN command -v node && command -v npm && command -v npx
# Optional: RUN npm install -g @anthropic-ai/claude-code
#
# Cursor: bake `cursor-agent` onto PATH (no reliable headless Linux install).

WORKDIR /workspace
