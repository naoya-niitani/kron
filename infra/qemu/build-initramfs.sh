#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
source "${SCRIPT_DIR}/lib/common.sh"
ensure_qemu_dirs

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

cat <<'INIT_EOF' > "${INITRAMFS_WORK}/init"
#!/bin/sh
mount -t proc none /proc
mount -t sysfs none /sys
mount -t devtmpfs none /dev

echo "=== kron initramfs booted ==="
uname -a

ROOT_DEV=""
INIT_BIN="/bin/sh"
SKIP_SWITCH=0

for param in $(cat /proc/cmdline); do
  case "$param" in
    root=*) ROOT_DEV="${param#root=}" ;;
    init=*) INIT_BIN="${param#init=}" ;;
    kron_noswitch) SKIP_SWITCH=1 ;;
  esac
done

if [ "$SKIP_SWITCH" -eq 0 ] && [ -n "$ROOT_DEV" ]; then
  i=0
  while [ ! -b "$ROOT_DEV" ] && [ "$i" -lt 50 ]; do
    sleep 0.1
    i=$((i + 1))
  done

  if [ -b "$ROOT_DEV" ]; then
    mount -o ro "$ROOT_DEV" /newroot 2>/dev/null || mount "$ROOT_DEV" /newroot
    if [ -x "/newroot${INIT_BIN}" ] || [ -x "/newroot/sbin/init" ]; then
      mount --move /proc /newroot/proc 2>/dev/null || true
      mount --move /sys  /newroot/sys  2>/dev/null || true
      mount --move /dev  /newroot/dev  2>/dev/null || true
      TARGET_INIT="$INIT_BIN"
      [ -x "/newroot${TARGET_INIT}" ] || TARGET_INIT="/sbin/init"
      exec switch_root /newroot "$TARGET_INIT"
    else
      echo "WARN: init not found in rootfs ($INIT_BIN), falling back to initramfs shell" >&2
    fi
  else
    echo "WARN: root device not found ($ROOT_DEV), falling back to initramfs shell" >&2
  fi
fi

exec /bin/sh
INIT_EOF
chmod +x "${INITRAMFS_WORK}/init"

(
  cd "${INITRAMFS_WORK}"
  find . -print0 | cpio --null -ov --format=newc | gzip -9 > "${ARTIFACTS_DIR}/initramfs.cpio.gz"
)

ls -lh "${ARTIFACTS_DIR}/initramfs.cpio.gz"
