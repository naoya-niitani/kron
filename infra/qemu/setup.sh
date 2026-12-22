#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
source "${SCRIPT_DIR}/lib/common.sh"

"${SCRIPT_DIR}/prepare-host.sh"
"${SCRIPT_DIR}/build-kernel.sh" "${1:-}"
"${SCRIPT_DIR}/build-initramfs.sh"

echo "Share directory: ${SHARE_DIR}"
echo "Done. Start VM with: ${SCRIPT_DIR}/boot.sh"
