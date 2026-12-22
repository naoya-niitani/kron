#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
source "${SCRIPT_DIR}/lib/common.sh"
ensure_qemu_dirs

TARBALL="${1:-}"
if [[ -z "${TARBALL}" ]]; then
  mapfile -t candidates < <(find "${TARBALL_DIR}" -maxdepth 1 -name 'linux-*.tar.xz' | sort)
  if [[ "${#candidates[@]}" -eq 0 ]]; then
    mapfile -t candidates < <(find "${TARBALL_DIR}" -maxdepth 1 -name '*.tar.xz' | sort)
  fi
  if [[ "${#candidates[@]}" -eq 0 ]]; then
    echo "ERROR: No .tar.xz kernel archive found in ${TARBALL_DIR}" >&2
    exit 1
  fi
  TARBALL="${candidates[0]}"
fi

if [[ ! -f "${TARBALL}" ]]; then
  echo "ERROR: Kernel archive not found: ${TARBALL}" >&2
  exit 1
fi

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
ls -lh "${ARTIFACTS_DIR}/bzImage"
