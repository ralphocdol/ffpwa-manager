> [!WARNING]
>
> Still under development!
> No Web App or Profile adding yet!

<div align="center">
	<h1>FFPWA Manager</h1>
</div>

<div align="center">
  <img width="200" alt="logo" src="packaging/io.github.ralphocdol.ffpwamanager.svg"/>
</div>

<p align="center">
  An unofficial GTK/Libadwaita frontend for <a href="https://github.com/filips123/PWAsForFirefox">PWAsForFirefox</a>.
  <br>
  <sup>
    It is not affiliated with, endorsed by, or connected to <b>PWAsForFirefox</b> or its maintainers.
  </sup>
</p>

# Permissions
Required permissions is because `firefoxpwa` needed it `ffpwa-manager` just inherits them.
| Directory | Reason | Permission | Needed |
| --------- | ------ | ---------- | ------ |
| ~/.local/share/firefoxpwa | `firefoxpwa`'s config, profiles, runtime. Depends on `FFPWA_USERDATA`  | Read & Write | yes |
| ~/.local/share/icons | Web app icons | Read & Write | yes |
| ~/.local/share/applications | The `FFPWA-*.desktop` launchers, to add shortcuts to your app drawer | Read & Write | yes |
| ~/.config/autostart | Needed by "Launch on system login" | Read & Write | optional |
| ~/.local/share/mime | MIME database update, which the connector runs best-effort and ignores failures | Read & Write | optional |

# Building


## AppImage
```bash
rustc packaging/build-appimage.rs -o packaging/build-appimage
./packaging/build-appimage
```

# License
This project is licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).

You are free to use, study, modify, and redistribute this software, provided that derivative distributions comply with the terms of the GPL-3.0 license.

See the [LICENSE](LICENSE) file for the complete license text.

## Third-party software

This application relies on [PWAsForFirefox](https://github.com/filips123/PWAsForFirefox), which must be installed separately. PWAsForFirefox is an independent project licensed under the Mozilla Public License 2.0 (MPL-2.0).

This project is independently developed and is not affiliated with or endorsed by the PWAsForFirefox developers.
