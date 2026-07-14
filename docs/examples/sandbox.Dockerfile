# Sample sandbox image for mugen/yokai (ADR-0027).
# Bake your coding agent + gate tools into THIS image — mugen does not ship kits.
# Extend a Docker Sandboxes template so `sbx create --template … shell` works:
#   https://docs.docker.com/ai/sandboxes/customize/templates/
#
# Build & push, then point .mugen/sandbox.yml at the tag:
#   enabled: true
#   backend: docker   # or apple
#   image: docker.io/my-org/mugen-sandbox:v1

FROM docker/sandbox-templates:shell-docker

USER root
# Example: Node for Claude ACP / many CLIs. Add rustup, go, etc. as your gate needs.
RUN apt-get update -qq \
 && apt-get install -y -qq curl ca-certificates git \
 && rm -rf /var/lib/apt/lists/*

# Install your agent here (examples — pick one and pin versions):
#   RUN npm install -g @anthropic-ai/claude-code
#   RUN npm install -g opencode-ai@latest
# Cursor: install cursor-agent into the image or via .mugen/sandbox-setup.sh

USER agent
WORKDIR /home/agent
