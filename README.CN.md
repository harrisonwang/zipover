<p align="center">
  <img src="assets/zipover.png" width="96" alt="Zipover">
</p>

<h1 align="center">Zipover</h1>

<p align="center">
  <strong>这台复制，那台粘贴。</strong><br>
  你的电脑，共享一个剪贴板。
</p>

<p align="center">
  macOS · Windows · Linux<br>
  <a href="https://zipover.app/cn/">官网</a> ·
  <a href="https://zipover.app/cn/download/">下载</a> ·
  <a href="https://zipover.app/cn/blog/">使用指南</a> ·
  <a href="README.md">English</a>
</p>

苹果的“通用剪贴板”只认自家设备。**Zipover** 通过局域网直接打通 Mac、Windows 和 Linux 的系统剪贴板——用 6 位配对码连上一次，就能继续按原来的快捷键跨电脑复制粘贴。

<p align="center">
  <img src="https://zipover.app/media/folder-copy-paste.webp" alt="在 Mac 访达里复制文件夹，在 Windows 文件资源管理器里直接粘贴" width="760">
</p>

- **文字、截图、文件与完整文件夹**：支持命令文本、直接截到剪贴板的截图（`⌃⌘⇧4`）及含多层子目录的文件夹，`⌘C` / `Ctrl+V` 原样粘贴。
- **纯局域网加密直连**：只在已配对电脑之间端到端加密传输，剪贴板内容不经过云端，无需注册账号。
- **只共享剪贴板，不抢鼠标键盘**：不同于 Synergy、Deskflow 等软件 KVM，光标和键盘焦点互不干扰；可独立使用，也可与键鼠共享软件搭配。
- **一次配对，习惯不变**：6 位数字码配对后同局域网自动重连，无需切换发送窗口或记忆新快捷键。
- **Rust 原生桌面版 + 开源 CLI**：支持 macOS、Windows、Linux；CLI 与核心代码遵循 MIT 免费开源，桌面版提供 30 天离线免费试用与一次性买断。

## 安装

从 [zipover.app/cn/download](https://zipover.app/cn/download/) 下载 **Zipover Desktop**。页面提供 Mac Apple Silicon / Intel、Windows x64、Linux x64 安装包及首次启动、签名限制说明。也可使用以下包管理器命令安装 Desktop。Desktop 提供 30 天免费试用；CLI 免费开源，可按后文说明单独安装。

### macOS

使用 [Homebrew](https://brew.sh)：

```sh
brew install --cask harrisonwang/tap/zipover-gui
```

### Windows

使用 [Scoop](https://scoop.sh)：

```powershell
scoop bucket add harrisonwang https://github.com/harrisonwang/scoop-bucket
scoop install zipover-gui
```

### Linux

```sh
curl -fsSL https://raw.githubusercontent.com/harrisonwang/zipover/main/scripts/install-linux.sh | bash
```

## 命令行

macOS 和 Linux 可通过 Homebrew 安装命令行版：

```sh
brew install harrisonwang/tap/zipover
```

Windows 使用 `scoop install zipover` 单独安装命令行版。

```sh
zipover                    # 开始同步；首次运行会显示配对码
zipover --pair 123456       # 输入另一台电脑上显示的配对码
zipover devices            # 查看已配对的电脑
zipover copy ./file.txt     # 将文件或文件夹放入剪贴板
zipover --help              # 查看完整用法
```

每台电脑只需运行桌面版或命令行版中的一个。Linux 用户请在桌面环境中运行命令行版，以便访问系统剪贴板。

## 从源码构建

使用最新的 Rust 稳定版。本仓库仅构建 CLI 与 core；Desktop 源码独立维护。

```sh
cargo build --locked --release --workspace
cargo test --locked --workspace --all-targets
```

CLI 与 core 遵循 [MIT 许可证](LICENSE) · Zipover Desktop 适用[商业许可](https://zipover.app/cn/license/)
