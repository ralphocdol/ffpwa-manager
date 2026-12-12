# Flatpak
Not officially supported at the moment.

## Building

Requires `cargo` and `flatpak`, plus the GNOME runtime and SDK used by the bundle. The builder is a stand-alone Rust program. Build it once, then run it whenever you need a package:

```bash
rustc packaging/build-flatpak.rs -o packaging/build-flatpak
./packaging/build-flatpak
```

The runtime and SDK default to `org.gnome.Platform/x86_64/51` and `org.gnome.Sdk/x86_64/51`; override them with `FFPWA_FLATPAK_RUNTIME` and `FFPWA_FLATPAK_SDK`.

The bundle is written to `dist/` as `FFPWA_Manager-<version>.flatpak`, along with its `.sha256` checksum.

## System integration

Flatpak is Managed Mode by default. When using Managed mode, the app can extract the native program from a user-supplied official RPM into an app-owned directory. In the Flatpak build, after installing it, the app patches the bundled `userchrome/profile/chrome/pwa/utils/systemIntegration.sys.mjs` on the user's local copy only (inside the Flatpak app's data directory) so window identities are namespaced under the Flatpak app ID. The modified file is not redistributed.
