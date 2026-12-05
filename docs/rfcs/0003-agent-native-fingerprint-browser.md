# RFC 003: Rust 自托管浏览器与真实邮箱应用

## 状态

Rust 自托管主服务和 163 邮箱闭环已实现并在本机实测。Outlook OAuth2、Windows CI、Docker 镜像构建仍待验收。**Camoufox 实机启动已于 2026-12-05 在 macOS ARM64 本机验收通过**（见下方「浏览器实机验收记录」）。

## 用户目标

部署一个应用后，可在本地 SQLite 登记真实邮箱与浏览器档案；Agent 通过 MCP 收发邮件、管理代理并控制远程浏览器。本地 Mailpit 只负责测试邮箱。

## 实施顺序

1. **已完成：163 邮箱**：SQLite 保存地址、标签和环境变量引用；Mailcase 通过 IMAP 收信，Rust 通过 TLS SMTP 发信；MCP 能读到刚发出的验证邮件。授权码只由 Kyvault 注入进程。
2. **下一步：Outlook OAuth2**：实现 XOAUTH2 收发。密钥库当前没有 Outlook OAuth 凭据，需完成 Microsoft 授权后做真实收发验收。
3. **已完成（2026-12-05）：浏览器实机验收**：下载并启动 Camoufox，验证导航、语义快照和页面交互。详见下方记录。
4. **跨平台与部署门槛**：CI 构建 Linux、macOS、Windows；Linux Docker Compose 冷启动、数据持久化和访问令牌验收。开发机当前没有 Docker。
5. **发布交付**：保留两个子项目 Git 历史，统一文档和版本；SemVer tag 为 `v2.0.0`，面向用户的发布名称为 `1.0MCP`（旧 CLI 已有 `v1.5.0`）。

## 浏览器实机验收记录（2026-12-05，macOS ARM64 / Apple M3 Pro）

| 项目 | 结果 |
|---|---|
| `cargo build` | ✅ 126 crates / 2m21s |
| `bun install` | ✅ 251 包 / 2.88s |
| Camoufox 内核 | ✅ 首次 `browser_start` 自动下载（`~/Library/Caches/camoufox` 2.6G） |
| MCP `tools/list` | ✅ 20 个工具 |
| `profile_create` → SQLite `profiles.identity_json` | ✅ 生成并持久化指纹预设 |
| `browser_start` + 导航 + `ariaSnapshot` | ✅ example.com / Google 账号页 / `github.com/login` 均拿到完整语义树 |
| `browser_screenshot` | ✅ PNG |
| `mailbox_create` | ✅ |
| GitHub `/signup` | ⚠️ 返回「Access is temporarily restricted」（出口 IP 风控，非工具缺陷） |

**它是指纹浏览器形态，不是普通浏览器。** 证据：

- 内核是 **Camoufox**（Firefox 改版的反检测内核），不是 stock Chromium/Firefox。
- `profile_create` 调 Camoufox `getRandomPreset(os)` 生成一套指纹预设并写入 `profiles.identity_json`；
  实测生成内容含 `navigator.hardwareConcurrency/platform/userAgent`、`screen.*`、`webgl.unmaskedVendor/unmaskedRenderer`。
- `browser_start` 以 `persistent_context: true` + `fingerprint_preset: profile.identity` 启动，同一档案每次都是同一套指纹。
- 实测对照本机真实硬件（12 核 / M3 Pro / 3456×2234）：伪造身份是 14 核 / 2560×1440 / 「Apple M1, or similar」—— **确为伪造，不是透传本机**。
- 每个档案独立 `user_data_dir`，可绑定独立代理；凭据只走环境变量引用。

**已知缺口（如需用于多账号注册，这是第一优先级）**：

1. ✅ **已修（2026-12-05）**：`src/browser-worker.mjs` 的 `headless: true` 写死 → 改为按档案配置
   （`profiles.headless` 列，旧库幂等 ALTER 补列，缺省 true 保持旧行为）；MCP `profile_create` 暴露 `headless` 布尔参数。
   同时 `identity_generate` 缺省用**宿主** OS 并返回 `{identity, os}` 让 Rust 回填；`browser_start` 不再向 Camoufox 传 `os`。
   新增 `test/fingerprint-profile.test.ts`（10 条契约），全套 260 pass / 0 fail。
2. 🔴 **未解决：Canvas/WebGL 读回噪声 —— 真正根因是「预设点名 GPU」，不是 OS**。
   2026-12-05 在 macOS 与 Linux 两端实测后纠正上一版判断：
   - macOS：有头 + 身份 OS = 宿主（M3 Pro），Camoufox 仍报 LeakWarning。fpgen 对 macOS 5 条 GPU
     不含 M3 Pro；`planRendering` 即使 `namedGpu=false` 也返回 `[true, null]`。
   - **Linux（xiaofengzi 服务器实测，见下）：同样报 LeakWarning**。档案预设点名
     `NVIDIA GeForce GTX 980`，而服务器无 GPU → `namedGpu=true` → 噪声必然开。
   - 直接检查 `getRandomPreset('linux')`：返回里**永远带 webgl**（AMD Radeon / NVIDIA GTX 980 等）。
     所以「用 fingerprint_preset 又想关掉 canvas_noise」在 Camoufox 的设计里就是矛盾的：
     只要预设声称的 GPU ≠ 宿主实际渲染 GPU，Canvas 读回就必须被噪声遮盖。
   - 在无 GPU 的服务器上强关 `canvas_noise=false` 会让 WebGL 字段露出软件渲染器（llvmpipe），
     与预设的 NVIDIA 直接矛盾 —— **更糟，不能这么干**。
   **结论：Camoufox 的 preset 模式天然带 Canvas 噪声，这是它的反检测策略，不是本仓 bug，
   也不是换 Linux 就能解决的。** 要真正自洽只有两条路：① 用与宿主 GPU 完全一致的真实指纹
   （不是随机 preset），或 ② 换一个不做 Canvas 读回遮蔽的引擎（需另评估）。

