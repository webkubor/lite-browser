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

三个平台的安装包由 `.github/workflows/desktop.yml` 在 Windows / macOS 的 runner 上构建。正式渠道是 GitHub Releases（tag 形如 `desktop-v0.1.0`），官网 <https://webkubor.github.io/lite-browser/> 上的下载按钮直链到对应文件；CI 产物同时存为 Actions 的 artifact。目前没有开发者签名与公证：macOS 第一次打开要右键选「打开」，Windows 会弹 SmartScreen 提示。

### 本机打包（CI 不可用时）

合并不依赖 CI。CI 额度用完或卡住时，在一台 Mac 上直接打出全部安装包：

```bash
bun run desktop:build:local                         # 三个平台都打
bun run desktop:build:local x86_64-pc-windows-msvc   # 只打 Windows
```

产物统一放在 `desktop/dist-local/`。Mac 的两个架构在本机编译，出 `.dmg`。Windows 用 `cargo-xwin` 交叉编译，一定会产出便携版 `lite-browser_windows-x64-portable.zip`，解压后双击 `lite browser.exe` 即可运行（Windows 10/11 自带 WebView2）；本机 makensis 可用时再加一个 NSIS 安装包 `.exe`。Homebrew 的 makensis 3.13 在 Apple 芯片上会崩溃，脚本会先探测，不可用就只出便携版。`.msi` 只能在 Windows 上打。第一次打 Windows 包前要装好工具链：

```bash
brew install nsis llvm
cargo install --locked cargo-xwin
```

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

## 反馈与埋点

应用内「反馈」入口把 bug / 建议 / 咨询提交到统一反馈接口（`https://api.webkubor.online/v1/feedback/submit`），带幂等键防重复提交；版本号编译期从 `Cargo.toml` 注入，用户不用填。提交成功后单号和回执令牌存在浏览器 localStorage（键 `lite_browser_feedback_receipts`）。再打开反馈对话框，「我提过的反馈」会列出最近 5 条的处理状态，官方答复直接显示在对应条目下面（凭回执令牌查询，不需要登录，也不用留联系方式）。

埋点只报一件事：应用启动了。启动成功后后台发一次 `app_open` 事件到统一埋点接口，不带任何标识、档案名、代理或用户数据；不重试、不落盘，超时 800ms，失败即忽略。debug 构建不发。用户设了 `DO_NOT_TRACK=1`、`DNT=1` 或 `LITE_BROWSER_NO_TELEMETRY=1`（true/yes 同样生效）就不发。埋点请求由 Rust 侧发出，不受 CSP 限制。

## 发布与自动更新

App 内「关于」对话框可手动检查更新；启动后也会静默检查，窗口回到前台按间隔复查。更新走 `tauri-plugin-updater`，manifest 是仓库里的 `updater/latest.json`（经 raw.githubusercontent.com 拉取），安装包用 minisign 签名。出更新包的流程：

1. 同步版本号：`desktop/src-tauri/tauri.conf.json` 和 `desktop/src-tauri/Cargo.toml` 两处 `version` 改成一致（编译期注入反馈的 `app_version`，不一致会让更新校验混乱）。
2. 在 Mac 上打带签名的更新包（基础配置 `createUpdaterArtifacts` 保持 `false`，只有这一步用 `--config` 打开，所以日常构建和 CI 不需要私钥）：

   ```bash
   bun run desktop:engines            # 下载内核到 src-tauri/binaries
   UPDATER=1 bash desktop/scripts/build-local.sh aarch64-apple-darwin x86_64-apple-darwin
   ```

   脚本从本机凭据库 `secret://cli/tauri/lite-browser-updater` 读签名私钥（只经环境变量传给 tauri，不打印、不落盘），产物收在 `desktop/dist-local/updater/`：`lite-browser_<版本>_<架构>.app.tar.gz` + `.sig`。
3. Windows 安装包用 CI 在真实 Windows 上构建的产物（`desktop.yml` 的 `lite-browser-windows-x64` artifact），下载后改名成 `lite-browser_<版本>_x64-setup.exe`，放进 `desktop/dist-local/updater/`，在本机手工补签名：

   ```bash
   TAURI_SIGNING_PRIVATE_KEY="$(ky get secret://cli/tauri/lite-browser-updater)" \
   TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
     bunx tauri signer sign --app-version <版本> desktop/dist-local/updater/lite-browser_<版本>_x64-setup.exe
   ```

   这样私钥不用放进 CI。本机 makensis 可用时也可以走 `UPDATER=1 bash desktop/scripts/build-local.sh x86_64-pc-windows-msvc` 交叉编译，产物同样收在 `desktop/dist-local/updater/`。
4. 把上面的产物连同 `.dmg` / `.msi` 作为 Release 资产上传（tag 形如 `desktop-v0.2.0`，文件名不要带空格），然后生成 manifest：

   ```bash
   bun desktop/scripts/gen-latest-json.js -v 0.2.0 -t desktop-v0.2.0 \
     -n "这次更新的一句话说明" -o updater/latest.json
   ```

   脚本按命名约定从 `desktop/dist-local/updater/` 读各平台产物和同名 `.sig` 填 `signature`，产物 URL 指向 Release 下载地址；缺哪个平台的产物就跳过哪个，产物和 `.sig` 必须成对出现。
5. 发布 Release 之后，把生成的 `latest.json` 提交到仓库 `updater/latest.json` 并推到 `main`，已装用户就能收到更新。先发 Release 再推 `main`，避免 App 拉到清单却下载不到包。
6. 推完跑 `bash desktop/scripts/verify-live-update.sh`：按线上清单逐平台下载安装包，用 `tauri.conf.json` 里的公钥验签（验签程序首次运行时自动编译）。各平台都输出 `VALID` 才算更新通道是通的；脚本会把全部安装包下载一遍，第一次跑要几分钟。

私钥别名 `secret://cli/tauri/lite-browser-updater`（对应公钥 `…updater.pub`，已写进 `tauri.conf.json`）。丢了私钥等于丢掉既有用户的更新通道，只存在本机凭据库里，不要写进任何文件或日志。

## 暂未覆盖

- Windows 和 Intel Mac 的安装包还没在真机上装过、跑过，自动更新在 Windows 上也还没真机验证过。
- 代码签名与公证（需要 Apple Developer 证书和 Windows 代码签名证书）。
- Camoufox 重身份层、代理池管理、用户 skills 目录、实时画面。
- Obscura 指纹不能固定（[h4ckf0r0day/obscura#1882](https://github.com/h4ckf0r0day/obscura/issues/1882)），所以现在的档案还不能当长期账号身份用。
