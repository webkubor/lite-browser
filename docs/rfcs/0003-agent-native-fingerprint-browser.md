# RFC 003: Rust 自托管浏览器与本地邮箱应用

## 状态

按用户最新目标重定：Rust 主服务、SQLite、可自托管、应用内邮箱地址登记/收发，Agent 经 MCP 使用浏览器和邮箱。当前进入发布验收；邮箱闭环已通过本地验证，浏览器内核启动和 Docker 镜像尚未验证。

## 用户目标

部署一个应用后，用户可以在本地数据库管理邮箱和浏览器档案，创建本地邮箱地址、通过 SMTP 收信发信，也能让 Agent 读取邮箱和控制远程浏览器。

## 实施顺序

1. **已完成：服务与邮箱底座**：Rust HTTP 服务、SQLite 元数据、本地 Mailpit、持久数据卷、访问令牌；网页和 MCP 的建箱、发信、收信闭环已做本地验证。
2. **发布前最高优先级：浏览器真实启动**：用隔离测试数据下载并启动 Camoufox，验证导航、页面快照和交互；确认后再将浏览器档案与代理绑定纳入首发验收。
3. **发布前部署门槛：容器冷启动**：在具备 Docker 的环境构建镜像，验证 Compose 启动、数据持久化、访问令牌和邮件联通；当前开发机没有 Docker，尚无此项证据。
4. **仓库与版本交付**：保留两个子项目 Git 历史，统一 README、CHANGELOG、安装入口和版本号；按 SemVer 发布 `v2.0.0`，展示名称为 `1.0MCP`（旧 CLI 已有 v1.5.0）。
5. **后续扩展**：真实域名 MX、公网邮件投递、外部 IMAP/SMTP 账号、加密凭据管理和多用户权限。先完成首版闭环后再排期。

## 技术边界

- Rust 是主服务：HTTP/API、MCP Streamable HTTP、SQLite 元数据、邮箱登记、SMTP 发信、Mailpit REST 收信。
- Camoufox 当前官方 TypeScript launcher 通过 Playwright 驱动浏览器；它不是 Rust 浏览器 API。只保留一个隔离的 Node worker，Rust 通过 JSON Lines 命令管理它。
- Camoufox 浏览器不是云服务，也不是主应用启动依赖；在首个浏览器 Profile 启动时下载平台构建。邮件和控制台在未下载浏览器时照常运行。
- 应用 SQLite 保存 Profile、身份、代理和本地邮箱地址。Mailpit 使用自己的持久 SQLite 保存邮件原文。二者均落在本机数据卷。
- 本地 Mailpit 邮箱可由应用创建别名并通过 SMTP 收发测试邮件；默认不接收公网邮件，也不投递公网。要使用自有域名需要额外配置 MX/SMTP，列为下一步。
- 代理凭据以环境变量引用传给 Node worker，避免保存到普通配置；API 非 localhost 绑定必须启用访问令牌。

## 身份与页面控制

每个 Profile 在创建时保存 Camoufox preset，重启后继续复用该身份和浏览器数据目录。代理绑定保存在 SQLite；不允许活动档案静默更换出口。Agent 使用 Playwright 的页面角色、可访问名称和状态回读，不把原始 CDP 当主要接口。

`device-passport` 留作同仓身份与请求指纹模块；不把普通 Chromium 的 JS 注入与 Camoufox 原生身份叠加成两套互相冲突的信号。

CAPTCHA、MFA、账号审查和网站限速属于站点安全策略；应用不会承诺绕过这些机制。

## 仓库收敛

- 主应用仓：`lite-browser`。
- `device-passport` 原始历史通过 subtree 保留在 `packages/device-passport`。
- `mailcase` 原始历史通过 subtree 保留在 `packages/mailcase`；其 Mailpit 邮箱协议进入应用首版，IMAP provider 留作后续能力。
- 代码迁入已完成；旧源仓库保留，尚未执行归档或删除。

## 参考

- [Camoufox TypeScript launcher](https://github.com/daijro/camoufox/blob/main/typescript/README.md)
- [Mailpit 本地 SQLite 邮件持久化](https://mailpit.axllent.org/docs/configuration/email-storage/)
