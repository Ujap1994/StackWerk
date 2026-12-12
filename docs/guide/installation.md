# Installation

Download StackWerk from the
[releases page](https://github.com/Ujap1994/StackWerk/releases). Every release
contains packages for all supported systems and a `SHA256SUMS.txt` file with
checksums.

## Which file do I need?

| System                       | File                                                                            |
| ---------------------------- | ------------------------------------------------------------------------------- |
| Windows 10/11, Intel or AMD  | `StackWerk-<version>-win-x64-setup.exe` (installer) or `…-win-x64-portable.exe` |
| Windows 11 on ARM            | `StackWerk-<version>-win-arm64-setup.exe` or `…-win-arm64-portable.exe`         |
| macOS, any Mac               | `StackWerk-<version>-mac-universal.dmg`                                         |
| macOS, Apple Silicon only    | `StackWerk-<version>-mac-arm64.dmg` (smaller)                                   |
| macOS, Intel only            | `StackWerk-<version>-mac-x64.dmg` (smaller)                                     |
| Ubuntu, Debian, Linux Mint   | `StackWerk-<version>-linux-x64.deb` / `…-arm64.deb`                             |
| Fedora, openSUSE, RHEL       | `StackWerk-<version>-linux-x64.rpm` / `…-arm64.rpm`                             |
| Arch Linux, CachyOS, Manjaro | `StackWerk-<version>-linux-x64.pacman` / `…-arm64.pacman`                       |
| Any Linux                    | `StackWerk-<version>-linux-x64.AppImage`, `.flatpak`, `.snap` or `.tar.gz`      |

The `.zip` files for macOS contain the same app as the disk images.

## Windows

1. Run the installer (`…-setup.exe`). You can choose the installation folder;
   shortcuts are created in the Start menu and on the desktop.
2. StackWerk is not code-signed yet, so **Microsoft Defender SmartScreen** may
   warn about an unknown publisher. Click **More info**, then **Run anyway**.

The portable `.exe` needs no installation: put it anywhere and start it.

## macOS

1. Open the `.dmg` and drag **StackWerk** into **Applications**.
2. StackWerk is not notarized by Apple yet. On first start, macOS says that it
   cannot check the app. Open **System Settings → Privacy & Security**, scroll
   down and click **Open Anyway** next to the message about StackWerk, then
   confirm. You only need to do this once.

## Linux

- **deb:** `sudo apt install ./StackWerk-<version>-linux-x64.deb`
- **rpm:** `sudo dnf install ./StackWerk-<version>-linux-x64.rpm`
- **pacman:** `sudo pacman -U StackWerk-<version>-linux-x64.pacman`
- **AppImage:** make it executable (`chmod +x StackWerk-*.AppImage`) and run it.
- **Flatpak:** `flatpak install --user StackWerk-<version>-linux-x64.flatpak`
- **Snap:** `sudo snap install --dangerous StackWerk-<version>-linux-x64.snap`
- **tar.gz:** unpack it anywhere and run `stackwerk` inside the folder.

## Command-line tool

The `stackwerk` command-line tool is a separate download
(`stackwerk-cli-<version>-<system>-<architecture>`). Unpack it and put the
`stackwerk` binary somewhere on your `PATH`. See the
[command-line reference](../reference/cli).

## Verify a download

Compare the checksum of the downloaded file with the line in
`SHA256SUMS.txt`:

```bash
# macOS and Linux
shasum -a 256 StackWerk-0.1.0-mac-arm64.dmg
# Windows (PowerShell)
Get-FileHash .\StackWerk-0.1.0-win-x64-setup.exe -Algorithm SHA256
```

## Uninstall

- **Windows:** _Settings → Apps → StackWerk → Uninstall_.
- **macOS:** move _StackWerk_ from _Applications_ to the Trash.
- **Linux:** remove the package with your package manager.

Your settings live in the StackWerk folder of your user profile (for example
`~/Library/Application Support/StackWerk` on macOS, `%APPDATA%\StackWerk` on
Windows and `~/.config/StackWerk` on Linux). Delete it to reset StackWerk
completely.
