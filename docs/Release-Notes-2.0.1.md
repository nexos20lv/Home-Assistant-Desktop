# Home Assistant Desktop 2.0.1

Home Assistant Desktop 2.0.1 is a packaging update with one small Linux change. It brings a branded Windows installer, a custom macOS disk image and an Arch Linux package.

## What's new in 2.0.1

### Windows: branded NSIS installer

- Custom header and sidebar artwork, matching the dark blue look of the app.
- The app icon is used for the installer and the uninstaller.
- **Installation scope page**: install for the current user only (no administrator rights needed) or for all users (`Program Files`).
- **Language selector** for the installer and uninstaller: English, French, Spanish, German, Italian, Portuguese, Brazilian Portuguese, Dutch and Hebrew. The installer picks the Windows language by default.
- The `.msi` package is still provided for managed deployments.

### macOS: custom DMG

- The `.dmg` window now has a branded background (`660 × 400`), the app icon at the top, an arrow and the hint "Drag the app into Applications".
- Two builds as in 2.0.0: `aarch64` for Apple Silicon and `x64` for Intel Macs.

### Linux: Arch Linux package

- New `home-assistant-desktop-2.0.1-1-x86_64.pkg.tar.zst` for Arch Linux and derivatives (Manjaro, EndeavourOS, …). It installs the binary in `/usr/bin`, the desktop entry and the icons, and declares its dependencies (`gtk3`, `webkit2gtk-4.1`, `libsoup3`, `libayatana-appindicator`, `hicolor-icon-theme`).
- The Arch package is built in CI by `packaging/arch/build-pkg.sh`.
- Existing packages stay available: `.deb` (Debian, Ubuntu, Linux Mint, …), `.rpm` (Fedora, openSUSE, …) and the `.AppImage` (any distribution).
- Automatic updates now run only on AppImage copies. On a copy installed with `pacman`, `apt` or `dnf`, *Check for updates* explains that the package manager handles updates.

## Installation

Prebuilt packages are attached to this release. The app is not code-signed yet, so Windows SmartScreen and macOS Gatekeeper may show a warning on first launch.

| System | Requirements | File |
| --- | --- | --- |
| Windows 10 / 11 (x64) | Microsoft Edge WebView2 Runtime (already installed on up-to-date Windows) | `.exe` installer or `.msi` |
| macOS 11 or later (Apple Silicon and Intel) | WKWebView (part of macOS) | `.dmg` (`aarch64` for Apple Silicon, `x64` for Intel) |
| Linux (x64) | WebKitGTK 4.1, GTK 3, libsoup 3, libayatana-appindicator3 | `.deb`, `.rpm`, `.pkg.tar.zst` (Arch) or `.AppImage` |

### Windows

1. Download the `.exe` installer (or the `.msi`).
2. Run it. Choose the installer language and whether to install for the current user or for all users.
3. If SmartScreen shows a warning, choose **More info → Run anyway**.
4. Start **Home Assistant Desktop** from the Start menu.

### macOS

1. In Terminal, `uname -m` prints `arm64` on Apple Silicon and `x86_64` on Intel if you are not sure which build you need.
2. Download the `.dmg` that matches your Mac (`aarch64` or `x64`) and open it.
3. Drag **Home Assistant Desktop** to **Applications**.
4. The first time, open it with right-click → **Open** if Gatekeeper blocks the unsigned build.

### Linux

On Debian or Ubuntu (22.04 or later), install the runtime libraries first:

```bash
sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1
```

- **Arch Linux / Manjaro / EndeavourOS:** `sudo pacman -U ./home-assistant-desktop_2.0.1-1-x86_64.pkg.tar.zst` (pacman installs the dependencies). The file name on the release page uses hyphens: `home-assistant-desktop-2.0.1-1-x86_64.pkg.tar.zst`.
- **Debian / Ubuntu:** `sudo apt install ./home-assistant-desktop_2.0.1_amd64.deb`
- **Fedora / openSUSE:** `sudo dnf install ./home-assistant-desktop-2.0.1-1.x86_64.rpm` (or your package manager's equivalent)
- **Any distribution (AppImage):** `chmod +x home-assistant-desktop_2.0.1_amd64.AppImage`, then run it. The tray icon needs `libayatana-appindicator3`.

## Upgrading

- **Windows and macOS:** install 2.0.1 over 2.0.0, or use the built-in updater (*Preferences → Advanced → Updates*).
- **Linux (deb / rpm / AppImage):** the built-in updater replaces AppImage copies. For `.deb` and `.rpm`, install the new package over the old one.
- **Arch package:** `sudo pacman -U` the new `.pkg.tar.zst`. The built-in updater only replaces AppImage copies: run `pacman -U` for new versions.
- Settings, servers and sensors are kept.

## Notes

- The release is built by GitHub Actions on Windows, macOS (Apple Silicon and Intel) and Linux. Automatic updates are verified with a signature key before installation.
- Changelog: [docs/Changelog.md](https://github.com/nexos20lv/Home-Assistant-Desktop/blob/main/docs/Changelog.md)
- Found a problem? Open an issue with your OS, the version shown in *Preferences → Advanced → About*, and the log exported from *Preferences → Advanced → Logs → Export*.
