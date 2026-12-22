#!/usr/bin/env bash
set -euo pipefail

QEMU_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO_ROOT="$(cd "${QEMU_DIR}/../.." && pwd)"
INFRA_DIR="${REPO_ROOT}/infra"

TARBALL_DIR="${INFRA_DIR}/tarballs"
KERNEL_BASE="${INFRA_DIR}/kernel"
OUT_DIR="${KERNEL_BASE}/out"
ARTIFACTS_DIR="${QEMU_DIR}/artifacts"
SHARE_DIR="${QEMU_DIR}/share"
INITRAMFS_WORK="${INITRAMFS_WORK:-/tmp/kron-initramfs}"

ensure_qemu_dirs() {
  mkdir -p "${TARBALL_DIR}" "${KERNEL_BASE}" "${OUT_DIR}" "${ARTIFACTS_DIR}" "${SHARE_DIR}"
}
