FROM debian:bookworm-slim

ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH="/usr/local/cargo/bin:${PATH}"

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    git \
    procps \
    build-essential \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# rust-toolchain.toml に合わせた最小ツールチェーンを導入
COPY rust-toolchain.toml /tmp/rust-toolchain.toml

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --no-modify-path --default-toolchain none \
    && CHANNEL="$(grep -E '^channel\s*=' /tmp/rust-toolchain.toml | sed -E 's/.*=\s*"([^"]+)".*/\1/')" \
    && rustup toolchain install "${CHANNEL}" \
    --profile minimal \
    --component rustfmt,clippy,rust-src \
    && rustup default "${CHANNEL}" \
    && rm -f /tmp/rust-toolchain.toml \
    && chmod -R a+rX /usr/local/rustup /usr/local/cargo

WORKDIR /workspace
