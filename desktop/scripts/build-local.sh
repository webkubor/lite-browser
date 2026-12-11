#!/usr/bin/env bash
# 本机打包兜底：CI 额度用完或排队卡住时，在一台 Mac 上直接产出全部安装包。
# Mac 两种架构原生/交叉编译；Windows 用 cargo-xwin 交叉编译，只出 NSIS 安装包（.msi 只能在 Windows 上打）。
# 用法：build-local.sh [目标三元组 ...]，缺省打三个平台；产物统一放到 desktop/dist-local/。
# 发带签名的自动更新包：UPDATER=1 build-local.sh [目标 ...]
#   打开 createUpdaterArtifacts，把 .app.tar.gz / NSIS 更新包连同 .sig 收集到 desktop/dist-local/updater/。
#   签名私钥默认从本机凭据库 secret://cli/tauri/lite-browser-updater 读取，也可自带 TAURI_SIGNING_PRIVATE_KEY。
#   私钥只经环境变量传给 tauri，脚本不打印、不落盘。
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$DIR/dist-local"
TARGETS=("$@")
[[ ${#TARGETS[@]} -gt 0 ]] || TARGETS=(aarch64-apple-darwin x86_64-apple-darwin x86_64-pc-windows-msvc)

[[ "$(uname -s)" == "Darwin" ]] || { echo "本脚本只在 macOS 上运行" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || { echo "缺少 $1：$2" >&2; exit 1; }; }
need bun "https://bun.sh"
need rustup "https://rustup.rs"

# 基础配置里 createUpdaterArtifacts 保持 false（未配置私钥的 CI 与日常构建直接可用），
# 只有 UPDATER=1 时才用 --config 覆盖打开并注入签名私钥。
UPDATER="${UPDATER:-0}"
UPDATER_CONFIG='{"bundle":{"createUpdaterArtifacts":true}}'
if [[ "$UPDATER" == "1" ]]; then
  if [[ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ]]; then
    need ky "kyvault CLI（读取 secret://cli/tauri/lite-browser-updater）"
    TAURI_SIGNING_PRIVATE_KEY="$(ky get secret://cli/tauri/lite-browser-updater)"
  fi
  [[ -n "$TAURI_SIGNING_PRIVATE_KEY" ]] || { echo "没取到签名私钥：ky get secret://cli/tauri/lite-browser-updater" >&2; exit 1; }
  export TAURI_SIGNING_PRIVATE_KEY
  # 这把私钥的密码为空；显式导出空值，tauri 才不会在非交互终端里等密码输入
  export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
  mkdir -p "$OUT/updater"
fi

desktop_version() {
  sed -n 's/.*"version"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$DIR/src-tauri/tauri.conf.json" | head -1
}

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
      if [[ "$UPDATER" == "1" ]]; then
        # app bundle 是 .app.tar.gz 更新包的来源，UPDATER 模式下要一起打
        bunx tauri build --target "$target" --bundles app,dmg --config "$UPDATER_CONFIG"
      else
        bunx tauri build --target "$target" --bundles dmg
      fi
      cp "$DIR/src-tauri/target/$target/release/bundle/dmg/"*.dmg "$OUT/"
      if [[ "$UPDATER" == "1" ]]; then
        VER="$(desktop_version)"
        arch="${target%%-*}"
        MAC="$DIR/src-tauri/target/$target/release/bundle/macos"
        cp "$MAC/lite browser.app.tar.gz" "$OUT/updater/lite-browser_${VER}_${arch}.app.tar.gz"
        cp "$MAC/lite browser.app.tar.gz.sig" "$OUT/updater/lite-browser_${VER}_${arch}.app.tar.gz.sig"
      fi
      ;;
    x86_64-pc-windows-msvc)
      need cargo-xwin "cargo install --locked cargo-xwin"
      # Homebrew 的 llvm 是 keg-only，不在 PATH 里；资源编译需要它的 llvm-rc
      LLVM_BIN="$(brew --prefix llvm 2>/dev/null)/bin"
      [[ -x "$LLVM_BIN/llvm-rc" ]] || { echo "缺少 llvm-rc：brew install llvm" >&2; exit 1; }
      export PATH="$LLVM_BIN:$PATH"
      if [[ "$UPDATER" == "1" ]]; then
        bunx tauri build --target "$target" --runner cargo-xwin --no-bundle --config "$UPDATER_CONFIG"
      else
        bunx tauri build --target "$target" --runner cargo-xwin --no-bundle
      fi

      # 便携版总会产出：解压即用，Windows 10/11 自带 WebView2
      REL="$DIR/src-tauri/target/$target/release"
      PORTABLE="$(mktemp -d)/lite-browser"
      mkdir -p "$PORTABLE"
      cp "$REL/lite-browser-desktop.exe" "$PORTABLE/lite browser.exe"
      cp "$REL/obscura.exe" "$REL/obscura-worker.exe" "$PORTABLE/"
      (cd "$(dirname "$PORTABLE")" && rm -f "$OUT/lite-browser_windows-x64-portable.zip" && zip -qr "$OUT/lite-browser_windows-x64-portable.zip" lite-browser)

      # 安装包需要能用的 makensis；Homebrew makensis 3.13 在 Apple 芯片上编译任何含 Exch 的脚本都会 bad_alloc 崩溃，先探测再打
      if command -v makensis >/dev/null 2>&1 && nsis_ok; then
        if [[ "$UPDATER" == "1" ]]; then
          bunx tauri bundle --target "$target" --bundles nsis --config "$UPDATER_CONFIG"
        else
          bunx tauri bundle --target "$target" --bundles nsis
        fi
        cp "$REL/bundle/nsis/"*.exe "$OUT/"
        if [[ "$UPDATER" == "1" ]]; then
          VER="$(desktop_version)"
          cp "$REL/bundle/nsis/lite browser_${VER}_x64-setup.exe" "$OUT/updater/lite-browser_${VER}_x64-setup.exe"
          cp "$REL/bundle/nsis/lite browser_${VER}_x64-setup.exe.sig" "$OUT/updater/lite-browser_${VER}_x64-setup.exe.sig"
        fi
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
