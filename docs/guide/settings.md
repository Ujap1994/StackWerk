# Settings and language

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

## Where settings are stored

Settings are saved in a small file `settings.json` in your user profile:

| System  | Folder                                    |
| ------- | ----------------------------------------- |
| Windows | `%APPDATA%\StackWerk`                     |
| macOS   | `~/Library/Application Support/StackWerk` |
| Linux   | `~/.config/StackWerk`                     |

Deleting this file resets every setting and shows the pre-release notice
again on the next start.
