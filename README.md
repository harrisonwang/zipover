<p align="center">
  <img src="assets/zipover.png" width="96" alt="Zipover">
</p>

<h1 align="center">Zipover</h1>

<p align="center">
  <strong>Copy here. Paste there.</strong><br>
  A private clipboard for your computers.
</p>

<p align="center">
  macOS · Windows · Linux<br>
  <a href="https://zipover.app/">Website</a> ·
  <a href="https://zipover.app/download/">Download</a> ·
  <a href="https://zipover.app/blog/">Guides</a> ·
  <a href="README.CN.md">简体中文</a>
</p>

Apple's Universal Clipboard stops at the edge of macOS. **Zipover** links your system clipboards across Mac, Windows, and Linux over your local network—pair once with a 6-digit code, then copy and paste as usual.

<p align="center">
  <img src="https://zipover.app/media/folder-copy-paste.en.webp" alt="Copy a folder in Finder on Mac and paste it into File Explorer on Windows with Zipover" width="760">
</p>

- **Text, screenshots, files, and nested folders**: Copy snippets, clipboard screenshots (`⌃⌘⇧4`), or entire directories with `⌘C` / `Ctrl+C` and paste directly on another computer.
- **Encrypted local network only**: Direct peer-to-peer transfers over your LAN—clipboard and file contents never pass through a cloud server, and no account is required.
- **Clipboard without hijacking your cursor**: Unlike software KVMs (Synergy, Deskflow, ShareMouse), Zipover leaves your mouse and keyboard alone—use it standalone or alongside a KVM.
- **Pair once, keep your shortcuts**: One-time 6-digit pairing with automatic LAN reconnection and your native OS shortcuts.
- **Native Rust Desktop & open-source CLI**: Lightweight app for macOS, Windows, and Linux. The CLI and core are free and open source under MIT; Desktop includes a 30-day offline free trial and one-time purchase.

## Install

Download **Zipover Desktop** from [zipover.app/download](https://zipover.app/download/). That page lists Mac Apple Silicon/Intel, Windows x64 and Linux x64 packages, installation instructions and current signing limitations. You can also install Desktop using the package-manager commands below. Desktop includes a 30-day free trial; the CLI is free, open source, and available separately.

### macOS

Using [Homebrew](https://brew.sh):

```sh
brew install --cask harrisonwang/tap/zipover-gui
```

### Windows

Using [Scoop](https://scoop.sh):

```powershell
scoop bucket add harrisonwang https://github.com/harrisonwang/scoop-bucket
scoop install zipover-gui
```

### Linux

```sh
curl -fsSL https://raw.githubusercontent.com/harrisonwang/zipover/main/scripts/install-linux.sh | bash
```

## Command line

On macOS and Linux, install the CLI with Homebrew:

```sh
brew install harrisonwang/tap/zipover
```

On Windows, install the CLI with `scoop install zipover`.

```sh
zipover                    # Start syncing; first run shows a pairing code
zipover --pair 123456       # Enter the code shown on another computer
zipover devices            # List paired computers
zipover copy ./file.txt     # Copy a file or folder to the clipboard
zipover --help              # Show all options
```

Run one instance per computer, using either the desktop app or the CLI. On Linux, the CLI needs an active desktop session to access the clipboard.

## Build from source

Use the latest stable Rust toolchain. This repository builds the CLI and core; Desktop source is maintained separately.

```sh
cargo build --locked --release --workspace
cargo test --locked --workspace --all-targets
```

[MIT License](LICENSE) for the CLI and core · [Commercial license](https://zipover.app/license/) for Zipover Desktop
