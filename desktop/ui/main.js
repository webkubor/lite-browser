const { invoke } = window.__TAURI__.core;

const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const maskProxy = (p) => (p ? p.replace(/\/\/[^@/]+@/, '//***@') : '直连');

async function loadService() {
  const info = await invoke('service_info');
  const missing = info.engines.filter((e) => !e.installed).map((e) => e.kind);
  for (const kind of missing) {
    const opt = document.querySelector(`select[name=kind] option[value=${kind}]`);
    if (opt) { opt.disabled = true; opt.textContent += '（本平台不可用）'; }
  }
  $('service').innerHTML =
    `服务 <code>${esc(info.url)}</code> · MCP <code>${esc(info.mcp)}</code>`;
}

async function refresh() {
  const list = await invoke('engine_list');
  const body = $('engines');
  if (!list.length) {
    body.innerHTML = '<tr><td colspan="7" class="empty">还没有运行中的档案</td></tr>';
    return;
  }
  body.innerHTML = list.map((e) => `
    <tr class="${e.alive ? '' : 'dead'}">
      <td>${esc(e.profile)}</td>
      <td>${esc(e.kind)}</td>
      <td title="${esc(maskProxy(e.proxy))}">${esc(e.exit_country || maskProxy(e.proxy))}</td>
      <td>${esc(e.timezone || '宿主')}</td>
      <td><code>${esc(e.cdp_url)}</code></td>
      <td>${e.alive ? (e.rss_kb ? `${Math.round(e.rss_kb / 1024)} MB` : '—') : '已退出'}</td>
      <td><button data-stop="${esc(e.id)}">停止</button></td>
    </tr>`).join('');
}

$('start').addEventListener('submit', async (ev) => {
  ev.preventDefault();
  const form = new FormData(ev.target);
  const button = ev.target.querySelector('button');
  $('error').textContent = '';
  button.disabled = true;
  button.textContent = '启动中…';
  try {
    await invoke('engine_start', {
      request: {
        kind: form.get('kind'),
        profile: form.get('profile'),
        proxy: form.get('proxy') || null,
        timezone: form.get('timezone') || null,
      },
    });
    ev.target.reset();
    await refresh();
  } catch (e) {
    $('error').textContent = String(e);
  } finally {
    button.disabled = false;
    button.textContent = '启动';
  }
});

$('engines').addEventListener('click', async (ev) => {
  const id = ev.target.dataset?.stop;
  if (!id) return;
  try {
    await invoke('engine_stop', { id });
  } catch (e) {
    $('error').textContent = String(e);
  }
  await refresh();
});

loadService().catch((e) => { $('service').textContent = String(e); });
refresh();
setInterval(refresh, 3000);
