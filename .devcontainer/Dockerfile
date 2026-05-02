FROM node:24.15.0-bookworm

RUN apt-get update && export DEBIAN_FRONTEND=noninteractive \
    && apt-get -y install --no-install-recommends git curl sudo \
    && apt-get clean -y && rm -rf /var/lib/apt/lists/*

RUN corepack enable pnpm
ENV COREPACK_ENABLE_DOWNLOAD_PROMPT=0

# 一般ユーザー（node）に切り替え
USER node
ENV PATH="/home/node/.cargo/bin:${PATH}"

# 1. まずRust本体をインストール
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.95.0

# 2. Rustインストール後に wasm-pack と sccache を爆速インストール
RUN curl https://rustwasm.github.io/wasm-pack/installer/init.sh -sSf | sh \
    && curl -L https://github.com/mozilla/sccache/releases/download/v0.8.2/sccache-v0.8.2-x86_64-unknown-linux-musl.tar.gz | tar xz -C /tmp \
    && mv /tmp/sccache-v0.8.2-x86_64-unknown-linux-musl/sccache /home/node/.cargo/bin/ \
    && rm -rf /tmp/sccache-*

ENV RUSTC_WRAPPER=sccache

WORKDIR /kron
