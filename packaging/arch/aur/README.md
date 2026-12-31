# AUR package: `home-assistant-desktop-bin`

Binary PKGBUILD for the AUR. It downloads the Arch package that the release
workflow attaches to each GitHub release
(`home-assistant-desktop-<version>-1-x86_64.pkg.tar.zst`) and installs its
files. It does not compile anything.

The package name ends in `-bin` because it ships a prebuilt binary, as the AUR
rules ask for binary packages.

## Files

| File | Role |
| --- | --- |
| `PKGBUILD` | Package recipe (version, dependencies, SHA-256, install step) |
| `.SRCINFO` | Metadata read by the AUR web interface; generated from `PKGBUILD` |
| `.gitignore` | Keeps `pkg/`, `src/` and downloaded archives out of the AUR git repository |

## Test the build (on Arch Linux)

Run as a normal user, not as root; `base-devel` and `git` are needed:

```bash
sudo pacman -S --needed base-devel git
makepkg --printsrcinfo > .SRCINFO   # regenerate after any PKGBUILD change
makepkg -si                         # build and install
namcap PKGBUILD                     # optional: lint the recipe
```

## Publish on the AUR (first time)

1. Create an account at <https://aur.archlinux.org> and add your SSH public key
   in **My Account → SSH Public Key**.
2. Clone the empty AUR repository (the name must be the package name):

   ```bash
   git clone ssh://aur@aur.archlinux.org/home-assistant-desktop-bin.git
   cd home-assistant-desktop-bin
   ```

3. Copy `PKGBUILD`, `.SRCINFO` and `.gitignore` from this folder into it.
4. Commit and push:

   ```bash
   git add PKGBUILD .SRCINFO .gitignore
   git commit -m "Initial import: home-assistant-desktop-bin 2.0.1-1"
   git push
   ```

5. The package appears on <https://aur.archlinux.org/packages/home-assistant-desktop-bin>
   after a few minutes. Users then install it with
   `yay -S home-assistant-desktop-bin` or `git clone … && makepkg -si`.

## Update for a new release

1. In `PKGBUILD`: set `pkgver` to the new version and reset `pkgrel=1`.
2. Download the new release package and put its hash in `sha256sums` (it is
   also in the `SHA256SUMS` file of the release):

   ```bash
   updpkgsums        # or: sha256sum home-assistant-desktop-<new>-1-x86_64.pkg.tar.zst
   makepkg --printsrcinfo > .SRCINFO
   ```

3. Check that `.SRCINFO` now shows the new `pkgver` and `provides`, then commit
   with the AUR convention and push:

   ```bash
   git add PKGBUILD .SRCINFO
   git commit -m "upgpkg: home-assistant-desktop-bin 2.0.2-1"
   git push
   ```
