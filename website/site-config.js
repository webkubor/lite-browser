// 发版后只需要改这个文件：填 tag 和各平台安装包文件名，页面里带 data-download 的链接会自动指向直链；
// 留空时所有下载按钮都指向 GitHub Releases 页。
window.LITE_BROWSER_RELEASE = {
  // 例："desktop-v0.1.0"
  tag: "",
  downloads: {
    // 例："lite-browser_0.1.0_aarch64.dmg"
    "macos-arm64": "",
    // 例："lite-browser_0.1.0_x64.dmg"
    "macos-intel": "",
    // 例："lite-browser_0.1.0_x64-setup.exe"（NSIS 安装包）
    "windows-nsis": "",
    // 例："lite-browser_0.1.0_x64_en-US.msi"
    "windows-msi": "",
  },
  releasesPage: "https://github.com/webkubor/lite-browser/releases",
};
