# Installation

## Requirements

| Platform | Requirements |
| --- | --- |
| Windows 10 / 11 (x64) | WebView2 runtime (already installed on up-to-date Windows 10/11) |
| macOS 11 or later (Apple Silicon and Intel) | WKWebView (part of macOS). Take the `.dmg` that matches your Mac: `aarch64` for Apple Silicon, `x64` for Intel |
| Linux (x64) | WebKitGTK 4.1, GTK 3, libsoup 3 and libayatana-appindicator3 |

On Debian or Ubuntu (22.04 or later), the Linux runtime libraries are:

```bash
sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1
```

## Install a release build

Prebuilt packages are attached to each release on the GitHub Releases page:

<https://github.com/nexos20lv/Home-Assistant-Desktop/releases/latest>

| Platform | Package | Notes |
| --- | --- | --- |
| Windows | `.exe` installer or `.msi` | Installs the app and a Start menu entry; the `.exe` lets you pick the installer language and to install for the current user or for all users |
| macOS | `.dmg` (`aarch64` or `x64`) | Open it and drag the app to Applications |
| Linux | `.deb`, `.rpm`, `.pkg.tar.zst` (Arch) or AppImage | The AppImage needs no installation |

### Windows

1. Download the installer.
2. Run it. If Windows SmartScreen shows a warning for a new release, choose **More info → Run anyway**.
3. Start **Home Assistant Desktop** from the Start menu.

### macOS

1. Open the `.dmg` and drag **Home Assistant Desktop** to **Applications**.
2. The first time, open it with right-click → **Open** if Gatekeeper blocks an unsigned build.

### Linux

- **Debian/Ubuntu:** `sudo apt install ./home-assistant-desktop_2.0.1_amd64.deb`
- **Fedora/openSUSE:** `sudo dnf install ./home-assistant-desktop-2.0.1-1.x86_64.rpm` (or your package manager's equivalent)
- **Arch Linux/Manjaro/EndeavourOS:** `sudo pacman -U ./home-assistant-desktop-2.0.1-1-x86_64.pkg.tar.zst` (pacman installs `gtk3`, `webkit2gtk-4.1`, `libsoup3` and `libayatana-appindicator`)
- **AppImage:** make it executable (`chmod +x`) and run it.

The Arch package is built by `packaging/arch/build-pkg.sh`. The built-in updater only replaces AppImage copies: for `.deb`, `.rpm` and Arch packages, install the new package over the old one (the app shows this in *Check for updates*).

## Verify a download

Every release includes a `SHA256SUMS` file. It lists the SHA-256 hash of every other file of the release, one per line (`<hash>  <file name>`). Download it next to the file you downloaded, then check the hash.

**Linux:**

```bash
sha256sum -c SHA256SUMS --ignore-missing
```

**macOS:**

```bash
shasum -a 256 -c SHA256SUMS 2>/dev/null | grep -v ': FAILED open or read'
```

Or check one file and compare the printed hash with its line in `SHA256SUMS`:

```bash
shasum -a 256 Home.Assistant.Desktop_2.0.1_aarch64.dmg
```

**Windows (PowerShell):**

```powershell
Get-FileHash .\Home.Assistant.Desktop_2.0.1_x64-setup.exe -Algorithm SHA256
```

Or with Command Prompt: `certutil -hashfile Home.Assistant.Desktop_2.0.1_x64-setup.exe SHA256`.

A line ends with `OK` (`sha256sum`/`shasum`) or the printed hash is equal to the line in `SHA256SUMS` when the download is intact. If a hash differs, do not run the file: download it again, and open an issue if the hash still differs.

## First start

On the first start, the setup wizard opens. It has three steps:

1. **Local address** — the URL of Home Assistant on your local network, for example `http://homeassistant.local:8123` or `http://192.168.1.20:8123`. A scheme is added automatically if you omit it. **Test connection** checks the address before you continue.
2. **Remote address** (optional) — the URL to use away from home, for example `https://your-home.ui.nabu.casa`. Leave it empty if you only connect at home.
3. **Access token** (optional) — a long-lived access token from your Home Assistant profile. It is needed for desktop sensors, WebSocket status and media keys. You can add it later in **Preferences → Sensors**.

When you finish, the setup window closes and the dashboard opens. The connection status appears in the window title and the tray tooltip.

### Upgrading from the Electron version

Version 2 uses the same configuration folder as version 1. On first start it reads the old `config.json` and imports your URLs, server settings, sensors options, CSS, scripts, window size and language. The old `apiToken` is moved into the system keychain (or the fallback file) and the plain-text copy is no longer used.

Things that changed between versions:

- The shell themes *frosted* and *oled* become **Dark**.
- The biometric lock of version 1 is not part of version 2. Automatic updates are available again: the app checks GitHub Releases at startup and asks before installing a newer signed version (see [Power-User](Power-User#automatic-updates)).
- The interface language now applies to the setup wizard and Preferences; the dashboard language stays a Home Assistant setting.

## Where files are stored

One folder is used on every platform: `<system config folder>/home-assistant-desktop`.

| Platform | Folder |
| --- | --- |
| Windows | `%APPDATA%\home-assistant-desktop` |
| macOS | `~/Library/Application Support/home-assistant-desktop` |
| Linux | `~/.config/home-assistant-desktop` |

| File | Purpose |
| --- | --- |
| `settings.json` | All settings of version 2 |
| `config.json` | Settings of the old Electron version (read once, then left untouched) |
| `token.dat` | Access token fallback, used only when the OS keychain is unavailable |
| `themes/` | Your own CSS presets, shown in **Preferences → Appearance** |

The access token is stored in the system keychain under the service `home-assistant-desktop`, account `ha-api-token`. It is never displayed in full again after you save it; Preferences only shows a masked hint.

## Uninstall

- **Windows:** uninstall from *Settings → Apps*.
- **macOS:** remove the app from *Applications*.
- **Linux:** remove the package, or delete the AppImage file.

To remove your settings too, delete the configuration folder listed above. Removing the configuration from **Preferences → Advanced → Reset and disconnect** (or from the tray menu) clears the URLs, server profiles and access token and opens the setup wizard again.

## Build from source

See [Development](Development) for prerequisites and build commands.
