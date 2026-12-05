import { mkdir } from 'node:fs/promises';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { createInterface } from 'node:readline';

// Reserve stdout for the Rust worker protocol, including during browser installation.
const writeResponse = process.stdout.write.bind(process.stdout);
process.stdout.write = process.stderr.write.bind(process.stderr);

const camoufoxPath = join(process.env.LITE_BROWSER_NODE_MODULES, 'camoufox', 'dist', 'index.js');
const { Camoufox, getRandomPreset } = await import(pathToFileURL(camoufoxPath).href);
const { OS_NAME } = await import(pathToFileURL(join(process.env.LITE_BROWSER_NODE_MODULES, 'camoufox', 'dist', 'paths.js')).href);

const sessions = new Map();
const dataHome = process.env.LITE_BROWSER_HOME;

/** Camoufox 内部用 win/mac/lin，预设与 launch 选项用 windows/macos/linux。 */
const PRESET_OS = { win: 'windows', mac: 'macos', lin: 'linux' };

async function invoke(command, args) {
  if (command === 'identity_generate') {
    // 🔴 缺省用**宿主**OS，不随机挑：Camoufox 只在「身份 OS == 宿主 OS」时才会把 WebGL
    //   声称改成宿主真实探测到的 GPU，Canvas 读回才真实自洽；否则它只能给 Canvas 加随机噪声，
    //   浏览器就读作「加固过的 Firefox」—— 正常用户不会用这种浏览器，本身就是特征。
    const os = args.os || PRESET_OS[OS_NAME];
    const identity = getRandomPreset(os || undefined);
    if (!identity) throw new Error('No Camoufox identity preset exists for this operating system.');
    return { identity, os };
  }
  if (command === 'browser_start') {
    const profile = args.profile;
    if (sessions.has(profile.id)) return snapshot(profile.id);
    await mkdir(join(dataHome, 'browser-profiles', profile.id), { recursive: true, mode: 0o700 });
    const proxy = profile.proxy ? {
      server: profile.proxy.server,
      ...(profile.proxy.usernameEnv ? { username: process.env[profile.proxy.usernameEnv] } : {}),
      ...(profile.proxy.passwordEnv ? { password: process.env[profile.proxy.passwordEnv] } : {}),
    } : undefined;
    if (profile.proxy?.usernameEnv && !proxy.username) throw new Error(`Missing proxy credential variable ${profile.proxy.usernameEnv}.`);
    if (profile.proxy?.passwordEnv && !proxy.password) throw new Error(`Missing proxy credential variable ${profile.proxy.passwordEnv}.`);
    // 🔴 headless 按档案配置，不再写死。无头残留痕迹是重反爬站点识别自动化的特征之一；
    //   macOS/Windows 直接弹真实窗口，Linux 需配合 Xvfb（Camoufox 的 headless: 'virtual'）。
    //   不传 os：让 Camoufox 按宿主推断并修正 WebGL 声称，避免「身份 OS ≠ 宿主」触发 Canvas 噪声。
    //
    //   2026-12-05 本机实测（macOS / M3 Pro）：有头 + 宿主 OS 之后 Camoufox **仍**给 Canvas 加噪声，
    //   因为 fpgen 对 macOS 只记录了 5 条 GPU（Apple M1 / 两条老 ATI Radeon / 两条 Intel HD），
    //   M3 Pro 不在表里 → planRendering 退回 [true, null]。这是 Camoufox 库的限制，不是这里的 bug：
    //   **macOS 只适合开发；要指纹自洽的生产部署必须在 Linux**（fpgen 15 条 Linux GPU 记录 + Xvfb）。
    //   另：同次实测有头模式对 GitHub /signup 仍被拦，说明「无头」不是该站拦截的主因。
    const context = await Camoufox({ persistent_context: true, user_data_dir: join(dataHome, 'browser-profiles', profile.id), headless: profile.headless !== false, ...(proxy ? { proxy } : {}), ...(profile.locale ? { locale: profile.locale } : {}), fingerprint_preset: profile.identity });
    const page = context.pages()[0] || await context.newPage();
    sessions.set(profile.id, { context, page });
    if (args.url) await page.goto(args.url, { waitUntil: 'domcontentloaded' });
    return snapshot(profile.id);
  }
  if (command === 'browser_close') {
    const session = getSession(args.profileId);
    await session.context.close(); sessions.delete(args.profileId);
    return { closed: true };
  }
  const { page } = getSession(args.profileId);
  if (command === 'browser_navigate') { await page.goto(args.url, { waitUntil: 'domcontentloaded' }); return snapshot(args.profileId); }
  if (command === 'browser_snapshot') return snapshot(args.profileId);
  if (command === 'browser_click') {
    const locator = args.role ? page.getByRole(args.role, { name: args.name, exact: args.exact ?? true }) : page.getByText(args.name, { exact: args.exact ?? true });
    await locator.click({ timeout: args.timeoutMs ?? 10000 }); return snapshot(args.profileId);
  }
  if (command === 'browser_fill') {
    const locator = args.label ? page.getByLabel(args.label, { exact: true }) : page.getByRole('textbox', { name: args.name, exact: true });
    await locator.fill(args.value, { timeout: args.timeoutMs ?? 10000 }); return snapshot(args.profileId);
  }
  if (command === 'browser_wait') {
    await page.getByText(args.text, { exact: args.exact ?? false }).waitFor({ state: args.state || 'visible', timeout: args.timeoutMs ?? 10000 });
    return snapshot(args.profileId);
  }
  if (command === 'browser_screenshot') return { image: (await page.screenshot({ type: 'png' })).toString('base64') };
  throw new Error(`Unknown browser command: ${command}`);
}

function getSession(profileId) {
  const session = sessions.get(profileId);
  if (!session) throw new Error('Browser profile is not running.');
  return session;
}

async function snapshot(profileId) {
  const { page } = getSession(profileId);
  return { url: page.url(), title: await page.title(), tree: await page.locator('body').ariaSnapshot() };
}

let pending = Promise.resolve();
for await (const line of createInterface({ input: process.stdin })) {
  pending = pending.then(async () => {
    let request;
    try {
      request = JSON.parse(line);
      const result = await invoke(request.command, request.args || {});
      writeResponse(`${JSON.stringify({ id: request.id, result })}\n`);
    } catch (error) {
      writeResponse(`${JSON.stringify({ id: request?.id, error: error.message })}\n`);
    }
  });
}
await pending;
