# mailcase

> This module is maintained inside the `lite-browser` monorepo at `packages/mailcase`.

自动化测试用的「测试收件箱」：给每个测试用例分配一个可预测的收件地址，通过 API 读取验证码 / 激活链接。

## 定位与边界

- 服务于**自家服务**的注册、找回、通知流测试（本地 / CI / e2e）。
- 终点是「测试收信」，不接第三方注册页，不组装批量注册流水线。

## v0（当前）

- **Mailpit 驱动**：以 [Mailpit](https://mailpit.axllent.org/)（本地 SMTP 捕手）为收件后端，零成本、毫秒级收信，有 REST API。
- **收码 CLI**：`mailcase latest <addr>` / `mailcase watch <addr>`，输出验证码。
- **验证器提取**：`extractCode` 从邮件正文提取验证码（中文/英文关键词，找不到返回 `null`，不把「没提到验证码」压成 0）。

## 用法

```bash
# 1. 起 Mailpit（它同时提供 SMTP :1025 与 Web/API :8025）
mailpit

# 2. 让被测应用把 SMTP 指到 127.0.0.1:1025，然后跑测试用例

# 3. 收码
bun run cli watch case-abc123@mailcase.local   # 阻塞等到验证码到达
bun run cli latest case-abc123@mailcase.local  # 查最近一封
```

环境变量 `MAILCASE_MAILPIT_URL` 指定 Mailpit 地址（默认 `http://127.0.0.1:8025`）。

## v0.1（当前）

- **IMAP 驱动**：对真实邮箱收码，覆盖存量账户池三大域名——
  - `@icloud.com` / `@gmail.com`：应用专用密码（Apple ID / Google 账号安全页生成）；
  - `@outlook.com` / `@hotmail.com`：微软个人版已禁用 IMAP 基础认证，走 XOAUTH2 access token；
  - `@163.com`：IMAP 授权码；域名→服务器预设见 `IMAP_PRESETS`，未知域名报错不猜。
- **收码 CLI**：`mailcase imap <addr>`，凭据从环境变量读（`MAILCASE_IMAP_PASSWORD` / `MAILCASE_IMAP_TOKEN`），不进 argv、不落盘。

```bash
export MAILCASE_IMAP_PASSWORD='xxxx-xxxx-xxxx'   # icloud/gmail 应用专用密码
bun run cli imap {{EMAIL_39y6ubgr}}              # 阻塞等到验证码并打印
```

## 路线

- **应用集成**：由 `lite-browser` 账号档案引用邮箱配置，通过 Mailpit 或 IMAP provider 在用户自有服务的测试流程中收取验证码。
- **后续 provider**：只按获授权的测试系统接入；邮箱凭据经安全引用管理，不进代码、命令参数或普通日志。

## 开发

```bash
bun test
```
