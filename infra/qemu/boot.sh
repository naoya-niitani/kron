#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

# 任意でローカル設定ファイルを読み込む（存在すれば）
if [[ -f "${SCRIPT_DIR}/env.local.sh" ]]; then
  # shellcheck disable=SC1091
  source "${SCRIPT_DIR}/env.local.sh"
fi

QEMU_BIN="${QEMU_BIN:-qemu-system-x86_64}"
KERNEL_IMG="${KERNEL_IMG:-${SCRIPT_DIR}/artifacts/bzImage}"
INITRD_IMG="${INITRD_IMG:-${SCRIPT_DIR}/artifacts/initramfs.cpio.gz}"
ROOTFS_IMG="${ROOTFS_IMG:-}"
SHARE_DIR="${SHARE_DIR:-${REPO_ROOT}/target/debug}"
MEMORY_MB="${MEMORY_MB:-512}"
SMP_CPUS="${SMP_CPUS:-2}"
KERNEL_CMDLINE="${KERNEL_CMDLINE:-console=ttyS0 earlyprintk=serial rdinit=/init}"

if [[ ! -f "${KERNEL_IMG}" ]]; then
  echo "Kernel image not found: ${KERNEL_IMG}" >&2
  echo "Set KERNEL_IMG=/path/to/kernel or place it under ${SCRIPT_DIR}/artifacts/." >&2
  exit 1
fi

# /dev/kvm が読み書き可能なら kvm 優先、不可なら tcg にフォールバック
if [[ -r /dev/kvm && -w /dev/kvm ]]; then
  ACCEL="kvm:tcg"
else
  ACCEL="tcg"
fi

ARGS=(
  -machine "q35,accel=${ACCEL}"
  -cpu max
  -m "${MEMORY_MB}"
  -smp "${SMP_CPUS}"
  -nographic
  -no-reboot
  -kernel "${KERNEL_IMG}"
  -append "${KERNEL_CMDLINE}"
)

if [[ -n "${INITRD_IMG}" && -f "${INITRD_IMG}" ]]; then
  ARGS+=(-initrd "${INITRD_IMG}")
fi

if [[ -n "${ROOTFS_IMG}" && -f "${ROOTFS_IMG}" ]]; then
  ARGS+=(-drive "file=${ROOTFS_IMG},if=virtio,format=raw")
fi

if [[ -d "${SHARE_DIR}" ]]; then
  ARGS+=(
    -virtfs "local,path=${SHARE_DIR},mount_tag=kron_share,security_model=none,id=kron_share"
  )
fi

exec "${QEMU_BIN}" "${ARGS[@]}"
