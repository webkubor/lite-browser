#!/usr/bin/env bun
// 生成 tauri-plugin-updater 用的 latest.json，格式同 kyvault：version / notes / pub_date / platforms。
// 用法（先 UPDATER=1 bash build-local.sh 打出带 .sig 的更新包）：
//   bun desktop/scripts/gen-latest-json.js -v 0.2.0 -t desktop-v0.2.0 -n "更新说明" \
//     [-d "2026-12-11T12:00:00Z"] [-o desktop/dist-local/updater/latest.json]
// 产物目录缺省 desktop/dist-local/updater/，各平台按命名约定找产物并读同名 .sig；
// 只有产物和 .sig 都在的平台才会写进 platforms，产物 URL 指向 Release tag 下载地址（空格转 %20）。
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO_RELEASES = 'https://github.com/webkubor/lite-browser/releases/download';
const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));

function fail(message) {
  console.error(message);
  process.exit(1);
}

function parseArgs(argv) {
  const args = { dir: join(SCRIPT_DIR, '..', 'dist-local', 'updater'), out: null };
  for (let i = 0; i < argv.length; i += 2) {
    const key = argv[i];
    const value = argv[i + 1];
    if (value === undefined) fail(`参数 ${key} 缺少值`);
    switch (key) {
      case '-v': args.version = value; break;
      case '-n': args.notes = value; break;
      case '-d': args.date = value; break;
      case '-t': args.tag = value; break;
      case '-o': args.out = resolve(value); break;
      case '--dir': args.dir = resolve(value); break;
      default: fail(`不认识的参数：${key}（支持 -v -n -d -t -o --dir）`);
    }
  }
  if (!args.version) fail('缺少 -v <版本号>');
  if (!args.tag) fail('缺少 -t <Release tag>，例如 desktop-v0.2.0');
  args.notes ??= '';
  args.date ??= new Date().toISOString();
  return args;
}

function main() {
  const { version, notes, date, tag, dir, out } = parseArgs(process.argv.slice(2));
  let files;
  try {
    files = new Set(readdirSync(dir));
  } catch {
    fail(`产物目录不存在：${dir}（先 UPDATER=1 bash desktop/scripts/build-local.sh 打包）`);
  }
  const candidates = {
    'darwin-aarch64': `lite-browser_${version}_aarch64.app.tar.gz`,
    'darwin-x86_64': `lite-browser_${version}_x86_64.app.tar.gz`,
    'windows-x86_64': `lite-browser_${version}_x64-setup.exe`,
  };
  const platforms = {};
  for (const [platform, file] of Object.entries(candidates)) {
    const sigFile = `${file}.sig`;
    if (!files.has(file) || !files.has(sigFile)) {
      console.error(`跳过 ${platform}：缺 ${file} 或 ${sigFile}`);
      continue;
    }
    const signature = readFileSync(join(dir, sigFile), 'utf8').trim();
    if (!signature) fail(`${sigFile} 是空的，签名构建有问题，不要发布`);
    platforms[platform] = {
      signature,
      url: `${REPO_RELEASES}/${tag}/${encodeURIComponent(file)}`,
    };
  }
  if (Object.keys(platforms).length === 0) {
    fail('一个平台的产物都没找到，检查产物目录和版本号');
  }
  const manifest = { version, notes, pub_date: date, platforms };
  const text = `${JSON.stringify(manifest, null, 2)}\n`;
  if (out) {
    writeFileSync(out, text);
    console.log(`已写出 ${out}`);
  } else {
    process.stdout.write(text);
  }
}

main();
