# RFC 004: 轻内核桌面指纹浏览器（Mac / Windows）

## 状态

草案。两个轻内核与代理接入已在 macOS ARM64 本机实测（2026-12-10）；Windows 未实测。Obscura 指纹无法固定的问题已提交上游：[h4ckf0r0day/obscura#1882](https://github.com/h4ckf0r0day/obscura/issues/1882)。

## 目标

lite-browser 收敛成只做浏览器的桌面系统，跑在 macOS 和 Windows 上，由三部分组成：

1. **指纹浏览器**：每个档案有一套固定身份（UA、平台、屏幕、Canvas 等），重启后不变。
2. **代理池**：每个档案绑定一个出口，时区、语言、地理位置跟随出口自动对齐。
3. **用户自己的 skills**：用户把自己的站点流程写成 skill，Agent 按 skill 操作档案。

「lite」指轻：默认不带 Chromium，也不带 Camoufox。邮箱部分已在 wicket 里闭环，本仓库不再继续投入（现有 `packages/mailcase` 与邮箱 MCP 工具的去留另行决定）。

## 实测数据（2026-12-10，macOS ARM64 / Apple M3 Pro）

测试脚本用 playwright-core 1.62 的 `connectOverCDP` 连接，Obscura 0.2.8 使用 stealth 版，Lightpanda 1.0.7。

| 项目 | Obscura 0.2.8 stealth | Lightpanda 1.0.7 | Camoufox（现状） |
|---|---|---|---|
| 安装体积 | 142MB（`obscura` + `obscura-worker`） | 88MB（单文件） | 内核约 1.3GB，缓存目录 2.6G |
| 空闲常驻内存 | 22MB | 16MB | — |
| 打开 3 个真实页面后 | 64–89MB | 44–54MB | — |
| Playwright 连接 | 直接可用 | 需要 `newPage()`，不能复用默认页 | 可用 |
| 页面渲染 | 接近真实浏览器，截图可用 | 只有文字，不画输入框 | 真实 |
| 对外身份 | Windows Chrome 145（只有 Windows 身份） | 自报 `Lightpanda/1.0`，无插件，Canvas 空白 | Firefox |
| WebGL | 标准版没有 | 没有 | 有 |
| WebRTC | 接口存在，检测站读不到 IP | 接口不存在 | — |
| bot.sannysoft.com | webdriver、chrome 对象、插件全部通过 | — | — |
| GitHub `/login` | 200 | 200 | 正常 |
| GitHub `/signup` | 403 | 403 | 也被拦（RFC 003 已记录） |
| Windows 原生 | 有 x86_64 包 | **没有**，只能装进 WSL | 有 |
| 协议 | Apache-2.0 | AGPL-3.0 | MPL-2.0 |

### 代理实测

本机用 mihomo 起了 5 个监听端口模拟代理池槽位，把 6 个浏览器实例分别绑到不同端口并发运行，从 mihomo 的连接表和每个进程的 `lsof` 核对流量去向。

| 场景 | Obscura | Lightpanda |
|---|---|---|
| HTTP 代理 + 账号密码 | 可用 | 可用 |
| `socks5h://`（带或不带账号密码） | 可用 | 不支持 SOCKS，只有 `--http-proxy` |
| `socks5://` | **失败**（Network error，上游 #160 同一问题） | — |
| 代理不可用时 | 直接报错，不回落直连 | 直接报错，不回落直连 |
| 绕过代理的直连 | 未发现 | 未发现 |
| 流量是否只走自己的槽位 | 是 | 是，但会额外访问 `telemetry.lightpanda.io`；设 `LIGHTPANDA_DISABLE_TELEMETRY=true` 后不再访问 |
| 时区 | `OBSCURA_TIMEZONE`，默认 Europe/Berlin | `--timezone`，默认取宿主时区 |
| 代理粒度 | 每个进程一个代理 | 每个进程一个代理 |

6 个实例并发打开 3 个页面，总耗时 34 秒，总内存约 260MB。

GHAM 现有的 27 槽代理池在本次测试时整体不可用（节点超时，订阅地址被 Cloudflare 1005 拦截），已另挂单 `t_202612100709563d47fe`，所以没有用真实多出口完成测试。

### 指纹稳定性（决定能否上线）

Obscura 的指纹在同一个服务进程里，每次新连接都会重新随机，重启后也会变。固定 `OBSCURA_PROFILE` 也一样：

| 运行 | 核数 | 屏幕 | Canvas |
|---|---|---|---|
| 连接 1 | 6 | 1920×1080 | 不同 |
| 连接 2 | 12 | 1366×768 | 不同 |
| 重启后 | 8 | 1366×768 | 不同 |

同一个连接里，换个页面屏幕尺寸也会变（1680×1050 → 3840×2160），主线程和 Worker 读到的核数也不一样。官方文档写的是「默认单一稳定档案」，和实测不符，已提交上游 #1882。

## 方案

### 运行形式（参照 ego lite）

ego lite 的结构：桌面 App 负责给人用；命令行工具链接到 `~/.local/bin`，并内置 Node 运行时；按名字启动多个浏览器服务（`--ego-server-name`）；能从 Chrome、Edge 导入档案；能自升级；把用法写成 skill 装进 `~/.agents/skills/`。本方案沿用这套结构，只把内核换成轻的：

- **桌面 App**：管理档案、代理池、skills，能看实时画面、能人工接管。Rust 主服务已经有了，桌面壳优先选 Tauri，复用同一套 Rust 代码（待定）。
- **命令行工具 `lite-browser`**：安装时链接到 `~/.local/bin`（Windows 放进用户 PATH），供 Agent 和脚本调用。
- **MCP**：继续沿用现有的 Streamable HTTP 入口。
- **skills**：内置一份「怎么用 lite-browser」的 skill，安装时写入 `~/.agents/skills/lite-browser/`；用户自己的 skills 放进 `~/.lite-browser/skills/<name>/SKILL.md`，由 App 列出、启用，并绑定到档案。

### 内核分层

| 层 | 内核 | 用途 | 平台 |
|---|---|---|---|
| L0 读取 | Lightpanda（macOS / Linux）；Windows 用 Obscura `no-render` 版 | 抓取、读正文、跑不需要登录的 skill | 全平台 |
| L1 操作 | Obscura stealth | 登录态操作、截图、按 skill 执行的交互任务 | 全平台 |
| L2 重身份 | Camoufox，按需下载 | 注册，以及对指纹要求严格的站点 | 全平台，不预装 |

L1 能不能承担「账号身份」，取决于 #1882：指纹固定之前，L1 只用于不在乎指纹变化的任务。

### 档案与代理池

- **一个档案 = 一个内核进程 = 一个代理槽位**。两个内核的代理都只能按进程设置，所以按档案拉起进程；每个空闲进程只占 16–22MB。
- 代理池用 mihomo 统一管理：订阅装配成固定端口槽位，档案只记录端口，不碰节点凭据（和 GHAM `tools/proxy` 同一个模型）。也支持用户直接填 `http://` 或 `socks5h://` 地址。
- 档案启动前先通过槽位查一次出口，把时区、语言、地理位置写进启动参数（`OBSCURA_TIMEZONE` / `OBSCURA_GEOLOCATION` / `--timezone` / `--locale`）。
- Obscura 的代理地址统一写成 `socks5h://`，不用 `socks5://`；Lightpanda 一律设置 `LIGHTPANDA_DISABLE_TELEMETRY=true`。
- 代理不可用时直接失败，不回落直连（两个内核默认就是这样，App 只需要把错误显示出来）。

## 未决缺口

1. 🔴 **Obscura 指纹无法固定**：上游 #1882。如果上游不修，就 fork 下来，在 Apache-2.0 协议下自己加种子参数。
2. 🔴 **Obscura 没有 WebGL**，只有 Windows 身份。在 Mac 上冒充 Windows 本身没问题，但 WebGL 为空是一个明显的检测信号。
3. ⚠️ **Lightpanda 没有原生 Windows 版本**，所以 Windows 上的 L0 换成 Obscura `no-render` 版（尚未实测）。
4. ⚠️ **Windows 全链路未实测**：安装、PATH、子进程管理、mihomo。
5. ⚠️ **GHAM 代理池当前不可用**，真实多出口还要再测一轮。
6. 待定：桌面壳选 Tauri 还是 Wails；用户 skills 的格式是否直接沿用 `SKILL.md`。

## 参考

- [Obscura 代理与指纹配置文档](https://github.com/h4ckf0r0day/obscura/blob/main/docs/Configure-stealth-and-proxies.md)
- [Lightpanda README](https://github.com/lightpanda-io/browser)
- [RFC 003](0003-agent-native-fingerprint-browser.md)
