#!/usr/bin/env bash
set -euo pipefail

rustc --version
cargo --version
rustup target list --installed

if command -v node >/dev/null 2>&1; then
  node --version
fi

if command -v pnpm >/dev/null 2>&1; then
  pnpm --version
fi

canvas_dir="/workspace/ui/canvas"
if [ -f "${canvas_dir}/package.json" ] && command -v pnpm >/dev/null 2>&1; then
  if [ -f "${canvas_dir}/pnpm-lock.yaml" ]; then
    pnpm --dir "${canvas_dir}" install --frozen-lockfile || {
      echo "post-create: pnpm install --frozen-lockfile failed; run manually when online" >&2
    }
  else
    echo "post-create: pnpm-lock.yaml not found; run 'pnpm --dir ui/canvas install' to generate it" >&2
  fi
fi
