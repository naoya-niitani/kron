#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
if [[ -f "${SCRIPT_DIR}/lib/common.sh" ]]; then
  source "${SCRIPT_DIR}/lib/common.sh"
fi

ARTIFACTS_DIR="${ARTIFACTS_DIR:-${SCRIPT_DIR}/artifacts}"
SHARE_DIR="${SHARE_DIR:-${SCRIPT_DIR}/share}"
ROOTFS_IMG="${ROOTFS_IMG:-${ARTIFACTS_DIR}/rootfs.ext4}"
WORK_ROOTFS="${WORK_ROOTFS:-/tmp/kron-rootfs-min}"
SIZE_MB="${SIZE_MB:-256}"

KRON_BIN_CANDIDATE="${KRON_BIN:-}"
if [[ -z "${KRON_BIN_CANDIDATE}" ]]; then
  if [[ -f "${SHARE_DIR}/cli" ]]; then
    KRON_BIN_CANDIDATE="${SHARE_DIR}/cli"
  elif [[ -f /var/cache/cargo-target/x86_64-unknown-linux-musl/debug/cli ]]; then
    KRON_BIN_CANDIDATE="/var/cache/cargo-target/x86_64-unknown-linux-musl/debug/cli"
  fi
fi

if [[ -z "${KRON_BIN_CANDIDATE}" || ! -f "${KRON_BIN_CANDIDATE}" ]]; then
  echo "ERROR: kron binary not found (set KRON_BIN or place infra/qemu/share/cli)" >&2
  exit 1
fi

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

cat <<'EOF' > "${WORK_ROOTFS}/etc/os-release"
NAME="kron-rootfs"
ID=kron
VERSION="0.1-poc"
PRETTY_NAME="kron rootfs (minimal ext4)"
EOF

cat <<'EOF' > "${WORK_ROOTFS}/usr/local/bin/kron-check-boot"
#!/bin/sh
set -eu
cat /etc/os-release
ls -la / /usr/local/bin/kron
/usr/local/bin/kron --help
EOF
chmod 0755 "${WORK_ROOTFS}/usr/local/bin/kron-check-boot"

install -m 0755 "${KRON_BIN_CANDIDATE}" "${WORK_ROOTFS}/usr/local/bin/kron"

if command -v file >/dev/null 2>&1; then
  file "${WORK_ROOTFS}/usr/local/bin/kron"
fi

rm -f "${ROOTFS_IMG}"
truncate -s "${SIZE_MB}M" "${ROOTFS_IMG}"

if mkfs.ext4 -F -L kron-root -d "${WORK_ROOTFS}" "${ROOTFS_IMG}" >/dev/null 2>&1; then
  echo "Created ${ROOTFS_IMG} via mkfs.ext4 -d"
else
  MNT_DIR="/tmp/kron-rootfs-mnt"
  mkdir -p "${MNT_DIR}"
  mkfs.ext4 -F -L kron-root "${ROOTFS_IMG}"
  sudo mount -o loop "${ROOTFS_IMG}" "${MNT_DIR}"
  cleanup() {
    if mountpoint -q "${MNT_DIR}"; then
      sudo umount "${MNT_DIR}"
    fi
  }
  trap cleanup EXIT
  sudo cp -a "${WORK_ROOTFS}/." "${MNT_DIR}/"
  echo "Created ${ROOTFS_IMG} via loop mount"
fi

ls -lh "${ROOTFS_IMG}"
