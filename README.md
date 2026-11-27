# lite-browser

`lite-browser` 是可自托管的 Agent 浏览器与本地邮箱应用：Rust 主服务、SQLite 数据库、Mailpit 本地邮件服务；Agent 通过 MCP 使用邮箱和远程浏览器档案。

## 快速部署

```sh
cp .env.example .env
# 把 LITE_BROWSER_API_TOKEN 改成随机长令牌
docker compose up -d --build
```

本机打开 `http://127.0.0.1:8787`。Compose 默认只监听回环地址；服务器远程访问请配置 HTTPS 反向代理，再转发到 `127.0.0.1:8787`。`.env` 中令牌用于网页和 MCP 的访问验证。应用数据保存在 `./data`，邮件正文保存在 `./mailpit-data`；重启容器后仍保留。

![lite-browser 控制台](assets/lite-browser-console.png)

首次启动 Rust 服务不会下载浏览器。第一次启动某个浏览器档案时，Node.js 驱动会下载匹配的 Camoufox 浏览器内核到持久数据卷；目前 macOS ARM64 构建约 1.3GB。没有启动浏览器时，邮箱服务可独立使用。

## 本地邮箱

控制台或 MCP 可注册本地测试邮箱地址。邮件通过私有 Docker 网络中的 Mailpit SMTP 接收和发送，并可从应用控制台读取。地址默认使用 `mailcase.test`，通过 `LITE_BROWSER_MAIL_DOMAIN` 修改。

这是本地测试收件箱，默认不接收公网邮件，也不向公网投递。接入自有域名的 MX 和真实 IMAP/SMTP 账号是后续工作。

## Agent 接入

服务提供 MCP Streamable HTTP 入口：`https://你的域名/mcp`（本机直连为 `http://127.0.0.1:8787/mcp`）。可用工具包括：

- 邮箱：`mailbox_create`、`mailbox_list`、`mailbox_messages`、`mailbox_send`
- 浏览器：`profile_create`、`profile_list`、`browser_start`、`browser_navigate`、`browser_snapshot`、`browser_click`、`browser_fill`、`browser_close`
- 代理：`proxy_add`、`proxy_list`

服务器绑定到 `0.0.0.0` 时必须设置 `LITE_BROWSER_API_TOKEN`。代理用户名和密码只在服务端通过环境变量注入，不写进 SQLite。

## 仓库模块

- `rust/`：Rust HTTP/MCP 服务、SQLite 和 SMTP 邮件发送。
- `src/browser-worker.mjs`：按需启动的 Camoufox + Playwright 浏览器驱动。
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
