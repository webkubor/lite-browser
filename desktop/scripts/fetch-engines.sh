#!/usr/bin/env bash
# 下载并校验桌面版打包的轻内核，放到 Tauri externalBin 要求的 binaries/<名字>-<目标三元组>[.exe]。
# 内核文件不进仓库；版本和校验值只在这里维护，升级时一起改。
# 用法：fetch-engines.sh [目标三元组]，缺省取本机 rustc 的 host。
set -euo pipefail

OBSCURA_VERSION="v0.2.8"
LIGHTPANDA_VERSION="1.0.7"

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="$DIR/src-tauri/binaries"
CACHE_DIR="$DIR/.cache"
mkdir -p "$BIN_DIR" "$CACHE_DIR"

TRIPLE="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
EXT=""
LIGHTPANDA_ASSET=""
case "$TRIPLE" in
  aarch64-apple-darwin)
    OBSCURA_ASSET="obscura-aarch64-macos-stealth.tar.gz"
    OBSCURA_SHA="4ca40ef7bf9aac3b24646bc10f4e27df942bf269a2e7918e8ecf3ec9c84ed64b"
    LIGHTPANDA_ASSET="lightpanda-aarch64-macos"
    LIGHTPANDA_SHA="5dd68481f143d373bde21e1d7c567b39e36d962ed8acddf95f6992cfceafbbbc"
    ;;
  x86_64-apple-darwin)
    OBSCURA_ASSET="obscura-x86_64-macos-stealth.tar.gz"
    OBSCURA_SHA="2dd3e73023e6ecc94b5130834a0c06ee364c13ce8f46aea658ef325c3c8f3800"
    LIGHTPANDA_ASSET="lightpanda-x86_64-macos"
    LIGHTPANDA_SHA="05ba7d318741790d641da23f942c8e1ed8ddf5e4e4c29888584d39d6c2e4877c"
    ;;
  x86_64-pc-windows-msvc)
    # Lightpanda 没有原生 Windows 版本，Windows 上的只读档案也用 Obscura
    OBSCURA_ASSET="obscura-x86_64-windows-stealth.zip"
    OBSCURA_SHA="3943fb58ec44705a11049dc2366fec8b634edc4405b3a3970f060b45cd9137c7"
    EXT=".exe"
    ;;
  *)
    echo "暂不支持 $TRIPLE：先在 RFC 004 登记对应平台的内核包和校验值" >&2
    exit 1
    ;;
esac

sha_ok() { # <sha256> <file>
  local actual
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$2" | cut -d' ' -f1)"
  else
    actual="$(shasum -a 256 "$2" | cut -d' ' -f1)"
  fi
  [[ "$actual" == "$1" ]]
}

fetch() { # <url> <file> <sha256>
  local url="$1" file="$CACHE_DIR/$2" sha="$3"
  if [[ -f "$file" ]] && sha_ok "$sha" "$file"; then
    echo "已缓存 $2"
    return
  fi
  echo "下载 $2 …"
  curl -fsSL --retry 5 --retry-all-errors --retry-delay 2 -o "$file.part" "$url" || curl -fsSL --http1.1 --retry 3 --retry-all-errors -o "$file.part" "$url"
  mv "$file.part" "$file"
  sha_ok "$sha" "$file" || { echo "校验失败：$2" >&2; rm -f "$file"; exit 1; }
}

fetch "https://github.com/h4ckf0r0day/obscura/releases/download/$OBSCURA_VERSION/$OBSCURA_ASSET" "$OBSCURA_ASSET" "$OBSCURA_SHA"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
winpath() { cygpath -w "$1" 2>/dev/null || printf '%s' "$1"; }
case "$OBSCURA_ASSET" in
  *.zip)
    # Windows runner 的 Git Bash 不一定带 unzip（2026-12-11 的 windows-2025 镜像就没有），
    # 它自带的 tar 又是 GNU 版、解不了 zip，所以退到 PowerShell 解压。
    if command -v unzip >/dev/null 2>&1; then
      unzip -q "$CACHE_DIR/$OBSCURA_ASSET" -d "$TMP"
    else
      powershell.exe -NoProfile -NonInteractive -Command \
        "Expand-Archive -LiteralPath '$(winpath "$CACHE_DIR/$OBSCURA_ASSET")' -DestinationPath '$(winpath "$TMP")'"
    fi
    ;;
  *) tar xzf "$CACHE_DIR/$OBSCURA_ASSET" -C "$TMP" ;;
esac
for name in obscura obscura-worker; do
  src="$(find "$TMP" -type f -name "$name$EXT" | head -1)"
  [[ -n "$src" ]] || { echo "压缩包里没有 $name$EXT" >&2; exit 1; }
  install -m 0755 "$src" "$BIN_DIR/$name-$TRIPLE$EXT"
done

if [[ -n "$LIGHTPANDA_ASSET" ]]; then
  fetch "https://github.com/lightpanda-io/browser/releases/download/$LIGHTPANDA_VERSION/$LIGHTPANDA_ASSET" "$LIGHTPANDA_ASSET" "$LIGHTPANDA_SHA"
  install -m 0755 "$CACHE_DIR/$LIGHTPANDA_ASSET" "$BIN_DIR/lightpanda-$TRIPLE"
fi

if [[ "$(uname -s)" == "Darwin" ]]; then
  xattr -c "$BIN_DIR"/*-"$TRIPLE" 2>/dev/null || true
fi
ls -la "$BIN_DIR"
