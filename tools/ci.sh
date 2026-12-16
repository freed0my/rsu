#!/usr/bin/env bash
# Offline checks on a Linux host. No packaging, publishing or graphical smoke runs.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:---all}
case "$mode" in
    --all|--linux-only|--windows-only) ;;
    *) printf 'Usage: bash tools/ci.sh [--all|--linux-only|--windows-only]\n' >&2; exit 2 ;;
esac
unset DISPLAY WAYLAND_DISPLAY CARGO_BUILD_TARGET
runtime=$(mktemp -d)
trap 'rmdir "$runtime" 2>/dev/null || true' EXIT
export XDG_RUNTIME_DIR="$runtime"
if [[ $mode != --windows-only ]]; then
    python3 -B -m unittest discover -s tools
    cargo test --offline --locked -j1 --target x86_64-unknown-linux-gnu --workspace -- --test-threads=1
fi
if [[ $mode != --linux-only ]]; then
    # Never use the desktop Wine prefix. Require a pre-initialized test prefix.
    export WINEPREFIX=${RSU_TEST_PREFIX:-${TMPDIR:?}/rsu-wwine}
    [[ -d "$WINEPREFIX/drive_c" ]] || { printf 'Set RSU_TEST_PREFIX to a dedicated Wine prefix\n' >&2; exit 2; }
    export WINEDEBUG=-all CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine
    unset RSU_HIRES RSU_REQUIRE_HIRES RSU_ADAPTIVE_PACING
    extra=()
    if [[ ${RSU_BUILD_STD:-0} == 1 ]]; then
        export RUSTC_BOOTSTRAP=1
        extra=(-Zbuild-std)
    fi
    cargo test --offline --locked -j1 --release "${extra[@]}" --target x86_64-pc-windows-gnu \
        --lib -p rsu-rt -p rsu-gfx -p rsu-audio -- --test-threads=1
fi
