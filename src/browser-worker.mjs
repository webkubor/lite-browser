import { mkdir } from 'node:fs/promises';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { createInterface } from 'node:readline';

// Reserve stdout for the Rust worker protocol, including during browser installation.
const writeResponse = process.stdout.write.bind(process.stdout);
process.stdout.write = process.stderr.write.bind(process.stderr);

const camoufoxPath = join(process.env.LITE_BROWSER_NODE_MODULES, 'camoufox', 'dist', 'index.js');
const { Camoufox, getRandomPreset } = await import(pathToFileURL(camoufoxPath).href);

const sessions = new Map();
const dataHome = process.env.LITE_BROWSER_HOME;

async function invoke(command, args) {
  if (command === 'identity_generate') {
    const identity = getRandomPreset(args.os || undefined);
    if (!identity) throw new Error('No Camoufox identity preset exists for this operating system.');
    return identity;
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
    const context = await Camoufox({ persistent_context: true, user_data_dir: join(dataHome, 'browser-profiles', profile.id), headless: true, ...(proxy ? { proxy } : {}), ...(profile.os ? { os: profile.os } : {}), ...(profile.locale ? { locale: profile.locale } : {}), fingerprint_preset: profile.identity });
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
