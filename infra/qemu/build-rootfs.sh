#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
if [[ -f "${SCRIPT_DIR}/lib/common.sh" ]]; then
  source "${SCRIPT_DIR}/lib/common.sh"
fi

ARTIFACTS_DIR="${ARTIFACTS_DIR:-${SCRIPT_DIR}/artifacts}"
SHARE_DIR="${SHARE_DIR:-${SCRIPT_DIR}/share}"
FILES_DIR="${FILES_DIR:-${SCRIPT_DIR}/rootfs-files}"
ROOTFS_IMG="${ROOTFS_IMG:-${ARTIFACTS_DIR}/rootfs.ext4}"
WORK_ROOTFS="${WORK_ROOTFS:-/tmp/kron-rootfs-min}"
SIZE_MB="${SIZE_MB:-256}"
TARGET_MUSL_BASE="${TARGET_MUSL_BASE:-/var/cache/cargo-target/x86_64-unknown-linux-musl}"

resolve_bin() {
  local explicit_path="$1"
  shift
  if [[ -n "${explicit_path}" ]]; then
    printf '%s\n' "${explicit_path}"
    return 0
  fi
  local candidate
  for candidate in "$@"; do
    if [[ -f "${candidate}" ]]; then
      printf '%s\n' "${candidate}"
      return 0
    fi
  done
  return 1
}

KRON_BIN_CANDIDATE="$(resolve_bin "${KRON_BIN:-}" \
  "${SHARE_DIR}/bin/kron" \
  "${SHARE_DIR}/cli" \
  "${TARGET_MUSL_BASE}/release/kron" \
  "${TARGET_MUSL_BASE}/debug/kron" \
  "${TARGET_MUSL_BASE}/debug/cli" || true)"

KROND_BIN_CANDIDATE="$(resolve_bin "${KROND_BIN:-}" \
  "${SHARE_DIR}/bin/krond" \
  "${TARGET_MUSL_BASE}/release/krond" \
  "${TARGET_MUSL_BASE}/debug/krond" || true)"

if [[ -z "${KRON_BIN_CANDIDATE}" || ! -f "${KRON_BIN_CANDIDATE}" ]]; then
  echo "ERROR: kron binary not found (set KRON_BIN or place infra/qemu/share/bin/kron)" >&2
  exit 1
fi

if [[ -z "${KROND_BIN_CANDIDATE}" || ! -f "${KROND_BIN_CANDIDATE}" ]]; then
  echo "ERROR: krond binary not found (set KROND_BIN or place infra/qemu/share/bin/krond)" >&2
  exit 1
fi

for required_file in os-release kron-startd kron-check-boot; do
  if [[ ! -f "${FILES_DIR}/${required_file}" ]]; then
    echo "ERROR: missing rootfs file: ${FILES_DIR}/${required_file}" >&2
    exit 1
  fi
done

mkdir -p "${ARTIFACTS_DIR}"
rm -rf "${WORK_ROOTFS}"
mkdir -p "${WORK_ROOTFS}"/{bin,sbin,etc,proc,sys,dev,run,tmp,usr/local/bin}

BUSYBOX_BIN="$(command -v busybox)"
install -m 0755 "${BUSYBOX_BIN}" "${WORK_ROOTFS}/bin/busybox"
ln -sf /bin/busybox "${WORK_ROOTFS}/bin/sh"
for applet in ls cat echo mount umount mkdir cp mv rm ps uname; do
  if "${BUSYBOX_BIN}" --list 2>/dev/null | grep -qx "${applet}"; then
    ln -sf /bin/busybox "${WORK_ROOTFS}/bin/${applet}"
  fi
done

install -m 0644 "${FILES_DIR}/os-release" "${WORK_ROOTFS}/etc/os-release"
install -m 0755 "${FILES_DIR}/kron-startd" "${WORK_ROOTFS}/usr/local/bin/kron-startd"
install -m 0755 "${FILES_DIR}/kron-check-boot" "${WORK_ROOTFS}/usr/local/bin/kron-check-boot"

install -m 0755 "${KRON_BIN_CANDIDATE}" "${WORK_ROOTFS}/usr/local/bin/kron"
install -m 0755 "${KROND_BIN_CANDIDATE}" "${WORK_ROOTFS}/usr/local/bin/krond"

if command -v file >/dev/null 2>&1; then
  file "${WORK_ROOTFS}/usr/local/bin/kron" "${WORK_ROOTFS}/usr/local/bin/krond"
fi

rm -f "${ROOTFS_IMG}"
truncate -s "${SIZE_MB}M" "${ROOTFS_IMG}"

MNT_DIR="/tmp/kron-rootfs-mnt"
cleanup() {
  if mountpoint -q "${MNT_DIR}" 2>/dev/null; then
    sudo umount "${MNT_DIR}" || true
  fi
}

if mkfs.ext4 -F -L kron-root -d "${WORK_ROOTFS}" "${ROOTFS_IMG}" >/dev/null 2>&1; then
  echo "Created ${ROOTFS_IMG} via mkfs.ext4 -d"
else
  mkdir -p "${MNT_DIR}"
  mkfs.ext4 -F -L kron-root "${ROOTFS_IMG}"
  sudo mount -o loop "${ROOTFS_IMG}" "${MNT_DIR}"
  trap cleanup EXIT
  sudo cp -a "${WORK_ROOTFS}/." "${MNT_DIR}/"
  sudo umount "${MNT_DIR}"
  trap - EXIT
  echo "Created ${ROOTFS_IMG} via loop mount"
fi

ls -lh "${ROOTFS_IMG}"
