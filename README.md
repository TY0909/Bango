<div align="center">
  <img src="crates/app/assets/icon.png" width="88" height="88" alt="Bango Icon" />
  <h1>Bango</h1>
  <p>轻量、开箱即用的跨平台追番与 BitTorrent 自动下载桌面应用</p>

  <p>
    <img src="https://img.shields.io/badge/version-v0.1.2-orange?style=flat-square" alt="Version" />
    <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-555?style=flat-square" alt="Platform" />
    <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=flat-square" alt="License" />
  </p>
</div>

<p align="center">
  <img src="docs/screenshot.png" alt="首页预览" />
</p>

## 特性

- **新番与搜索**：按星期 / 剧场版筛选当季新番，支持全量分页搜索与简繁自动匹配。
- **智能解析**：自动识别集数、分辨率、字幕语言与封装格式，版本一目了然。
- **规则追番**：按字幕组订阅，支持包含 / 排除关键词过滤、实时预览命中剧集及补下历史剧集。
- **内置高速 BT**：免装外部下载器，支持 TCP + uTP、UPnP 与持久化 DHT；完成后自动移出列表并静默做种。
- **一键播放**：点开已订阅番剧即可直接调用系统默认播放器播放已下载剧集。
- **桌面集成**：浅色 / 深色主题、系统托盘常驻、自定义下载目录与上传限速，支持 `magnet:` 与 `.torrent` 关联。

## 下载与安装

从 [GitHub Releases](https://github.com/TY0909/Bango/releases/latest) 下载对应平台版本：

### Windows
- **安装版（推荐）**：下载 `Bango-<version>-windows-x86_64-setup.exe`（基于 Inno Setup，免管理员权限安装，自动创建开始菜单快捷方式并支持应用内更新）。
- **便携版**：下载 `Bango-<version>-windows-x86_64.zip`，解压后直接运行 `Bango.exe`。

### macOS (Apple Silicon)
- 下载 `Bango-<version>-macos-aarch64.dmg`，打开后将 `Bango.app` 拖入 `Applications`。
- 本项目使用 ad-hoc 自签名，首次打开如遇系统提示“已损坏”或“无法验证开发者”，在终端执行一次以下命令即可：
  ```sh
  xattr -cr /Applications/Bango.app
  ```

### Linux
推荐通过一键脚本安装（自动检测 GTK 4 环境、注册桌面图标与启动器，并安装 `bango` 命令行工具）：
```sh
curl -fsSL https://raw.githubusercontent.com/TY0909/Bango/main/scripts/install.sh | sh
```
安装后可使用：
- `bango` — 启动应用（或直接从桌面应用菜单打开）
- `bango update` — 更新到最新正式版
- `bango --version` — 查看当前版本
- `bango uninstall` — 卸载应用（保留本地数据与下载文件）

> Linux 桌面依赖 GTK 4（4.14+）：Ubuntu/Debian 执行 `sudo apt install libgtk-4-1`，Fedora 执行 `sudo dnf install gtk4`，Arch 执行 `sudo pacman -S gtk4`。应用也支持在「设置 → 检查更新」中进行应用内更新。

## 快速上手

1. 打开应用浏览当季新番，或按 `Cmd/Ctrl + K` 搜索番剧。
2. 进入详情页选择字幕组，点击 **订阅**。
3. 在 **我的订阅** → `⋯` → **自动下载设置** 中开启自动下载并配置过滤规则。
4. 下载完成后自动整理至 `<下载目录>/<番剧名> - <字幕组名>/`，点击订阅卡片即可播放。

## 快捷键

| 快捷键 | 说明 |
| --- | --- |
| `Cmd / Ctrl + K` | 聚焦搜索 |
| `Cmd / Ctrl + ,` | 打开设置 |
| `Esc` | 返回 / 关闭弹窗 |

## 说明

- 所有订阅、配置与下载历史均保存在本地，不收集任何用户数据。
- 本项目为独立开源兴趣项目，不托管或分发任何媒体内容，数据源可随时替换。

## 许可

[Apache-2.0](LICENSE) · 图标来自 [Lucide](https://lucide.dev)（ISC）
