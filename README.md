<p align="center">
  <img src="assets/icon/stackwerk.svg" width="128" height="128" alt="StackWerk icon">
</p>

<h1 align="center">StackWerk</h1>

<p align="center">
  <strong>Free, open-source focus stacking for macro photography, written from scratch.</strong><br>
  Windows · macOS · Linux · x64 and arm64
</p>

> **Pre-release software.** StackWerk is under active development and has not
> reached version 1.0.0. Features may change, and results and project files may
> not be compatible between versions. Keep your original images and do not rely
> on StackWerk as your only tool for important work. Provided "as is", without
> warranty of any kind.

<p align="center">
  <img src="docs/public/screenshots/workspace-result.png" width="800" alt="StackWerk with a stacked demo stack: frames on the left, the result in the middle, the fusion settings on the right">
</p>

## Status

**Version 0.6 makes stacking fast.** Open RAW, TIFF, JPEG, PNG or WebP
frames (or a whole folder), check them in the filmstrip, render with a preset
for your subject — Pyramid for fine detail such as hairs, Depth Map for
continuous surfaces, Weighted for soft subjects — look at the result at full
resolution and export it as TIFF, PNG, JPEG or DNG. StackWerk aligns the
frames to a fraction of a pixel (shift, rotation, focus breathing, flicker,
chromatic aberration) and reports frames worth a second look. A 60-frame
stack of 33-megapixel RAW files takes about two minutes within a 4 GB memory
budget, and after a render other methods are previewed within a second. The
`stackwerk` command-line tool can describe, convert, align and stack images.
A refined interface, retouching and batch processing come in the next
releases. See the
[roadmap](ROADMAP.md) for what is coming and when.

## What StackWerk will do

- **Import** RAW, TIFF, JPEG, PNG and WebP focus stacks (RAW is decoded neutrally, no RAW editing).
- **Align** frames automatically: shift, rotation, focus breathing, brightness flicker, chromatic aberration.
- **Fuse** with complementary methods: Depth Map, Pyramid and Weighted.
- **Retouch** the result by painting details back in from any source frame.
- **Export** 16-bit TIFF, DNG, JPEG or PNG with metadata and color profile.
- **Automate** with batch processing, stack detection, a watch folder and a command-line tool.

Fast (Rust engine with GPU acceleration), bilingual (English/German), private (no telemetry, works offline).

## Download

Get the latest version from the
[releases page](https://github.com/Ujap1994/StackWerk/releases):

| System                          | File                                                                                 |
| ------------------------------- | ------------------------------------------------------------------------------------ |
| Windows (installer or portable) | `StackWerk-<version>-win-x64-setup.exe` · `…-win-arm64-setup.exe` · `…-portable.exe` |
| macOS (any Mac)                 | `StackWerk-<version>-mac-universal.dmg` (or `…-mac-arm64.dmg` / `…-mac-x64.dmg`)     |
| Ubuntu, Debian, Linux Mint      | `StackWerk-<version>-linux-x64.deb` · `…-linux-arm64.deb`                            |
| Fedora, openSUSE                | `StackWerk-<version>-linux-x64.rpm` · `…-linux-arm64.rpm`                            |
| Arch Linux, CachyOS, Manjaro    | `StackWerk-<version>-linux-x64.pacman` · `…-linux-arm64.pacman`                      |
| Any Linux                       | `.AppImage`, `.flatpak`, `.snap`, `.tar.gz` (x64 and arm64)                          |
| Command-line tool               | `stackwerk-cli-<version>-<system>-<architecture>`                                    |

The builds are **not code-signed** yet, so Windows and macOS warn on first
start. The [installation guide](docs/guide/installation.md) explains how to
open the app and how to verify downloads with `SHA256SUMS.txt`.

## Documentation

- [Introduction](docs/guide/index.md) and [getting started](docs/guide/getting-started.md)
- [Installation](docs/guide/installation.md) · [Settings and language](docs/guide/settings.md)
- [Command-line tool](docs/reference/cli.md) · [Menus](docs/reference/menus.md)
- For developers: [setup and commands](docs/development/index.md),
  [architecture](docs/development/architecture.md),
  [testing](docs/development/testing.md), [releasing](docs/development/releasing.md)

<p align="center">
  <img src="docs/public/screenshots/about-dialog.png" width="400" alt="The About dialog">
  <img src="docs/public/screenshots/settings-language-de.png" width="400" alt="The settings in German">
</p>

## Building from source

```bash
npm install
node node_modules/electron/install.js
npm run dev        # start the app in development mode
npm run check      # everything CI checks
```

Requirements and all commands are described in the
[developer guide](docs/development/index.md).

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md): StackWerk
is original work, every algorithm is cited in [docs/PROVENANCE.md](docs/PROVENANCE.md),
and every change keeps line and branch coverage at 100 %. Security problems go
through the private process in [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). Third-party components and their licenses are listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