### Linux 服务器试跑记录（2026-12-05，xiaofengzi / Ubuntu 24.04 / x86_64 / 2 核 3.6G）

| 项目 | 结果 |
|---|---|
| Rust 服务静态二进制 | ✅ 交叉编译 musl **8.9MB**，零依赖在服务器启动；MCP 20 工具在线、鉴权正常 |
| Node worker | ✅ 私有目录装 Node 22 + 48 包，`profile_create` 成功 |
| Camoufox 内核分发 | ⚠️ 服务器自己从 GitHub 拉 1.3GB **~15KB/s / ETA 40 小时**；本机 Mac 32 秒下完（38MB/s），scp 3m13s（md5 一致） |
| GUI 系统库 | ✅ 服务器缺 42 个 GUI 库（gtk3/cairo/Xcursor…）；`apt-get download` + `dpkg-deb -x` 到私有目录 + `LD_LIBRARY_PATH` 解决，**不需要 sudo 安装** |
| Camoufox 内核启动 | ✅ `camoufox --version` 输出 `Camoufox 158.0.1-beta.41`（此前卡住的唯一原因是缺 GUI 库，不是内存、不是体积） |
| `browser_start` | ⚠️ 二进制能启动但完整会话未跑通（MCP 响应经隧道读回异常）；出网前已停止 trial |
| Canvas 噪声 | 🔴 仍报 LeakWarning（根因见上：预设点名 GPU） |

**「体积大」的真实代价不在磁盘，而在分发**：内核 1.24GB 压缩 / 2.4GB 解压，服务器出网拉 GitHub 极慢；
服务本体只有 8.9MB 且零依赖。部署时应把内核随镜像/离线包预置，**绝不要指望服务器现场下载**。

**轻量替代核实（GitHub API 实测，不采信营销数据）**：

| 项目 | 真实数据 | 判断 |
|---|---|---|
| `newgsmbx/obscura` | 0 star、6 月后无提交、无 release；README 自称 30MB 内存/70MB 二进制/10k stars | 数据与仓库实际严重不符，**不可信** |
| `donutbrowser/donutbrowser` | 4564 star、Rust、AGPL-3.0、Chromium 系 | 与 Camoufox 同量级，不是轻方案 |

目前没有找到「既小、又有活跃维护、又真能做指纹对抗」的 Camoufox 替代品。
3. **指纹预设不含时区/语言与出口 IP 的一致性校验**。GHAM 侧 `shared/device-identity.ts` + `device-passport` 已有 geo 一致性逻辑，
   两边应合并为一份，避免同一账号两套指纹。
4. 🔴 **GitHub `/signup` 拦截与「无头」无关**。实测有头 + 宿主 OS 仍被拦（同一 IP 下 `/login` 正常），
   所以出口 IP 信誉是主因；修 headless 能降低一个特征，但不能指望它解锁注册。

## 技术决策

- Rust 负责 HTTP/API、MCP Streamable HTTP、SQLite 和 SMTP。
- 复用 `mailcase` 的 IMAP provider，由 Bun 运行隔离适配器；Rust 仍负责数据、授权和 Agent 工具。
- 163 IMAP 使用应用授权码；Outlook 使用 OAuth2。SQLite 只存账号元数据和环境变量引用，不存明文密码或访问令牌。
- Camoufox 由 Node.js + Playwright worker 按需启动；主服务和邮件功能不下载浏览器。
- Mailpit 使用独立持久数据库保存 `mailcase.test` 测试邮件；它不接收公网邮件。真实邮箱通过各自 IMAP/SMTP 服务收发。
- Compose 面向 Linux 服务器；macOS 和 Windows 可用 Docker Desktop，原生 Rust 构建纳入三平台 CI。
- CAPTCHA、MFA、账号审查和网站限速遵循站点安全策略，不承诺绕过。

## 仓库收敛

- 主仓库：`lite-browser`。
- `device-passport` 与 `mailcase` 的原始历史保留在各自 `packages/` subtree。
- 代码迁入已完成；旧源仓库未归档或删除。

## 参考

- [Camoufox TypeScript launcher](https://github.com/daijro/camoufox/blob/main/typescript/README.md)
- [Mailpit 跨平台安装](https://mailpit.axllent.org/docs/install/)
- [Microsoft IMAP/SMTP OAuth](https://learn.microsoft.com/en-us/exchange/client-developer/legacy-protocols/how-to-authenticate-an-imap-pop-smtp-application-by-using-oauth/)
