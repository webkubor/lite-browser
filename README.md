# mailcase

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

## 路线

- **v0.1 catch-all 域名驱动**：`任意名@你的域名` 真实收信，覆盖端到端测试（域名购买需拍板）。
- **v0.2 Mailosaur / MailSlurp 驱动**：覆盖第三方真实站点的注册流测试。

## 开发

```bash
bun test
```
