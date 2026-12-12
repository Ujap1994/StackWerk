# Command-line tool

`stackwerk` is StackWerk's command-line tool for headless and batch work. It
describes image files, converts them between formats and color spaces and
measures decoding performance. The stacking commands (`align`, `stack`)
follow with the alignment and fusion engines.

## Installation

Download the archive for your system from the
[releases page](https://github.com/Ujap1994/StackWerk/releases):

| System                      | Archive                                                             |
| --------------------------- | ------------------------------------------------------------------- |
| Linux x64 / arm64           | `stackwerk-cli-<version>-linux-x64.tar.gz` / `…-linux-arm64.tar.gz` |
| macOS Apple Silicon / Intel | `stackwerk-cli-<version>-mac-arm64.tar.gz` / `…-mac-x64.tar.gz`     |
| Windows x64 / arm64         | `stackwerk-cli-<version>-win-x64.zip` / `…-win-arm64.zip`           |

Unpack it and move the `stackwerk` (or `stackwerk.exe`) binary into a folder
on your `PATH`.

## Usage

```text
stackwerk [OPTIONS] <COMMAND>
```

### Global options

| Option            | Effect                                                     |
| ----------------- | ---------------------------------------------------------- |
| `-h`, `--help`    | Show help (also after a command: `stackwerk info --help`). |
| `-V`, `--version` | Print the version, for example `stackwerk 0.1.0`.          |

### `stackwerk info [FILES]...`

Without files, shows information about the engine and this machine. With
files, describes each image: format, bit depth, size, color (embedded ICC
profile, assumed sRGB or linear Rec. 2020 for RAW files), the EXIF
orientation that was applied, and camera, lens and exposure for RAW files.

```console
$ stackwerk info frame-001.dng
frame-001.dng
  Format:      RAW (16 bit, 3 channels)
  Size:        6000 × 4000
  Color:       linear Rec. 2020
  Orientation: 1 (applied)
  Camera:      Brand Body
  Lens:        105mm Macro
  Exposure:    1/250 s · f/8 · ISO 100 · 105 mm
```

With `--json`, the descriptions are printed as a JSON array.

Engine information looks like this:

```console
$ stackwerk info
StackWerk Engine 0.1.0
Platform: linux-x86_64
Threads:  16
Build:    release
```

With `--json` the engine information is printed as JSON, for scripts:

```console
$ stackwerk info --json
{
  "arch": "x86_64",
  "debug": false,
  "name": "StackWerk Engine",
  "os": "linux",
  "threads": 16,
  "version": "0.1.0"
}
```

### `stackwerk convert <INPUT> <OUTPUT>`

Reads an image (TIFF, JPEG, PNG, WebP, RAW or DNG), converts it through
StackWerk's linear working space and writes it. The output format follows the
file extension (`.tif`, `.png`, `.jpg`, `.dng`) unless `--format` is given.
Descriptive metadata of the input is kept; the result is always upright.

| Option             | Values (default first)                                                               | Effect                                                                                      |
| ------------------ | ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------- |
| `--format`         | `tiff`, `png`, `jpeg`, `dng`                                                         | Output format (otherwise from the extension).                                               |
| `--depth`          | `16`, `8`, `32`                                                                      | Bits per sample; `32` is floating point (TIFF and DNG).                                     |
| `--compression`    | `deflate`, `lzw`, `none`                                                             | TIFF compression.                                                                           |
| `--quality`        | `95` (1–100)                                                                         | JPEG quality.                                                                               |
| `--subsampling`    | `444`, `422`, `420`                                                                  | JPEG chroma subsampling.                                                                    |
| `--color-space`    | `srgb`, `display-p3`, `adobe-rgb-compatible`, `prophoto`, `linear-rec2020`, `source` | Output color space; `source` keeps the input's ICC profile. DNG is always linear Rec. 2020. |
| `--strip-personal` | —                                                                                    | Removes GPS position, serial numbers and owner names.                                       |
| `--demosaic`       | `ahd`, `linear`, `vng`, `ppg`, `dcb`, `dht`, `aahd`                                  | Demosaicing of RAW input.                                                                   |
| `--half-size`      | —                                                                                    | Decodes RAW input at half size (fast).                                                      |

```console
$ stackwerk convert frame-001.ARW frame-001.tif --depth 16 --color-space prophoto
Wrote frame-001.tif (7028 × 4688, Tiff { depth: Uint16, compression: Deflate })
```

### `stackwerk benchmark decode <PATHS>...`

Decodes every image in the given folders or files and reports the time and
peak memory for each, plus totals. Accepts `--json`, `--demosaic` and
`--half-size`.

```console
$ stackwerk benchmark decode "My Stack"
DSC00351.ARW                  7028 × 4688    0.912 s    765.2 MB
…
60 files in 54.80 s (0.913 s per file), peak memory 765.2 MB
```

## Exit codes

| Code | Meaning                                                                            |
| ---- | ---------------------------------------------------------------------------------- |
| 0    | Success (also for `--help` and `--version`).                                       |
| 1    | The command failed, for example because its output could not be written.           |
| 2    | Invalid usage: unknown command or option. The reason is printed to standard error. |
