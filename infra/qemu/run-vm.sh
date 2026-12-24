#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
source "${SCRIPT_DIR}/lib/common.sh"

KERNEL_SRC="${1:-}"
WITH_ROOTFS=0
DO_BOOT=1
FIX_OWNERSHIP=1

usage() {
  cat <<'EOF'
Usage: ./infra/qemu/run-vm.sh [options] [kernel_src]
  --with-rootfs     build rootfs.ext4 as well
  --no-boot         prepare artifacts only (skip boot.sh)
  --no-chown        skip sudo chown on artifacts / work dirs
  -h, --help        show this help
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --with-rootfs) WITH_ROOTFS=1 ;;
    --no-boot) DO_BOOT=0 ;;
    --no-chown) FIX_OWNERSHIP=0 ;;
    -h|--help) usage; exit 0 ;;
    *) KERNEL_SRC="$1" ;;
  esac
  shift
done

ensure_qemu_dirs

# 1. ホスト準備・カーネル・initramfs（setup.sh の流れを踏襲）
"${SCRIPT_DIR}/prepare-host.sh"
"${SCRIPT_DIR}/build-kernel.sh" "${KERNEL_SRC}"
"${SCRIPT_DIR}/build-initramfs.sh"

# 2. 必要に応じて rootfs.ext4 を生成
if [[ "${WITH_ROOTFS}" -eq 1 ]]; then
  "${SCRIPT_DIR}/build-rootfs.sh"
fi

# 3. 過去に root 実行された成果物・作業ディレクトリの所有権を回収
if [[ "${FIX_OWNERSHIP}" -eq 1 ]]; then
  uid_gid="$(id -un):$(id -gn)"
  for target in \
    "${ARTIFACTS_DIR}" \
    "${INITRAMFS_WORK}" \
    "/tmp/kron-rootfs-min"
  do
    if [[ -e "${target}" ]] && [[ ! -O "${target}" ]]; then
      sudo chown -R "${uid_gid}" "${target}"
    fi
  done
fi

ls -alF "${ARTIFACTS_DIR}"
echo "Share directory: ${SHARE_DIR}"

# 4. VM 起動
if [[ "${DO_BOOT}" -eq 1 ]]; then
  exec "${SCRIPT_DIR}/boot.sh"
fi
