// 发版后只需要改这个文件：填 tag 和各平台安装包文件名，页面里带 data-download 的链接会自动指向直链；
// 留空时对应的下载按钮回落到 GitHub Releases 页。
window.LITE_BROWSER_RELEASE = {
  tag: "desktop-v0.1.0",
  downloads: {
    // macOS Apple 芯片
    "macos-arm64": "lite-browser_0.1.0_aarch64.dmg",
    // macOS Intel
    "macos-intel": "lite-browser_0.1.0_x86_64.dmg",
    // Windows x64，NSIS 安装包
    "windows-nsis": "lite-browser_0.1.0_x64-setup.exe",
    // Windows x64，.msi 安装包
    "windows-msi": "lite-browser_0.1.0_x64_en-US.msi",
  },
  releasesPage: "https://github.com/webkubor/lite-browser/releases",
};
