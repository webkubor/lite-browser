#!/usr/bin/env bash
# 本机打包兜底：CI 额度用完或排队卡住时，在一台 Mac 上直接产出全部安装包。
# Mac 两种架构原生/交叉编译；Windows 用 cargo-xwin 交叉编译，只出 NSIS 安装包（.msi 只能在 Windows 上打）。
# 用法：build-local.sh [目标三元组 ...]，缺省打三个平台；产物统一放到 desktop/dist-local/。
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$DIR/dist-local"
TARGETS=("$@")
[[ ${#TARGETS[@]} -gt 0 ]] || TARGETS=(aarch64-apple-darwin x86_64-apple-darwin x86_64-pc-windows-msvc)

[[ "$(uname -s)" == "Darwin" ]] || { echo "本脚本只在 macOS 上运行" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || { echo "缺少 $1：$2" >&2; exit 1; }; }
need bun "https://bun.sh"
need rustup "https://rustup.rs"

mkdir -p "$OUT"
cd "$DIR"
[[ -d ../node_modules/@tauri-apps/cli ]] || (cd .. && bun install)

for target in "${TARGETS[@]}"; do
  echo "==> $target"
  rustup target add "$target" >/dev/null
  bash scripts/fetch-engines.sh "$target"
  case "$target" in
    *-apple-darwin)
      # dmg 打包偶发「资源忙」卸载失败，先卸掉上次残留的临时镜像
      hdiutil info | awk '/rw\.[0-9]+\.lite browser/{f=1} f&&/^\/dev\/disk/{print $1; f=0}' | xargs -I{} hdiutil detach {} -force >/dev/null 2>&1 || true
      bunx tauri build --target "$target" --bundles dmg
      cp "$DIR/src-tauri/target/$target/release/bundle/dmg/"*.dmg "$OUT/"
      ;;
    x86_64-pc-windows-msvc)
      need makensis "brew install nsis"
      need cargo-xwin "cargo install --locked cargo-xwin"
      # Homebrew 的 llvm 是 keg-only，不在 PATH 里；资源编译需要它的 llvm-rc
      LLVM_BIN="$(brew --prefix llvm 2>/dev/null)/bin"
      [[ -x "$LLVM_BIN/llvm-rc" ]] || { echo "缺少 llvm-rc：brew install llvm" >&2; exit 1; }
      export PATH="$LLVM_BIN:$PATH"
      bunx tauri build --target "$target" --runner cargo-xwin --bundles nsis
      cp "$DIR/src-tauri/target/$target/release/bundle/nsis/"*.exe "$OUT/"
      ;;
    *)
      echo "不支持的目标：$target" >&2
      exit 1
      ;;
  esac
done

echo "==> 产物"
ls -la "$OUT"
