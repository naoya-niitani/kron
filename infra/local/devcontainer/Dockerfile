FROM ubuntu:26.04

# 環境変数の設定 (非対話モード、パスの設定)
ENV DEBIAN_FRONTEND=noninteractive
ENV PATH="/home/kron/.cargo/bin:/usr/local/node/bin:${PATH}"
ENV RUSTC_WRAPPER=sccache

# ビルド引数
ARG APP_DIR=/workspace

# 1. 必要なツールのインストール
RUN apt-get update && apt-get install -y --no-install-recommends \
    curl \
    git \
    build-essential \
    ca-certificates \
    sudo \
    && apt-get clean && rm -rf /var/lib/apt/lists/*

# 2. 既存の ubuntu ユーザー(UID 1000) を kron にリネームし、ホームディレクトリを /home/kron に変更
# さらに sudo 権限を付与
RUN groupmod -n kron ubuntu && \
    usermod -l kron -m -d /home/kron ubuntu && \
    echo "kron ALL=(ALL) NOPASSWD:ALL" >> /etc/sudoers

# 3. Node.js (v24.15.0) のインストール (グローバル)
RUN curl -fsSL https://nodejs.org/dist/v24.15.0/node-v24.15.0-linux-x64.tar.xz | tar -xJ -C /usr/local \
    && mv /usr/local/node-v24.15.0-linux-x64 /usr/local/node \
    && corepack enable pnpm

ENV COREPACK_ENABLE_DOWNLOAD_PROMPT=0

# --- ここから kron ユーザーでの作業 ---
USER kron
WORKDIR ${APP_DIR}

# 4. Rust (1.95.0) と wasm-pack のインストール
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.95.0 \
    && curl https://rustwasm.github.io/wasm-pack/installer/init.sh -sSf | sh

# 5. sccache のインストール (ビルド高速化)
RUN curl -L https://github.com/mozilla/sccache/releases/download/v0.8.2/sccache-v0.8.2-x86_64-unknown-linux-musl.tar.gz | tar xz -C /tmp \
    && mv /tmp/sccache-v0.8.2-x86_64-unknown-linux-musl/sccache /home/kron/.cargo/bin/ \
    && rm -rf /tmp/sccache-*
