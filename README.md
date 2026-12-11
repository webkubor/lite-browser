# lite-browser

`lite-browser` 是可自托管的 Agent 浏览器与本地邮箱应用：Rust 主服务、SQLite 数据库、Mailpit 本地邮件服务；Agent 通过 MCP 使用邮箱和远程浏览器档案。

## 桌面版（预览）

`desktop/` 是 Tauri 2 桌面应用：App 启动时在进程内拉起 lite-browser 服务（`http://127.0.0.1:8797`，MCP 入口 `/mcp`），再按档案启动轻内核。一个档案对应一个进程、一个代理，时区跟随代理出口，默认不带 Chromium；空闲档案实测占 16–22MB 内存。

官网与下载见 <https://webkubor.github.io/lite-browser/>，安装包在 [GitHub Releases](https://github.com/webkubor/lite-browser/releases)：macOS Apple 芯片 / Intel 的 `.dmg`，Windows x64 的 `.exe`（NSIS）与 `.msi`。应用内有「反馈」入口和自动更新。

目前是预览版，安装包没有做开发者签名与公证：macOS 第一次打开要右键选「打开」，Windows 会弹 SmartScreen 提示。构建、埋点与更新发布流程见 [desktop/README.md](desktop/README.md)。

## 快速部署

```sh
cp .env.example .env
# 把 LITE_BROWSER_API_TOKEN 改成随机长令牌
docker compose up -d --build
```

本机打开 `http://127.0.0.1:8787`。Compose 默认只监听回环地址；服务器远程访问请配置 HTTPS 反向代理，再转发到 `127.0.0.1:8787`。`.env` 中令牌用于网页和 MCP 的访问验证。应用数据保存在 `./data`，邮件正文保存在 `./mailpit-data`；重启容器后仍保留。

## 平台支持

**服务与控制面**：Linux AMD64/ARM64 通过 Docker Compose 运行；macOS / Windows 可用 Docker Desktop 起同一套服务，也可从源码运行 Rust 服务。`.github/workflows/build.yml` 在 Ubuntu / macOS / Windows 三平台做 **编译级验证**（`cargo fmt --check`、`cargo check`、`bun run build`、worker 语法检查），Docker 镜像构建在 Ubuntu 验证。原生运行还需 Node.js 22+、Bun 1.4+、Mailpit。

**浏览器内核（Camoufox）按当前主机平台下载**，首次启动浏览器档案时才下载；邮箱功能不依赖它。首次启动 macOS ARM64 内核约 1.3GB，本机实测缓存目录 2.6G。

| 平台 | Rust 服务 / MCP / 邮箱 | 浏览器档案 | 指纹自洽（Canvas/WebGL 读回无噪声） |
|---|---|---|---|
| Linux（Docker / 原生） | ✅ 静态二进制 8.9MB 实测零依赖启动，MCP 20 工具在线 | ⚠️ 内核 1.24GB 需预置（服务器现场拉 GitHub 约 15KB/s）；缺 GUI 库需预先安装 | 🔴 **同样有噪声**：预设点名 GPU 而服务器无 GPU；换 Linux 不解决 |
| macOS | ✅ CI 构建验证 + 本机实测跑通 | ✅ 本机实测（2026-12-05） | ⚠️ **本机无解**：fpgen 对 macOS 只记录了 M1 / 几款老 Intel-Radeon 等 5 条 GPU，**M3 Pro 不在表里**，Camoufox 必然加 Canvas/WebGL 噪声。macOS 只适合开发 |
| Windows | ✅ CI 构建验证 | ⚠️ 内核可下载但未做真机启动验收 | ⚠️ 未实测（同 fpgen GPU 记录问题需按机器核对） |

> 「CI 验证」只表示能编译、能打包，**不表示浏览器真机启动过**。浏览器实机验收：macOS ARM64（本机）与 Linux x86_64（xiaofengzi 服务器，2026-12-05）均跑通二进制；Windows 未实测。
>
> 🔴 **Canvas 噪声是 Camoufox preset 模式的固有行为**（预设声称的 GPU 与宿主不符时必须遮盖 Canvas 读回），macOS 与 Linux 都实测复现，**换平台不解决**。强行 `canvas_noise=false` 会露出 software renderer，与预设矛盾。详见 [RFC 003 已知缺口第 2 条](docs/rfcs/0003-agent-native-fingerprint-browser.md)。

