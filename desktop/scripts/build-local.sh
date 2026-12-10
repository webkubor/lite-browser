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

nsis_ok() {
  local t
  t="$(mktemp -d)"
  printf 'OutFile "%s/t.exe"\nSection\nPush 1\nExch\nPop $0\nSectionEnd\n' "$t" > "$t/probe.nsi"
  makensis -V1 "$t/probe.nsi" >/dev/null 2>&1
  local rc=$?
  rm -rf "$t"
  return $rc
}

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
      need cargo-xwin "cargo install --locked cargo-xwin"
      # Homebrew 的 llvm 是 keg-only，不在 PATH 里；资源编译需要它的 llvm-rc
      LLVM_BIN="$(brew --prefix llvm 2>/dev/null)/bin"
      [[ -x "$LLVM_BIN/llvm-rc" ]] || { echo "缺少 llvm-rc：brew install llvm" >&2; exit 1; }
      export PATH="$LLVM_BIN:$PATH"
      bunx tauri build --target "$target" --runner cargo-xwin --no-bundle

      # 便携版总会产出：解压即用，Windows 10/11 自带 WebView2
      REL="$DIR/src-tauri/target/$target/release"
      PORTABLE="$(mktemp -d)/lite-browser"
      mkdir -p "$PORTABLE"
      cp "$REL/lite-browser-desktop.exe" "$PORTABLE/lite browser.exe"
      cp "$REL/obscura.exe" "$REL/obscura-worker.exe" "$PORTABLE/"
      (cd "$(dirname "$PORTABLE")" && rm -f "$OUT/lite-browser_windows-x64-portable.zip" && zip -qr "$OUT/lite-browser_windows-x64-portable.zip" lite-browser)

      # 安装包需要能用的 makensis；Homebrew makensis 3.13 在 Apple 芯片上编译任何含 Exch 的脚本都会 bad_alloc 崩溃，先探测再打
      if command -v makensis >/dev/null 2>&1 && nsis_ok; then
        bunx tauri bundle --target "$target" --bundles nsis
        cp "$REL/bundle/nsis/"*.exe "$OUT/"
      else
        echo "警告：本机 makensis 不可用，跳过 Windows 安装包，只产出便携版 zip" >&2
      fi
      ;;
    *)
      echo "不支持的目标：$target" >&2
      exit 1
      ;;
  esac
done

echo "==> 产物"
ls -la "$OUT"
