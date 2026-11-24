# syntax=docker/dockerfile:1
FROM mcr.microsoft.com/devcontainers/base:1-ubuntu-24.04

ENV DEBIAN_FRONTEND=noninteractive

# Build essentials (needed by Rust + Python native extensions)
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential \
    pkg-config \
    libssl-dev \
    cmake \
    ca-certificates \
    curl \
    ddgr \
    msmtp \
    msmtp-mta \
    gcc-aarch64-linux-gnu \
    libc6-dev-arm64-cross \
    && rm -rf /var/lib/apt/lists/*

# Copy uv binary from the official Astral distroless image (fast, no extra cruft)
COPY --from=ghcr.io/astral-sh/uv:latest /uv /uvx /bin/

# Node.js (NodeSource LTS) + pi coding agent, installed natively in the image
# (reproducible; no host mounts for the binary)
RUN curl -fsSL https://deb.nodesource.com/setup_22.x | bash - \
    && apt-get install -y --no-install-recommends nodejs \
    && rm -rf /var/lib/apt/lists/* \
    && npm install -g @earendil-works/pi-coding-agent

# pi agent config dir — devcontainer.json mounts the lab-specific OpenRouter
# auth.json here (parent dir must exist and be writable by vscode so pi can
# also store models-store.json and sessions alongside it)
RUN mkdir -p /home/vscode/.pi/agent && chown -R vscode:vscode /home/vscode/.pi

# Claude Code, installed natively in the image like pi.
#   - /home/vscode/.claude is the target of a named volume (devcontainer.json),
#     with CLAUDE_CONFIG_DIR pointing at it so sessions, settings and
#     .claude.json all survive a rebuild. Pre-created here so the volume is
#     initialised owned by vscode rather than root.
#   - Auth: the lab-bot OAuth token is bind-mounted read-only at
#     ~/.claude-oauth-token and exported at shell start (never baked in).
RUN npm install -g @anthropic-ai/claude-code \
    && mkdir -p /home/vscode/.claude \
    && chown -R vscode:vscode /home/vscode/.claude \
    && echo '[ -r ~/.claude-oauth-token ] && export CLAUDE_CODE_OAUTH_TOKEN="$(cat ~/.claude-oauth-token)"' \
       >> /home/vscode/.bashrc

# Create workspace mountpoint
RUN mkdir -p /workspace && chown vscode:vscode /workspace

# Rust toolchains, installed as vscode into the same CARGO_HOME/RUSTUP_HOME that
# devcontainer.json's remoteEnv points at:
#   - stable (native x86_64-unknown-linux-gnu)
#   - cross target aarch64-unknown-linux-gnu (64-bit Raspberry Pi; linker comes
#     from the gcc-aarch64-linux-gnu package above)
USER vscode
ENV RUSTUP_HOME=/home/vscode/.rustup \
    CARGO_HOME=/home/vscode/.cargo
RUN curl https://sh.rustup.rs -sSf | sh -s -- -y --default-toolchain stable --profile default \
    && "$CARGO_HOME/bin/rustup" target add aarch64-unknown-linux-gnu
ENV PATH=/home/vscode/.cargo/bin:$PATH

# Environment for uv
ENV UV_LINK_MODE=copy \
    UV_COMPILE_BYTECODE=1 \
    UV_PYTHON_DOWNLOADS=automatic

# Keep the container alive for headless/tmux usage (overrideCommand: true is default)
CMD ["sleep", "infinity"]

