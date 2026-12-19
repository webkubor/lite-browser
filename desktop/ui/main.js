const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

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

// ---- 对话框开关 ----
document.querySelectorAll('dialog .close').forEach((btn) => {
  btn.addEventListener('click', () => {
    const dialog = btn.closest('dialog');
    // 安装进行中不让关关于对话框，避免错过重启提示（cancel 事件只管 Esc，按钮要单独拦）
    if (dialog.id === 'about-dialog' && updateInstalling) return;
    dialog.close();
  });
});
$('open-about').addEventListener('click', () => { $('about-dialog').showModal(); });
$('open-feedback').addEventListener('click', () => {
  $('feedback-status').textContent = '';
  $('feedback-dialog').showModal();
  void renderReceipts();
});
// 安装进行中不允许关掉关于对话框，避免错过重启提示
$('about-dialog').addEventListener('cancel', (ev) => { if (updateInstalling) ev.preventDefault(); });

// ---- 关于 / 自动更新 ----
const RESUME_CHECK_INTERVAL_MS = 30 * 60 * 1000; // 窗口回前台时，距上次检查超过 30 分钟才再查
let availableUpdate = null;
let updateChecking = false;
let updateInstalling = false;
let lastUpdateCheckAt = 0;

const setUpdateStatus = (text) => { $('update-status').textContent = text || ''; };

function paintUpdate() {
  const has = Boolean(availableUpdate?.version);
  $('update-detail').hidden = !has;
  $('install-update').hidden = !has;
  $('install-update').disabled = updateInstalling;
  $('check-update').disabled = updateInstalling;
  if (has) {
    $('update-version').textContent = `新版本 v${availableUpdate.version}`;
    $('update-notes').textContent = availableUpdate.notes || '（这次更新没有写说明）';
  }
}

async function checkUpdate(manual = false) {
  if (updateChecking || updateInstalling) return;
  if (!manual && Date.now() - lastUpdateCheckAt < RESUME_CHECK_INTERVAL_MS) return;
  lastUpdateCheckAt = Date.now();
  updateChecking = true;
  if (manual) setUpdateStatus('正在检查更新…');
  try {
    const result = await invoke('check_update');
    availableUpdate = result;
    paintUpdate();
    if (manual) setUpdateStatus(result ? `发现新版本 v${result.version}` : '已是最新版本');
  } catch (e) {
    // 后台静默检查失败不打扰用户；手动检查才给一句可读的原因
    if (manual) setUpdateStatus(`检查失败：${e}`);
  } finally {
    updateChecking = false;
  }
}

$('check-update').addEventListener('click', () => checkUpdate(true));

$('install-update').addEventListener('click', async () => {
  if (!availableUpdate?.version || updateInstalling) return;
  const target = availableUpdate.version;
  if (!window.confirm(`将下载并安装 v${target}，安装完成后会自动重启，继续吗？`)) return;
  updateInstalling = true;
  paintUpdate();
  const bar = $('update-progress');
  bar.hidden = false;
  bar.removeAttribute('value');
  setUpdateStatus('正在下载…');
  try {
    await invoke('install_update', { expectedVersion: target });
  } catch (e) {
    updateInstalling = false;
    bar.hidden = true;
    paintUpdate();
    setUpdateStatus(String(e) === 'version_changed' ? '新版本有变化，请重新检查更新' : `更新失败：${e}`);
  }
});

listen('update-progress', (event) => {
  const { phase, version, downloaded, total } = event.payload || {};
  if (version !== availableUpdate?.version) return;
  const bar = $('update-progress');
  if (phase === 'downloading') {
    bar.hidden = false;
    if (total > 0) bar.value = Math.min(100, Math.floor((downloaded / total) * 100));
    setUpdateStatus(total > 0 ? `正在下载… ${Math.floor((downloaded / total) * 100)}%` : '正在下载…');
  } else if (phase === 'installing') {
    setUpdateStatus('正在安装…');
  } else if (phase === 'installed') {
    bar.hidden = true;
    setUpdateStatus('安装完成，即将重启…');
  }
}).catch(() => {});

