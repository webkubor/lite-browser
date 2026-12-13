#!/usr/bin/env bash
# 模拟 App 的更新检查：拉线上更新清单 → 逐平台下载清单指向的包 → 用 tauri.conf.json 里的公钥验签。
# 发版后跑一次，各平台都输出 VALID 才算更新通道是通的；任一平台不过，脚本以非零退出。
# 用法：verify-live-update.sh [清单地址]，缺省取 main 分支的 updater/latest.json。
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MANIFEST_URL="${1:-https://raw.githubusercontent.com/webkubor/lite-browser/main/updater/latest.json}"
CFG_PUB="$(grep -o '"pubkey": *"[^"]*"' "$DIR/../src-tauri/tauri.conf.json" | sed -E 's/.*"([^"]*)"$/\1/')"
SIGCHECK="$DIR/sigcheck/target/release/sigcheck"
# 验签程序与 updater 插件用同一个 minisign-verify，首次运行时编译
cargo build --release -q --manifest-path "$DIR/sigcheck/Cargo.toml"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
echo "manifest: $MANIFEST_URL"
curl -fsSL -o "$WORK/latest.json" -w "http=%{http_code} bytes=%{size_download}\n" "$MANIFEST_URL"

# 把清单拆成「平台 地址」下载清单，签名逐平台落成 .sig
node - "$WORK" <<'JS'
const fs = require('node:fs'), path = require('node:path');
const work = process.argv[2];
const m = JSON.parse(fs.readFileSync(path.join(work, 'latest.json'), 'utf8'));
console.log(`version=${m.version} pub_date=${m.pub_date} platforms=${Object.keys(m.platforms).join(',')}`);
fs.writeFileSync(path.join(work, 'list.txt'), Object.entries(m.platforms).map(([p, v]) => `${p} ${v.url}`).join('\n') + '\n');
for (const [p, v] of Object.entries(m.platforms)) fs.writeFileSync(path.join(work, p + '.sig'), v.signature.trim() + '\n');
JS

status=0
while read -r platform url; do
  file="$WORK/$platform.bin"
  curl -fsSL -o "$file" -w "$platform: http=%{http_code} bytes=%{size_download}\n" "$url"
  if "$SIGCHECK" "$file" "$WORK/$platform.sig" "$CFG_PUB" | sed "s/^/  $platform /"; then :; else status=1; fi
done < "$WORK/list.txt"
exit $status
