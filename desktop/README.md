# lite browser 桌面版（Tauri 2）

方案见 [RFC 004](../docs/rfcs/0004-light-engine-desktop-browser.md)。

App 启动后会做两件事：

- 在 App 进程内启动 lite-browser 服务，地址是 `http://127.0.0.1:8797`，MCP 入口是 `/mcp`。用 `LITE_BROWSER_PORT` 可以改端口。
- 按档案拉起轻内核，一个档案对应一个进程、一个代理。内核可以选 Obscura（能交互、能截图）或 Lightpanda（只读）。填了代理的话，启动前会先经代理查一次出口，把时区对齐到出口所在地；代理不通就不启动。

## 平台

| 平台 | 安装包 | 内核 |
|---|---|---|
| macOS Apple 芯片 / Intel | `.dmg` | Obscura + Lightpanda |
| Windows x64 | `.exe`（NSIS，装在当前用户目录）与 `.msi` | 只有 Obscura（Lightpanda 没有原生 Windows 版，界面里这一项会禁用） |

三个平台的安装包由 `.github/workflows/desktop.yml` 构建，在 Actions 的 artifact 里下载。目前没有签名：macOS 第一次打开要右键选「打开」，Windows 会弹 SmartScreen 提示。

## 本机开发

```bash
bun install
bun run desktop:engines   # 按本机平台下载并校验内核，放进 src-tauri/binaries（不进仓库）
bun run desktop:dev
```

App 退出（包括收到 SIGTERM）时会关掉所有内核；如果 App 被强杀，下次启动会按 `~/.lite-browser/engines/running.pids` 回收上一轮遗留的内核进程。

打包命令是 `bun run desktop:build`，产物是 `.app` 和 `.dmg`。正式分发前要给 App 和三个内核都签名、做公证；`entitlements.plist` 里已经开了 V8 运行需要的 JIT 权限。

## 自动拉起档案

用环境变量 `LITE_BROWSER_AUTOSTART` 传一个 JSON 数组，App 启动时会按数组依次拉起档案，适合脚本验收或固定工作台：

```bash
LITE_BROWSER_AUTOSTART='[{"kind":"obscura","profile":"demo","proxy":"http://127.0.0.1:7890"}]' bun run desktop:dev
```

## 暂未覆盖

- Windows 和 Intel Mac 的安装包要靠 CI 构建，还没在真机上装过、跑过。
- 代码签名与公证（需要 Apple Developer 证书和 Windows 代码签名证书）。
- Camoufox 重身份层、代理池管理、用户 skills 目录、实时画面。
- Obscura 指纹不能固定（[h4ckf0r0day/obscura#1882](https://github.com/h4ckf0r0day/obscura/issues/1882)），所以现在的档案还不能当长期账号身份用。
