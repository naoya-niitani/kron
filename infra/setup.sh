#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
TARBALL_DIR="${SCRIPT_DIR}/tarballs"
KERNEL_BASE="${SCRIPT_DIR}/kernel"
OUT_DIR="${KERNEL_BASE}/out"
QEMU_DIR="${SCRIPT_DIR}/qemu"
ARTIFACTS_DIR="${QEMU_DIR}/artifacts"
SHARE_DIR="${REPO_ROOT}/infra/qemu/share"
INITRAMFS_WORK="/tmp/kron-initramfs"

mkdir -p "${TARBALL_DIR}" "${KERNEL_BASE}" "${OUT_DIR}" "${ARTIFACTS_DIR}" "${SHARE_DIR}"

TARBALL="${1:-}"
if [[ -z "${TARBALL}" ]]; then
  mapfile -t candidates < <(find "${TARBALL_DIR}" -maxdepth 1 -name 'linux-*.tar.xz' | sort)
  if [[ "${#candidates[@]}" -eq 0 ]]; then
    mapfile -t candidates < <(find "${TARBALL_DIR}" -maxdepth 1 -name '*.tar.xz' | sort)
  fi
  if [[ "${#candidates[@]}" -eq 0 ]]; then
    echo "ERROR: No .tar.xz kernel archive found in ${TARBALL_DIR}" >&2
    echo "Place a linux-*.tar.xz archive in ${TARBALL_DIR}/ or pass its path as arg 1." >&2
    exit 1
  fi
  TARBALL="${candidates[0]}"
fi

if [[ ! -f "${TARBALL}" ]]; then
  echo "ERROR: Kernel archive not found: ${TARBALL}" >&2
  exit 1
fi

echo "[1/4] Checking QEMU and /dev/kvm..."
if ! command -v qemu-system-x86_64 >/dev/null 2>&1; then
  sudo apt-get update
  sudo apt-get install -y qemu-system-x86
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

echo "[2/4] Installing build and initramfs tools..."
sudo apt-get update
sudo apt-get install -y \
  build-essential flex bison bc libssl-dev libelf-dev libncurses-dev \
  busybox-static cpio gzip

echo "[3/4] Extracting kernel source and building bzImage..."
ARCHIVE_NAME="$(basename "${TARBALL}")"
SRC_DIR="${KERNEL_BASE}/${ARCHIVE_NAME%.tar.xz}"

if [[ ! -d "${SRC_DIR}" ]]; then
  tar -xf "${TARBALL}" -C "${KERNEL_BASE}"
fi

if [[ ! -f "${SRC_DIR}/Makefile" ]]; then
  detected_dir="$(find "${KERNEL_BASE}" -maxdepth 1 -mindepth 1 -type d ! -name 'out' -printf '%T@ %p\n' | sort -nr | head -n 1 | cut -d' ' -f2-)"
  if [[ -n "${detected_dir}" && -f "${detected_dir}/Makefile" ]]; then
    SRC_DIR="${detected_dir}"
  fi
fi

make -C "${SRC_DIR}" O="${OUT_DIR}" defconfig
make -C "${SRC_DIR}" O="${OUT_DIR}" -j"$(nproc)" bzImage
cp "${OUT_DIR}/arch/x86/boot/bzImage" "${ARTIFACTS_DIR}/bzImage"

echo "[4/4] Building initramfs.cpio.gz..."
BUSYBOX_BIN="$(command -v busybox)"
rm -rf "${INITRAMFS_WORK}"
mkdir -p "${INITRAMFS_WORK}"/{bin,sbin,etc,proc,sys,dev,mnt}
cp "${BUSYBOX_BIN}" "${INITRAMFS_WORK}/bin/busybox"
ln -sf /bin/busybox "${INITRAMFS_WORK}/bin/sh"

for applet in mount umount ls cat echo mkdir cp mv rm ps dmesg uname chroot sleep; do
  if "${BUSYBOX_BIN}" --list 2>/dev/null | grep -qx "${applet}"; then
    ln -sf /bin/busybox "${INITRAMFS_WORK}/bin/${applet}"
  fi
done

cat <<'INIT_EOF' > "${INITRAMFS_WORK}/init"
#!/bin/sh
mount -t proc none /proc
mount -t sysfs none /sys
mount -t devtmpfs none /dev

echo "=== kron minimal VM booted ==="
uname -a

exec /bin/sh
INIT_EOF
chmod +x "${INITRAMFS_WORK}/init"

(
  cd "${INITRAMFS_WORK}"
  find . -print0 | cpio --null -ov --format=newc | gzip -9 > "${ARTIFACTS_DIR}/initramfs.cpio.gz"
)

ls -lh "${ARTIFACTS_DIR}/bzImage" "${ARTIFACTS_DIR}/initramfs.cpio.gz"

echo "Share directory: ${SHARE_DIR}"
echo "Done. Start VM with: ${QEMU_DIR}/boot.sh"
