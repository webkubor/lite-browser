import { describe, it, expect } from 'bun:test';
import { readFileSync } from 'node:fs';

/**
 * 指纹浏览器形态的契约（2026-12-05，GitHub issue #1）。
 *
 * 为什么用「读源码断言」而不是起浏览器：browser-worker.mjs 是顶层 await + 读 stdin 的
 * 常驻脚本，import 即启动；真起 Camoufox 要下载 1.3G 内核，不能进单测。
 * singleton-lock.test.ts 已有同款先例。这里钉的是三条会被无声改回去的约束：
 *
 *  1. headless 不许写死 —— 无头残留是重反爬站点识别自动化的特征，必须按档案可配。
 *  2. browser_start 不许再传 os —— Camoufox 只在「身份 OS == 宿主 OS」时才把 WebGL
 *     声称改成宿主真实 GPU；显式传预设随机出的 OS 会让 Canvas 读回被迫加噪声，
 *     浏览器读作「加固过的 Firefox」，本身就是特征。
 *  3. identity_generate 缺省用宿主 OS，且返回 {identity, os} 让 Rust 回填档案记录。
 */
const worker = readFileSync(new URL('../src/browser-worker.mjs', import.meta.url), 'utf8');
const store = readFileSync(new URL('../rust/store.rs', import.meta.url), 'utf8');
const server = readFileSync(new URL('../rust/server.rs', import.meta.url), 'utf8');

describe('browser-worker：headless 按档案可配', () => {
  it('Camoufox 启动参数里 headless 来自 profile，不是常量 true', () => {
    const launchLine = worker.split('\n').find((l) => l.includes('const context = await Camoufox('));
    expect(launchLine).toBeDefined();
    expect(launchLine).toContain('headless: profile.headless !== false');
    expect(launchLine).not.toMatch(/headless:\s*true/);
  });
});

describe('browser-worker：身份 OS 与宿主一致', () => {
  it('browser_start 不再向 Camoufox 传 os（交给宿主推断）', () => {
    const launchLine = worker.split('\n').find((l) => l.includes('const context = await Camoufox('));
    expect(launchLine).toBeDefined();
    expect(launchLine).not.toMatch(/\.\.\.\(profile\.os \? \{\s*os:/);
    expect(launchLine).not.toMatch(/,\s*os:\s*profile\.os/);
  });

  it('identity_generate 缺省用宿主 OS，而不是随机挑一个', () => {
    expect(worker).toContain("PRESET_OS[OS_NAME]");
    expect(worker).toContain("args.os || PRESET_OS[OS_NAME]");
  });

  it('Camoufox 内部 win/mac/lin 映射到预设用的 windows/macos/linux', () => {
    expect(worker).toContain("{ win: 'windows', mac: 'macos', lin: 'linux' }");
  });

  it('identity_generate 返回 {identity, os}，Rust 侧据此回填档案 os', () => {
    expect(worker).toContain('return { identity, os };');
    expect(server).toContain('generated["identity"].clone()');
    expect(server).toContain('generated["os"].as_str().map(str::to_owned).or(input.os)');
  });
});

describe('profiles.headless：存库与迁移', () => {
  it('建表语句带 headless 列且默认 1（旧行为）', () => {
    expect(store).toMatch(/headless INTEGER NOT NULL DEFAULT 1/);
  });

  it('老库补列：ALTER 幂等，只吞 duplicate column', () => {
    expect(store).toContain('ALTER TABLE profiles ADD COLUMN headless INTEGER NOT NULL DEFAULT 1;');
    expect(store).toContain('duplicate column');
    // 不能把别的错误也吞掉。Rust 写法是 `if !msg.contains(..) {`（if 后无括号）。
    expect(store).toMatch(/if !msg\.contains\("duplicate column"\)\s*\{\s*return Err\(e\);/);
  });

  it('两处 INSERT 都写 headless', () => {
    const inserts = server.match(/INSERT INTO profiles\([^)]*\)/g) ?? [];
    expect(inserts.length).toBe(2);
    for (const sql of inserts) expect(sql).toContain('headless');
  });

  it('profile_config / HTTP 列表 / MCP 列表三处都读出 headless', () => {
    expect(server.match(/p\.headless FROM profiles/g)?.length).toBe(3);
    expect(server.match(/"headless":r\.get::<_,i64>\(\d\)\? != 0/g)?.length).toBe(3);
  });

  it('MCP profile_create 的 schema 暴露 headless 布尔参数', () => {
    expect(server).toContain('"headless":{"type":"boolean"}');
    expect(server).toContain('headless: args["headless"].as_bool()');
  });
});
