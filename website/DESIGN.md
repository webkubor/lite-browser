# lite browser 官网设计规范 (`website/`)

## 1. 视觉方向与品牌色阶

- 取自「折刃·冷锋靛」标志：`--blade-short: #4338CA`、`--blade-a: #22D3EE`、`--blade-b: #2563EB`，深炭夜空 `#0a0a14` 衬托冷锋青蓝渐变（支持系统浅色 `#f4f5fb` 自动切换）。

## 2. 首屏沉浸感与交互规范（遵循 `gemini-frontend-design` + `owner-baseline`）

1. **省略顶部导航栏**：首页不放多链接 `site-header`，仅保留极简悬浮品牌标志与 `GitHub Releases` 入口。
2. **首屏极简与交互切入**：只留关键主标题 + 一句短句 + 主下载按钮，紧接可交互的「轻内核切换器（Obscura / Lightpanda）」与真实应用界面预览。
3. **零装饰杂讯**：移除 `.eyebrow` 脉冲点、多按钮堆砌与 `THE PROBLEM` 英文眉标。
