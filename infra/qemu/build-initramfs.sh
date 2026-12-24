#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
source "${SCRIPT_DIR}/lib/common.sh"
ensure_qemu_dirs

FILES_DIR="${FILES_DIR:-${SCRIPT_DIR}/initramfs-files}"
INIT_FILE="${FILES_DIR}/init"

if [[ ! -f "${INIT_FILE}" ]]; then
  echo "ERROR: init script not found: ${INIT_FILE}" >&2
  exit 1
fi

BUSYBOX_BIN="${BUSYBOX_BIN:-$(command -v busybox)}"
rm -rf "${INITRAMFS_WORK}"
mkdir -p "${INITRAMFS_WORK}"/{bin,sbin,etc,proc,sys,dev,mnt,newroot}
cp "${BUSYBOX_BIN}" "${INITRAMFS_WORK}/bin/busybox"
ln -sf /bin/busybox "${INITRAMFS_WORK}/bin/sh"

for applet in mount umount ls cat echo mkdir cp mv rm ps dmesg uname chroot sleep switch_root; do
  if "${BUSYBOX_BIN}" --list 2>/dev/null | grep -qx "${applet}"; then
    ln -sf /bin/busybox "${INITRAMFS_WORK}/bin/${applet}"
    if [[ "${applet}" == "switch_root" ]]; then
      ln -sf /bin/busybox "${INITRAMFS_WORK}/sbin/switch_root"
    fi
  fi
done

install -m 0755 "${INIT_FILE}" "${INITRAMFS_WORK}/init"

(
  cd "${INITRAMFS_WORK}"
  find . -print0 | cpio --null -ov --format=newc | gzip -9 > "${ARTIFACTS_DIR}/initramfs.cpio.gz"
)

ls -lh "${ARTIFACTS_DIR}/initramfs.cpio.gz"
