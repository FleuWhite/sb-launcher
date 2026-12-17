<p align="center"><img src="assets/icon.svg" width="96" alt="SB"></p>

# SB Launcher

SB Launcher is an unofficial Windows launcher for Arizona RP. It is an independent project.

## Install

Download the Windows x64 `.exe` installer from [GitHub Releases](https://github.com/FleuWhite/sb-launcher/releases/latest). The Arizona RP game files are required separately.

## Features

- Import accounts from `.bat` files, including by dragging them onto the launcher.
- Edit and reorder accounts, launch multiple game windows, and configure Discord RPC per account.
- View live player counts and historical samples for the selected server.
- Open Settings from the title bar to view the app version, select the game folder, or hide the launcher in the system tray after a successful launch.

Account and launcher settings are stored locally in `%APPDATA%\arz-sb-launcher\config.json`. The application interface is in Russian.

## Develop

Install Node.js 24, stable Rust, the MSVC C++ build tools, and Microsoft Edge WebView2. The application uses Tauri 2, Svelte 5, and TypeScript.

```powershell
npm ci
npm run check
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --locked
npm run tauri dev
```

## Build and release

```powershell
npm run tauri build -- --ci --target x86_64-pc-windows-msvc --bundles nsis
```

The NSIS installer is written to `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/`.

GitHub Actions builds a Windows x64 installer for pushes to `main` and pull requests. For a release, keep the versions in `tauri.conf.json`, `Cargo.toml`, `Cargo.lock`, `package.json`, and `package-lock.json` in sync, then push a matching tag such as `v0.1.0`. The tagged build publishes one `SB-Launcher-<version>-x64-setup.exe` to GitHub Releases.
