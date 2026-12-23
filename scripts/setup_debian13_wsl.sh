#!/usr/bin/env bash
set -Eeuo pipefail

# Install baseline tools for compiler source archaeology on Debian 13 (Trixie)
# under WSL2. This is not a full build-dependency installer for Rust, Julia,
# or GCC. Full builds have additional version- and configuration-specific needs.

if [[ ! -r /etc/os-release ]]; then
  echo "Cannot identify OS: /etc/os-release is unavailable." >&2
  exit 1
fi

# shellcheck source=/dev/null
. /etc/os-release
if [[ "${ID:-}" != "debian" || "${VERSION_ID:-}" != "13" ]]; then
  echo "Expected Debian 13 (Trixie); detected ${PRETTY_NAME:-unknown}." >&2
  echo "Review package compatibility before continuing." >&2
  exit 1
fi

if ! grep -qiE 'microsoft|wsl' /proc/version 2>/dev/null; then
  echo "Warning: WSL was not detected. Continuing with Debian 13 packages." >&2
fi

if [[ "${EUID}" -eq 0 ]]; then
  APT=(env DEBIAN_FRONTEND=noninteractive apt-get)
else
  if ! command -v sudo >/dev/null 2>&1; then
    echo "Install sudo or run this script as root." >&2
    exit 1
  fi
  APT=(sudo env DEBIAN_FRONTEND=noninteractive apt-get)
fi

"${APT[@]}" update
"${APT[@]}" install -y --no-install-recommends \
  ca-certificates curl wget git git-lfs \
  build-essential gcc g++ gfortran \
  cmake ninja-build make pkg-config \
  python3 python3-venv python3-pip \
  clang lld llvm \
  flex bison gawk texinfo \
  libssl-dev libzstd-dev zlib1g-dev \
  libxml2-dev libedit-dev libncurses-dev libffi-dev \
  libgmp-dev libmpfr-dev libmpc-dev \
  xz-utils unzip tar

echo
echo "Baseline prerequisites installed."
echo "This does not build rustc, Julia, or GCC from source."
echo "Keep compiler source/build directories under the Linux filesystem (e.g. ~/src), not /mnt/c."
echo
echo "Suggested environment checks:"
echo "  cat /etc/debian_version"
echo "  uname -a"
echo "  git --version"
echo "  rustc --version  # if already installed"
echo "  julia --version  # if already installed"
echo "  gfortran --version"
