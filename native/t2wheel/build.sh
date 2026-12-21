#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$ROOT_DIR/../.." && pwd)"
BUILD_DIR="$ROOT_DIR/build"
OUT_DIR="$REPO_ROOT/assets/native"

find_tool() {
    local override="${1:-}"
    local name="$2"
    if [[ -n "$override" && -x "$override" ]]; then
        echo "$override"
        return 0
    fi
    if command -v "$name" >/dev/null 2>&1; then
        command -v "$name"
        return 0
    fi
    local fallback="$HOME/.local/share/retcomm/toolchains/cmake-clang-v1/latest/bin/$name"
    if [[ -x "$fallback" ]]; then
        echo "$fallback"
        return 0
    fi
    echo "Error: could not find $name (set CLANG/LLD or install clang + lld)" >&2
    return 1
}

CLANG_BIN="$(find_tool "${CLANG:-}" clang)"
LLD_BIN="$(find_tool "${LLD:-}" lld)"

mkdir -p "$BUILD_DIR" "$OUT_DIR"

"$CLANG_BIN" \
    --target=x86_64-pc-windows-msvc \
    -I"$ROOT_DIR" \
    -ffreestanding \
    -fno-builtin \
    -fno-stack-protector \
    -mno-stack-arg-probe \
    -O2 \
    -Wall -Wextra -Werror \
    -c "$ROOT_DIR/t2wheel.c" \
    -o "$BUILD_DIR/t2wheel.obj"

"$LLD_BIN" -flavor link \
    /dll \
    /entry:DllMain \
    /nodefaultlib \
    /export:ScriptModuleInit \
    /export:ScriptModuleTerm \
    /implib:"$BUILD_DIR/t2wheel.lib" \
    /out:"$OUT_DIR/t2wheel-windows-x86_64.dll" \
    "$BUILD_DIR/t2wheel.obj"

echo "Built $OUT_DIR/t2wheel-windows-x86_64.dll"
