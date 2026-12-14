# Settings

Open the settings with the gear button in the header, with
<kbd>Ctrl</kbd>+<kbd>,</kbd> (<kbd>⌘</kbd>+<kbd>,</kbd> on macOS), or from the
menu (**StackWerk → Settings…** on macOS, **File → Settings…** on Windows and
Linux).

<img class="screenshot" src="/screenshots/settings-language-de.png" alt="The settings dialog with German selected">

## Language

StackWerk speaks **English** and **German**. Choose one of:

| Option         | Effect                                                                                                                                                                                                     |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| System default | Follows the language of your operating system. If your system prefers German (in any region, for example German in Austria or Switzerland), StackWerk uses German; otherwise English. This is the default. |
| English        | Always English.                                                                                                                                                                                            |
| Deutsch        | Always German.                                                                                                                                                                                             |

The whole interface switches immediately, including the native menu; there is
no need to restart. The same choice is also available in the menu under
**View → Language**.

## Appearance

StackWerk is **dark** by default, which keeps your eyes on the photo. Choose
**Light**, or **System** to follow the appearance of your operating system.
Native dialogs and the window frame follow the same choice.

The **accent color** colors buttons, selections and highlights: amber (the
default), blue, green, violet or rose. Every accent keeps text readable in
both appearances (WCAG AA contrast). If your system asks for reduced motion,
StackWerk shows no animations.

## Memory for stacking

How much memory StackWerk may use while it stacks. **Automatic** uses a
quarter of your computer's memory (4 GB on a computer with 16 GB). With
**Custom** you set the number of gigabytes yourself. More memory lets
StackWerk read the next frames while it works on the current one, which makes
stacking faster; the result is the same with any setting. A stack of 60
frames of 33 megapixels runs within 4 GB.

## Scratch folder

While you work, StackWerk keeps the decoded frames of the current stack on
disk, so that rendering another method does not decode the RAW files again.
It uses at most twice the size of your frames for them, plus the results you
keep (up to eight), and removes the files by itself when you load other
frames (frames only) or close StackWerk (everything). By default they go to the
system's temporary folder; **Choose…** puts them on another drive (for
example a fast external SSD), **Use default** goes back.

## Keyboard shortcuts

Every workspace command's shortcut can be changed or removed; see
[Commands and shortcuts](./commands.md#changing-shortcuts).

## Export choices

The export dialog starts with the format, bit depth, color space and metadata
choice of your last export.

## Panel sizes

The widths of the frame list and the **Fusion** panel are kept when you
change them in the workspace (see
[Panel sizes](./stacking.md#panel-sizes)).

## Where settings are stored

Settings are saved in a small file `settings.json` in your user profile:

| System  | Folder                                    |
| ------- | ----------------------------------------- |
| Windows | `%APPDATA%\StackWerk`                     |
| macOS   | `~/Library/Application Support/StackWerk` |
| Linux   | `~/.config/StackWerk`                     |

Deleting this file resets every setting and shows the pre-release notice
again on the next start.

The same folder holds the log file and, while StackWerk runs with unsaved
changes, `recovery.stackwerk` (see [Projects](./projects.md#after-a-crash)).
