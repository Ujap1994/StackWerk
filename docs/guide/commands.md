# Commands and shortcuts

Everything StackWerk can do is a command: you find it in the **command
palette**, most commands have a keyboard shortcut (which you can change in the
settings), the commands that belong to a frame, the image or a result are in
its **context menu**, and **tooltips** and the **?** buttons explain what
things do.

## Command palette

<img class="screenshot" src="/screenshots/command-palette.png" alt="The command palette with zoom commands">

Press <kbd>Ctrl</kbd>+<kbd>K</kbd> (<kbd>⌘</kbd>+<kbd>K</kbd> on macOS) and
type a few letters of what you want to do: the letters only have to appear in
order, so `rall` finds **Render all methods**. <kbd>↑</kbd> and <kbd>↓</kbd>
choose, <kbd>Enter</kbd> runs the command, <kbd>Esc</kbd> closes the palette.
Each command shows its shortcut; commands that cannot run right now (for
example **Export…** before a full render) are dimmed.

## Shortcuts

On macOS, <kbd>⌘</kbd> takes the place of <kbd>Ctrl</kbd>. Single-key
shortcuts work while no text field and no dialog has the keyboard.

| Command                        | Shortcut                                          |
| ------------------------------ | ------------------------------------------------- |
| Command palette                | <kbd>Ctrl</kbd>+<kbd>K</kbd>                      |
| Open files…                    | <kbd>Ctrl</kbd>+<kbd>I</kbd>                      |
| Open folder…                   | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>I</kbd>     |
| Render                         | <kbd>Ctrl</kbd>+<kbd>Enter</kbd>                  |
| Render all methods             | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Enter</kbd> |
| Cancel rendering               | <kbd>Esc</kbd>                                    |
| Export…                        | <kbd>Ctrl</kbd>+<kbd>E</kbd>                      |
| Fit in window                  | <kbd>F</kbd>                                      |
| Actual pixels (100 %)          | <kbd>1</kbd>                                      |
| Zoom in / out                  | <kbd>=</kbd> / <kbd>-</kbd>                       |
| Loupe on or off                | <kbd>L</kbd>                                      |
| Contributions on or off        | <kbd>C</kbd>                                      |
| Clipping on or off             | <kbd>H</kbd>                                      |
| Next compare mode              | <kbd>V</kbd> (off → split → side by side)         |
| Previous / next frame          | <kbd>,</kbd> / <kbd>.</kbd>                       |
| Include or leave out the frame | <kbd>X</kbd>                                      |
| Previous / next result         | <kbd>[</kbd> / <kbd>]</kbd>                       |
| Documentation                  | <kbd>F1</kbd>                                     |

The menu commands keep their shortcuts: **New Project** <kbd>Ctrl</kbd>+<kbd>N</kbd>,
**Open Project…** <kbd>Ctrl</kbd>+<kbd>O</kbd>, **Save Project**
<kbd>Ctrl</kbd>+<kbd>S</kbd>, **Save Project As…**
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> and **Settings…**
<kbd>Ctrl</kbd>+<kbd>,</kbd>.

## Changing shortcuts

In **Settings → Keyboard shortcuts**, click a command's shortcut and press the
new keys. <kbd>Backspace</kbd> removes the shortcut, <kbd>Esc</kbd> keeps the
old one. If another command had the keys, it gives them up (the settings say
which). The shortcuts of the menu and of the system (copy, paste, quit…)
cannot be taken. **Restore the standard shortcuts** goes back to the table
above.

## Context menus

<img class="screenshot" src="/screenshots/context-menu.png" alt="The context menu of the image">

Right-click (or press the menu key, or <kbd>Shift</kbd>+<kbd>F10</kbd>, on a
focused frame or result) for the commands that belong to it:

| On        | Commands                                                                                        |
| --------- | ----------------------------------------------------------------------------------------------- |
| A frame   | Include in or leave out of the stack, move up or down, compare the result with this frame       |
| The image | Fit, actual pixels, zoom in and out, loupe, contributions, clipping, next compare mode, export… |
| A result  | Show, compare with the shown result, remove                                                     |

<kbd>↑</kbd> and <kbd>↓</kbd> choose, <kbd>Enter</kbd> runs the command,
<kbd>Esc</kbd> or a click elsewhere closes the menu.

## Tooltips and help

Rest the pointer on a button, or move to it with <kbd>Tab</kbd>, to see a
short explanation and its shortcut. The **?** next to **Sharpness**,
**Method**, **Results** and **Histogram** opens a few sentences about it;
**Learn more** opens the matching part of this guide in your browser.
