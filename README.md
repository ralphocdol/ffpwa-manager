<div align="center">
	<h1>FFPWA Manager</h1>
</div>

<div align="center">
  <img width="200" alt="logo" src="packaging/io.github.ralphocdol.ffpwamanager.svg"/>
</div>

<p align="center">
  <a href="https://github.com/ralphocdol/ffpwa-manager/actions/workflows/ci.yml">
    <img src="https://github.com/ralphocdol/ffpwa-manager/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/ralphocdol/ffpwa-manager/releases">
    <img src="https://img.shields.io/github/v/release/ralphocdol/ffpwa-manager?include_prereleases&style=flat-square" alt="Latest Release"></a>
  <a href="https://github.com/ralphocdol/ffpwa-manager/blob/main/LICENSE">
    <img src="https://img.shields.io/github/license/ralphocdol/ffpwa-manager?style=flat-square" alt="License">
  </a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/GTK4-Libadwaita-blue?style=flat-square&logo=gnome&logoColor=white" alt="GTK4 + Libadwaita">
  <img src="https://img.shields.io/badge/Language-Rust-orange?style=flat-square&logo=rust&logoColor=white" alt="Language: Rust">
  <img src="https://img.shields.io/badge/Format-AppImage-green?style=flat-square&logo=linux" alt="AppImage">
</p>

<p align="center">
  An unofficial GTK/Libadwaita frontend for <a href="https://github.com/filips123/PWAsForFirefox">PWAsForFirefox</a>.
  <br>
  <sup>
    This is not affiliated with, endorsed by, or connected to <b>PWAsForFirefox</b> or its maintainers.
  </sup>
</p>

![Main window](docs/screenshots/main-window.png)
![Install Web App](docs/screenshots/install-webapp.png)
![Edit Web App](docs/screenshots/edit-webapp.png)
![FirefoxPWA Settings](docs/screenshots/firefoxpwa-settings.png)

## Features
- Install web apps from a URL
- Edit or remove existing web apps
- Manage profiles and FirefoxPWA settings
- Use a system-installed FirefoxPWA runtime, or let the app manage one for you

## Sandboxing with [AppManager](https://github.com/kem-a/AppManager)
- Launching web apps from inside FFPWA Manager starts them inside the same sandbox. They may use a generic icon and will close when FFPWA Manager is closed. Launch them from your system app launcher instead.
- Web apps you open from your system app launcher run outside the AppManager sandbox unless you configure a sandbox launcher command.
- To launch web apps through AppManager, set **Preferences → Launch Options** (Preset: AppManager) with your AppManager executable, sandbox run ID, and target. This builds a launcher command like:

  ```text
  /path/to/AppManager sandbox-run --id=<id> "--target=/path/to/FFPWA Manager" --
  ```

  The AppImage forwards `site launch ...` / `profile` / `runtime` commands to firefoxpwa, so the web app runs in the sandbox. This is a desktop entry `Exec` prefix, not a shell command: use double quotes (not single quotes) around paths with spaces. Configure it from inside the sandboxed manager, since settings live in the sandbox home.
- Some sandboxes enforce a shared app ID, which can make web apps show a generic icon and be grouped as one taskbar item. Set **Preferences → Launch Options → Preset** to match the app ID enforced by your sandbox (or choose a preset) so FFPWA Manager can namespace each web app's window class and desktop entry to match it.
- Sandboxed environments may result in a larger font scale. You can scale it down in **Preferences** inside FFPWA Manager.
- With `Managed` binaries, symlink your `<AppManager-installation-directory>/FFPWA Manager.sandbox/.local/share/ffpwa-manager` to `~/.local/share/ffpwa-manager`, or your applications will not launch. The sandbox must also be able to see `~/.local/share/applications` if you want the `FFPWA-*.desktop` files to appear on the host.

## Downloads