### headless 与指纹档案

浏览器档案支持 `headless` 参数：缺省 `true` 保持无头；传 `false` 在宿主上弹真实窗口（macOS/Windows 直接可用，Linux 配 Xvfb）。档案的指纹身份在 `profile_create` 时生成并持久化到 SQLite，**缺省使用宿主 OS**，不会随机挑一个和系统不符的身份。详见 [RFC 003 已知缺口](docs/rfcs/0003-agent-native-fingerprint-browser.md)。

![lite-browser 控制台](assets/lite-browser-console.png)

首次启动 Rust 服务不会下载浏览器。第一次启动某个浏览器档案时，Node.js 驱动会下载匹配的 Camoufox 浏览器内核到持久数据卷；目前 macOS ARM64 构建约 1.3GB，本机实测缓存目录 2.6G。没有启动浏览器时，邮箱服务可独立使用。

## 本地邮箱

控制台或 MCP 可注册本地测试邮箱地址。邮件通过私有 Docker 网络中的 Mailpit SMTP 接收和发送，并可从应用控制台读取。地址默认使用 `mailcase.test`，通过 `LITE_BROWSER_MAIL_DOMAIN` 修改。

这是本地测试收件箱，默认不接收公网邮件，也不向公网投递。

## 真实邮箱账号

首批支持接入已有的 163 邮箱。应用会在 SQLite 保存地址、账号标签和密钥环境变量引用；授权码不写入数据库。服务进程通过 `MAILCASE_IMAP_PASSWORD` 读取 163 邮箱授权码，MCP 提供 `email_account_add`、`email_account_list`、`email_account_messages` 和 `email_account_send`。Outlook.com 使用 Microsoft OAuth 授权，步骤见 [Outlook 接入与自发自收](docs/outlook-mail.md)。

本机启动时可通过 Kyvault 注入授权码：

启动服务时，把密钥库中的 163 邮箱授权码注入 `MAILCASE_IMAP_PASSWORD` 环境变量。

Docker 部署时把 `MAILCASE_IMAP_PASSWORD` 配置到仅服务进程可读的环境或 Secret，并将 `.env` 权限设为 `0600`。

## Agent 接入

服务提供 MCP Streamable HTTP 入口：`https://你的域名/mcp`（本机直连为 `http://127.0.0.1:8787/mcp`）。可用工具包括：

- 本地测试邮箱：`mailbox_create`、`mailbox_list`、`mailbox_messages`、`mailbox_send`
- 真实邮箱：`email_account_add`、`email_account_list`、`email_account_messages`、`email_account_send`（163、Outlook.com）
- 浏览器：`profile_create`、`profile_list`、`browser_start`、`browser_navigate`、`browser_snapshot`、`browser_click`、`browser_fill`、`browser_close`
- 代理：`proxy_add`、`proxy_list`

服务器绑定到 `0.0.0.0` 时必须设置 `LITE_BROWSER_API_TOKEN`。代理用户名和密码只在服务端通过环境变量注入，不写进 SQLite。

## 仓库模块

- `rust/`：Rust HTTP/MCP 服务、SQLite 和 SMTP 邮件发送。
- `src/browser-worker.mjs`：按需启动的 Camoufox + Playwright 浏览器驱动。
- `desktop/`：Tauri 2 桌面应用（预览版），说明见 [desktop/README.md](desktop/README.md)。
- `website/`：官网静态页，推到 `main` 后由 GitHub Pages 发布到 <https://webkubor.github.io/lite-browser/>。
- `packages/device-passport`：设备身份与请求指纹工具，原仓库历史保留。
- `packages/mailcase`：Mailpit/IMAP provider 与验证码提取，原仓库历史保留；当前应用首版接入 Mailpit 本地邮箱。

## 本地开发

需要 Rust stable、Node.js 22.15+、Bun 1.4+ 和 Docker Compose。对外服务请使用 HTTPS 反向代理：

```sh
bun install
docker compose up -d mailpit
cargo run
```

如果不需要浏览器，Rust 服务与本地邮箱可直接运行，不下载 Camoufox。
