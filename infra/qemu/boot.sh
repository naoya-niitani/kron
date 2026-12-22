#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
export SHARE_DIR="${REPO_ROOT}/infra/qemu/share"

ENV_LOCAL="${SCRIPT_DIR}/env.local.sh"
if [[ -f "${ENV_LOCAL}" ]]; then
  # shellcheck source=/dev/null
  source "${ENV_LOCAL}"
fi

mkdir -p "${SHARE_DIR}"

KERNEL_IMG="${KERNEL_IMG:-${SCRIPT_DIR}/artifacts/bzImage}"
INITRAMFS_IMG="${INITRAMFS_IMG:-${SCRIPT_DIR}/artifacts/initramfs.cpio.gz}"
ROOTFS_IMG="${ROOTFS_IMG:-${SCRIPT_DIR}/artifacts/rootfs.ext4}"
ROOT_DEV="${ROOT_DEV:-/dev/vda}"
INIT_BIN="${INIT_BIN:-/bin/sh}"
MEMORY_MB="${MEMORY_MB:-512}"
SMP_CPUS="${SMP_CPUS:-2}"

if [[ ! -f "${KERNEL_IMG}" ]]; then
  echo "ERROR: Kernel image not found: ${KERNEL_IMG}" >&2
  exit 1
fi

if [[ ! -f "${INITRAMFS_IMG}" ]]; then
  echo "ERROR: Initramfs image not found: ${INITRAMFS_IMG}" >&2
  exit 1
fi

CMDLINE="console=ttyS0 nokaslr"

QEMU_ARGS=(
  -nographic
  -m "${MEMORY_MB}"
  -smp "${SMP_CPUS}"
  -kernel "${KERNEL_IMG}"
  -initrd "${INITRAMFS_IMG}"
)

if [[ -e /dev/kvm && -r /dev/kvm && -w /dev/kvm ]]; then
  QEMU_ARGS+=(-enable-kvm -cpu host)
else
  QEMU_ARGS+=(-cpu max)
fi

if [[ -f "${ROOTFS_IMG}" ]]; then
  CMDLINE="${CMDLINE} root=${ROOT_DEV} ro init=${INIT_BIN}"
  QEMU_ARGS+=(
    -drive "file=${ROOTFS_IMG},if=none,id=kron_root,format=raw"
    -device "virtio-blk-pci,drive=kron_root"
  )
fi

QEMU_ARGS+=(-append "${CMDLINE}")

if [[ -d "${SHARE_DIR}" ]]; then
  QEMU_ARGS+=(
    -virtfs "local,path=${SHARE_DIR},mount_tag=kron_share,security_model=none,id=kron_share"
  )
fi

exec qemu-system-x86_64 "${QEMU_ARGS[@]}"