// 启动静默检查一次；窗口回到前台按间隔再查；失败一律静默
const checkOnResume = () => { if (!document.hidden) void checkUpdate(false); };
window.addEventListener('focus', checkOnResume);
document.addEventListener('visibilitychange', checkOnResume);
void checkUpdate(false);

// ---- 应用内反馈 ----
const FEEDBACK_RECEIPTS_KEY = 'lite_browser_feedback_receipts';

$('feedback-form').addEventListener('submit', async (ev) => {
  ev.preventDefault();
  const button = $('feedback-submit');
  button.disabled = true;
  $('feedback-status').textContent = '正在提交…';
  const title = $('feedback-title-input').value;
  const traceId = `LB-${Math.random().toString(36).slice(2, 8).toUpperCase()}`;
  const envNote = [
    `Trace ID: ${traceId}`,
    `环境: ${navigator.platform || 'unknown'} / ${navigator.language || ''}`,
    `窗口: ${window.innerWidth}x${window.innerHeight}`,
  ].join('\n');
  try {
    const res = await invoke('submit_product_feedback', {
      kind: $('feedback-kind').value,
      title: `[${traceId}] ${title}`,
      body: `${$('feedback-body').value}\n\n--- 环境诊断 ---\n${envNote}`,
      contact: $('feedback-contact').value || null,
    });
    const seq = res?.item?.seq;
    const receipt = res?.receipt_token;
    if (seq && receipt) {
      // 回执留本地，之后可以凭它查官方回复
      let saved;
      try { saved = JSON.parse(localStorage.getItem(FEEDBACK_RECEIPTS_KEY) || '[]'); } catch { saved = []; }
      saved.unshift({ seq, receipt_token: receipt, title, createdAt: new Date().toISOString() });
      localStorage.setItem(FEEDBACK_RECEIPTS_KEY, JSON.stringify(saved.slice(0, 20)));
    }
    $('feedback-status').textContent = seq ? `已提交（${traceId} · 单号 #${seq}），感谢反馈！` : `已提交（${traceId}），感谢反馈！`;
    ev.target.reset();
  } catch (e) {
    $('feedback-status').textContent = `提交失败：${e}`;
  } finally {
    button.disabled = false;
  }
});

// ---- 我提过的反馈：凭本地回执查处理进度和官方回复 ----
const RECEIPT_STATUS_LABEL = { open: '待处理', in_progress: '处理中', resolved: '已解决', closed: '已关闭' };
const RECEIPT_SHOW_MAX = 5;

function loadReceipts() {
  try {
    const saved = JSON.parse(localStorage.getItem(FEEDBACK_RECEIPTS_KEY) || '[]');
    return Array.isArray(saved) ? saved : [];
  } catch {
    return [];
  }
}

async function renderReceipts() {
  const receipts = loadReceipts().slice(0, RECEIPT_SHOW_MAX);
  const list = $('feedback-receipts');
  $('feedback-mine').hidden = receipts.length === 0;
  list.innerHTML = receipts.map((r, i) => `
    <li data-i="${i}">
      <span>#${esc(r.seq)} ${esc(r.title || '（无标题）')}</span>
      <span class="receipt-status">查询中…</span>
    </li>`).join('');
  await Promise.all(receipts.map(async (r, i) => {
    const row = list.querySelector(`li[data-i="${i}"]`);
    const status = row.querySelector('.receipt-status');
    try {
      const res = await invoke('check_feedback_receipt', { seq: r.seq, receiptToken: r.receipt_token });
      const item = res?.item || {};
      status.textContent = RECEIPT_STATUS_LABEL[item.status] || item.status || '已受理';
      if (item.resolution_reply) {
        const reply = document.createElement('p');
        reply.className = 'receipt-reply';
        reply.textContent = item.resolution_reply;
        row.appendChild(reply);
      }
    } catch {
      status.textContent = '暂时查不到进度';
    }
  }));
}

loadService().catch((e) => { $('service').textContent = String(e); });
window.__TAURI__.app.getVersion().then((v) => { $('about-version').textContent = `v${v}`; }).catch(() => {});
refresh();
let refreshing = false;
setInterval(async () => {
  if (refreshing || document.hidden) return;
  refreshing = true;
  try { await refresh(); } finally { refreshing = false; }
}, 3000);
document.addEventListener('visibilitychange', () => { if (!document.hidden) refresh(); });
