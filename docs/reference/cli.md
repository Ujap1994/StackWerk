# Command-line tool

`stackwerk` is StackWerk's command-line tool for headless and batch work. In
version 0.1 it reports information about the engine; the stacking commands
(`convert`, `align`, `stack`) follow with the image engine in the next
releases.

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

### `stackwerk info`

Shows information about the engine and this machine.

```console
$ stackwerk info
StackWerk Engine 0.1.0
Platform: linux-x86_64
Threads:  16
Build:    release
```

With `--json` the same information is printed as JSON, for scripts:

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

## Exit codes

| Code | Meaning                                                                            |
| ---- | ---------------------------------------------------------------------------------- |
| 0    | Success (also for `--help` and `--version`).                                       |
| 1    | The command failed, for example because its output could not be written.           |
| 2    | Invalid usage: unknown command or option. The reason is printed to standard error. |
