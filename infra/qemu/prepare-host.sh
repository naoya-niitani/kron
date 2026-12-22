#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
source "${SCRIPT_DIR}/lib/common.sh"
ensure_qemu_dirs

echo "[1/2] Checking QEMU and /dev/kvm..."
if ! command -v qemu-system-x86_64 >/dev/null 2>&1; then
  sudo apt update
  sudo apt install -y qemu-system-x86
fi

if [[ -e /dev/kvm ]]; then
  if ! id -nG "$USER" | grep -qw kvm; then
    sudo usermod -aG kvm "$USER"
    echo "NOTE: Added $USER to 'kvm' group. Run 'newgrp kvm' or re-open shell for KVM."
  fi
  test -r /dev/kvm -a -w /dev/kvm && echo "/dev/kvm: writable OK" || echo "/dev/kvm: check group/permissions"
else
  echo "NOTE: /dev/kvm not present; QEMU will use tcg."
fi

echo "[2/2] Installing build and initramfs tools..."
sudo apt update
sudo apt install -y \
  build-essential flex bison bc libssl-dev libelf-dev libncurses-dev \
  busybox-static cpio gzip
