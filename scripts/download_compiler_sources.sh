#!/usr/bin/env bash
set -Eeuo pipefail

# Sparse, shallow source acquisition for compiler archaeology.
# This obtains source code; it does not build the compilers or fetch every
# external dependency/submodule. Run from Debian 13 WSL with network access.

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/.." && pwd)"
RAW_SOURCE_ROOT="${1:-$REPO_ROOT/sources}"

if command -v realpath >/dev/null 2>&1; then
  SOURCE_ROOT="$(realpath -m -- "$RAW_SOURCE_ROOT")"
else
  SOURCE_ROOT="$RAW_SOURCE_ROOT"
fi

case "$SOURCE_ROOT" in
  /mnt|/mnt/*)
    echo "Refusing source checkout under /mnt ($SOURCE_ROOT): use the WSL Linux filesystem (e.g. ~/src)." >&2
    exit 1
    ;;
esac

command -v git >/dev/null 2>&1 || {
  echo "Git is required. Run scripts/setup_debian13_wsl.sh first." >&2
  exit 1
}

mkdir -p -- "$SOURCE_ROOT"

clone_sparse() {
  local name="$1"
  local url="$2"
  shift 2
  local path="$SOURCE_ROOT/$name"
  local sha

  if [[ -e "$path" && ! -d "$path/.git" ]]; then
    echo "ERROR: $path exists but is not a Git checkout." >&2
    exit 1
  fi

  if [[ ! -d "$path/.git" ]]; then
    echo "[clone] $name" >&2
    git clone --depth 1 --filter=blob:none --no-checkout "$url" "$path" >&2
  else
    echo "[reuse] $name" >&2
  fi

  git -C "$path" sparse-checkout init --no-cone >&2
  git -C "$path" sparse-checkout set --no-cone "$@" >&2
  git -C "$path" checkout -q >&2

  sha="$(git -C "$path" rev-parse HEAD)"
  if [[ ! "$sha" =~ ^[0-9a-f]{40}$ ]]; then
    echo "ERROR: invalid commit SHA for $name: $sha" >&2
    exit 1
  fi
  printf '%s\n' "$sha"
}

echo "Source root: $SOURCE_ROOT" >&2
echo "Rust checkout..." >&2
RUST_SHA="$(clone_sparse rust https://github.com/rust-lang/rust.git \
  '/compiler/**' '/library/**' '/tests/**' '/src/bootstrap/**')"

echo "Julia checkout..." >&2
JULIA_SHA="$(clone_sparse julia https://github.com/JuliaLang/julia.git \
  '/src/**' '/base/**' '/Compiler/**' '/JuliaSyntax/**' '/JuliaLowering/**' \
  '/stdlib/**' '/deps/**' '/test/**' '/doc/src/devdocs/**')"

echo "GCC / gfortran checkout..." >&2
GCC_SHA="$(clone_sparse gcc https://gcc.gnu.org/git/gcc.git \
  '/configure' '/gcc/fortran/**' '/gcc/testsuite/gfortran.dg/**' \
  '/gcc/testsuite/gfortran.fortran-torture/**' \
  '/gcc/config/i386/**' '/gcc/config/aarch64/**' \
  '/gcc/plugin.h' '/gcc/passes.cc' '/gcc/passes.def' '/gcc/gcc.cc' '/gcc/toplev.cc' \
  '/gcc/gimplify.cc' '/gcc/cfgexpand.cc' '/gcc/tree*.cc' '/gcc/tree*.h' \
  '/gcc/gimple*.cc' '/gcc/gimple*.h' '/gcc/ipa*.cc' '/gcc/cgraph*.cc' \
  '/gcc/rtl*.cc' '/gcc/rtl.h' '/gcc/stmt.cc' '/gcc/calls.cc' '/gcc/expr.cc' \
  '/gcc/explow.cc' '/gcc/expmed.cc' '/gcc/function.cc' '/gcc/emit-rtl.cc' \
  '/gcc/recog.cc' '/gcc/final.cc' '/gcc/ira.cc' '/gcc/reload1.cc' \
  '/gcc/df*.cc' '/gcc/target.def' '/gcc/target.h' '/libgfortran/**')"

mkdir -p -- "$REPO_ROOT/research/compiler-archaeology"
{
  echo "# Pinned Upstream Source Revisions"
  echo
  echo "Recorded: $(date -u +'%Y-%m-%dT%H:%M:%SZ')"
  echo
  echo "| Project | Commit |"
  echo "|---|---|"
  printf '| Rust | `%s` |\n' "$RUST_SHA"
  printf '| Julia | `%s` |\n' "$JULIA_SHA"
  printf '| GCC / gfortran | `%s` |\n' "$GCC_SHA"
} > "$REPO_ROOT/research/compiler-archaeology/SOURCE_REVISIONS.md"

echo >&2
echo "All requested source checkouts completed." >&2
echo "Revision record: research/compiler-archaeology/SOURCE_REVISIONS.md" >&2
echo "Next: inspect compiler entry points and update the evidence log." >&2
