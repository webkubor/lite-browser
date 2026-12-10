# lite browser 品牌标识

标志「折刃」：两片直边刀刃在尖顶咬合，短刃深、长刃亮，取轻、快、锋利之意。2026-12-10 由 owner 定稿（形态 1 折刃，配色 2b 冷锋·靛）。

| 文件 | 用途 |
| --- | --- |
| `logo.svg` | 浅色背景用，透明画布 |
| `logo-dark.svg` | 深色背景用，短刃提亮为 `#4338CA` |
| `../desktop/icon.svg` | macOS 应用图标母版（带浅色底板，留系统安全边距） |
| `../desktop/icon-windows.svg` | Windows 应用图标母版（底板铺满） |
| `../desktop/icon-small.svg`、`../desktop/icon-windows-small.svg` | 32px 及以下专用：图形放大到底板约 80%，保证 16px 能认 |

| Token | 值 | 用途 |
| --- | --- | --- |
| 短刃 | `#312E81` | 浅底版打底色 |
| 短刃（深底） | `#4338CA` | 深底版打底色 |
| 长刃渐变 | `#22D3EE` → `#2563EB` | 亮面，沿刀刃方向 |
| 图标底板 | `#FFFFFF` → `#E6ECF7` | 应用图标底板，自上而下 |

底板带一圈 `#C5CFE2` 描边，浅色桌面上也能看出边缘。

重新生成：在 `desktop/` 下先跑 `bunx tauri icon icon.svg -o src-tauri/icons`，再用 `icon-windows.svg` 生成的 `Square*Logo.png` 覆盖 Windows 磁贴。`icon.icns` 与 `icon.ico` 需要把 32px 及以下换成小尺寸版，用 `iconutil` 和 Pillow 组装（16/24/32 取小尺寸版）。
