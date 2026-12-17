#!/usr/bin/env bash
set -euo pipefail

INFRA_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TARBALL="${1:-${INFRA_DIR}/tarballs/linux-7.3.9.tar.xz}"
KERNEL_BASE="${INFRA_DIR}/kernel"
OUT_DIR="${KERNEL_BASE}/out"
ARTIFACTS_DIR="${INFRA_DIR}/qemu/artifacts"
QEMU_DIR="${INFRA_DIR}/qemu"
INITRAMFS_WORK="/tmp/kron-initramfs"

if [[ ! -f "${TARBALL}" ]]; then
  echo "ERROR: Kernel tarball not found: ${TARBALL}" >&2
  echo "Place linux-7.3.9.tar.xz under ${INFRA_DIR}/tarballs/ or pass its path as arg 1." >&2
  exit 1
fi

echo "[1/5] Checking QEMU and /dev/kvm access..."
if ! command -v qemu-system-x86_64 >/dev/null 2>&1; then
  sudo apt update
  sudo apt install -y qemu-system-x86
fi

if [[ -e /dev/kvm ]]; then
  if ! id -nG "$USER" | grep -qw kvm; then
    echo "Adding $USER to kvm group..."
    sudo usermod -aG kvm "$USER"
    echo "NOTE: Re-enter shell (e.g. 'newgrp kvm') for group membership to take effect."
  fi
  test -r /dev/kvm -a -w /dev/kvm && echo "/dev/kvm: writable OK" || echo "/dev/kvm: check permissions/group"
else
  echo "WARNING: /dev/kvm not found (QEMU will fall back to tcg if needed)."
fi

echo "[2/5] Installing build and initramfs packages..."
sudo apt update
sudo apt install -y \
  build-essential flex bison bc libssl-dev libelf-dev libncurses-dev \
  busybox-static cpio gzip

echo "[3/5] Extracting kernel source and building bzImage..."
mkdir -p "${KERNEL_BASE}" "${OUT_DIR}" "${ARTIFACTS_DIR}"
ARCHIVE_BASENAME="$(basename "${TARBALL}")"
SRC_DIR_NAME="${ARCHIVE_BASENAME%.tar.xz}"
SRC_DIR="${KERNEL_BASE}/${SRC_DIR_NAME}"

if [[ ! -d "${SRC_DIR}" ]]; then
  tar -xf "${TARBALL}" -C "${KERNEL_BASE}"
fi

make -C "${SRC_DIR}" O="${OUT_DIR}" defconfig
make -C "${SRC_DIR}" O="${OUT_DIR}" -j"$(nproc)" bzImage
cp "${OUT_DIR}/arch/x86/boot/bzImage" "${ARTIFACTS_DIR}/bzImage"

echo "[4/5] Building initramfs.cpio.gz with static busybox and /init..."
BUSYBOX_BIN="/bin/busybox"
if [[ ! -x "${BUSYBOX_BIN}" ]]; then
  BUSYBOX_BIN="$(command -v busybox)"
fi

rm -rf "${INITRAMFS_WORK}"
mkdir -p "${INITRAMFS_WORK}"/{bin,sbin,etc,proc,sys,dev,mnt}
cp "${BUSYBOX_BIN}" "${INITRAMFS_WORK}/bin/busybox"
ln -sf /bin/busybox "${INITRAMFS_WORK}/bin/sh"
ln -sf /bin/busybox "${INITRAMFS_WORK}/bin/mount"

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

echo "[5/5] Aligning local QEMU env and verifying artifacts..."
if [[ -f "${QEMU_DIR}/env.local.sh" ]] && grep -q '/path/to/' "${QEMU_DIR}/env.local.sh"; then
  sed -i "s|/path/to/vmlinuz-or-bzImage|${ARTIFACTS_DIR}/bzImage|g" "${QEMU_DIR}/env.local.sh"
fi

ls -lh "${ARTIFACTS_DIR}/bzImage" "${ARTIFACTS_DIR}/initramfs.cpio.gz"
echo "Setup complete. Boot with: unset KERNEL_IMG && ${QEMU_DIR}/boot.sh"
