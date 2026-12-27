FROM debian:trixie-slim

ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH="/usr/local/cargo/bin:${PATH}"

RUN apt update && apt install -y --no-install-recommends \
    ca-certificates \
    curl \
    gnupg \
    git \
    procps \
    build-essential \
    pkg-config \
    libssl-dev \
    musl-tools \
    && rm -rf /var/lib/apt/lists/*

COPY rust-toolchain.toml /tmp/rust-toolchain.toml

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --no-modify-path --default-toolchain none \
    && CHANNEL="$(grep -E '^channel\s*=' /tmp/rust-toolchain.toml | sed -E 's/.*=\s*"([^"]+)".*/\1/')" \
    && rustup toolchain install "${CHANNEL}" \
    --profile minimal \
    --component rustfmt,clippy,rust-src \
    && rustup target add x86_64-unknown-linux-musl \
    && rustup default "${CHANNEL}" \
    && rm -f /tmp/rust-toolchain.toml \
    && chmod -R a+rX /usr/local/rustup /usr/local/cargo

RUN curl -fsSL https://deb.nodesource.com/setup_22.x | bash - \
    && apt update && apt install -y --no-install-recommends nodejs \
    && corepack enable \
    && corepack prepare pnpm@latest --activate \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /workspace
