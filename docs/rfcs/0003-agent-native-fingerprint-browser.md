# RFC 003: Rust 自托管浏览器与真实邮箱应用

## 状态

Rust 自托管主服务和 163 邮箱闭环已实现并在本机实测。Outlook OAuth2、Camoufox 实机启动、Windows CI、Docker 镜像构建仍待验收。

## 用户目标

部署一个应用后，可在本地 SQLite 登记真实邮箱与浏览器档案；Agent 通过 MCP 收发邮件、管理代理并控制远程浏览器。本地 Mailpit 只负责测试邮箱。

## 实施顺序

1. **已完成：163 邮箱**：SQLite 保存地址、标签和环境变量引用；Mailcase 通过 IMAP 收信，Rust 通过 TLS SMTP 发信；MCP 能读到刚发出的验证邮件。授权码只由 Kyvault 注入进程。
2. **下一步：Outlook OAuth2**：实现 XOAUTH2 收发。密钥库当前没有 Outlook OAuth 凭据，需完成 Microsoft 授权后做真实收发验收。
3. **浏览器实机验收**：下载并启动 Camoufox，验证导航、语义快照和页面交互。当前仅验证档案创建和身份生成。
4. **跨平台与部署门槛**：CI 构建 Linux、macOS、Windows；Linux Docker Compose 冷启动、数据持久化和访问令牌验收。开发机当前没有 Docker。
5. **发布交付**：保留两个子项目 Git 历史，统一文档和版本；SemVer tag 为 `v2.0.0`，面向用户的发布名称为 `1.0MCP`（旧 CLI 已有 `v1.5.0`）。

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