Requires the FirefoxPWA native host. You can use a system-installed [PWAsForFirefox](https://github.com/filips123/PWAsForFirefox), or use **Managed** mode in the app to install it from the official RPM (extracted into an app-owned directory, not system-wide).

Each release has two AppImages. Both do the same thing; they differ in what they carry with them.

| | **Standard** | **Bare** |
|---|---|---|
| File name | `FFPWA_Manager-<version>-standard-x86_64.AppImage` | `FFPWA_Manager-<version>-bare-x86_64.AppImage` |
| Size | ~30 MB | a few MB |
| GTK4 and libadwaita | Bundled inside | Uses the ones installed on your system |
| Needs on your system | Nothing extra | GTK 4.10+ and libadwaita 1.5+ |
| Best for | Systems without libadwaita, or if you just want it to work | Desktops that already have GTK4 apps installed (GNOME, KDE, and others) |

### Which one should I download?

- **Not sure?** Download the **standard** one.
- **On a recent distro** (Ubuntu 24.04+, Debian 13+, Fedora 40+)? The **bare** one is a much smaller download and uses your system's GTK.
- **Running something older** (Ubuntu 22.04, Debian 12, Linux Mint 21)? The bare version will not work, because the system libadwaita is too old. Use the standard one.

### Running an AppImage

```sh
chmod +x FFPWA_Manager-*.AppImage
./FFPWA_Manager-*.AppImage
```

## Troubleshooting

- **The AppImage does not start:** your system may be missing FUSE 2 (`libfuse2` on Debian/Ubuntu).
- **The bare AppImage fails with `libadwaita-1.so.0`:** your system GTK/libadwaita is missing or too old. Use the standard AppImage instead.
- **A web app does not launch:** make sure the FirefoxPWA runtime is installed and the right mode is selected. If you are using AppManager with `Managed` binaries, check the symlink note above.

## Uninstall / cleanup

Deleting the AppImage does not remove web apps you created. If you want to clean those up too, the [Permissions](#permissions) section lists where they live. If you used Managed mode, also remove `~/.local/share/ffpwa-manager/`.

## Reporting issues

If something breaks, open an issue on [GitHub Issues](https://github.com/ralphocdol/ffpwa-manager/issues).

## Permissions
These permissions come from `firefoxpwa`; `ffpwa-manager` inherits them.
| Directory | Reason | Permission | System | Managed |
| --------- | ------ | ---------- | ------ | ------- |
| ~/.local/share/firefoxpwa | `firefoxpwa`'s config, profiles, runtime. Depends on `FFPWA_USERDATA` | Read & Write | yes | no |
| ~/.local/share/icons | Web app icons | Read & Write | yes | yes |
| ~/.local/share/applications | The `FFPWA-*.desktop` launchers, to add shortcuts to your app drawer | Read & Write | yes | yes |
| ~/.config/autostart | Needed by "Launch on system login" | Read & Write | optional | optional |
| ~/.local/share/mime | MIME database update, which the connector runs best-effort and ignores failures | Read & Write | optional | optional |

## Building

### From source
Requires Rust 1.88+ (edition 2024), GTK 4.10+, libadwaita 1.5+, and their development headers.

```bash
# Fedora
sudo dnf install gtk4-devel libadwaita-devel

# Debian / Ubuntu
sudo apt install libgtk-4-dev libadwaita-1-dev
```

Then:

```bash
cargo run
```

`rust-toolchain.toml` selects the stable toolchain with `rustfmt` and `clippy` when using rustup.

### AppImage (x86_64)
The builder is a stand-alone Rust program. Build it once, then run it whenever you need a package:

```bash
rustc packaging/build-appimage.rs -o packaging/build-appimage
./packaging/build-appimage                 # both variants
./packaging/build-appimage --standard      # standard only
./packaging/build-appimage --bare          # bare only
./packaging/build-appimage --update-tools  # refresh cached tools
```

The tools are downloaded to `tools/` on first use. Their checksums are printed so they can be pinned with `FFPWA_LINUXDEPLOY_SHA256`, `FFPWA_GTK_PLUGIN_SHA256`, and `FFPWA_APPIMAGETOOL_SHA256`. The URLs can be overridden with the matching `FFPWA_*_URL` variables. The builder also validates the generated desktop entry and AppStream metadata when `desktop-file-validate` and `appstreamcli` are installed.

AppImages, their `.zsync` files, and `.sha256` checksums are written to `dist/`. Build on the oldest distribution you intend to support, since the standard AppImage still links against the build system's glibc.

## License
This project is licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).

You are free to use, study, modify, and redistribute this software, provided that derivative distributions comply with the terms of the GPL-3.0 license.

See the [LICENSE](LICENSE) file for the complete license text.

### Third-party software

This application relies on [PWAsForFirefox](https://github.com/filips123/PWAsForFirefox). PWAsForFirefox is an independent project licensed under the Mozilla Public License 2.0 (MPL-2.0).

When using Managed mode, the app can extract the native program from a user-supplied official RPM into an app-owned directory.

This project is independently developed and is not affiliated with or endorsed by the PWAsForFirefox developers.
