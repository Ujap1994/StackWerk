# Projects

A project keeps a stack as you arranged it, so you can come back to it later:
which frames belong to it and in which order, which ones you left out, the
subject or method you chose and the frame you looked at. Projects are files
with the extension `.stackwerk`.

<img class="screenshot" src="/screenshots/start-recent-projects.png" alt="The start screen with Open Project… and the recent projects">

## Saving and opening

| Command                     | Shortcut (Windows, Linux / macOS)                                                      | What it does                                                                |
| --------------------------- | -------------------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| **File → New Project**      | <kbd>Ctrl</kbd>+<kbd>N</kbd> / <kbd>⌘</kbd>+<kbd>N</kbd>                               | Starts over with no frames (like **Clear** in the frame list).              |
| **File → Open Project…**    | <kbd>Ctrl</kbd>+<kbd>O</kbd> / <kbd>⌘</kbd>+<kbd>O</kbd>                               | Opens a `.stackwerk` file and reads its frames again.                       |
| **File → Open Recent**      | —                                                                                      | The ten projects you opened or saved last; **Clear Menu** empties the list. |
| **File → Save Project**     | <kbd>Ctrl</kbd>+<kbd>S</kbd> / <kbd>⌘</kbd>+<kbd>S</kbd>                               | Saves the project; the first time it asks for a name and a folder.          |
| **File → Save Project As…** | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> / <kbd>⌘</kbd>+<kbd>⇧</kbd>+<kbd>S</kbd> | Saves a copy under a new name; StackWerk continues with the copy.           |

The start screen also has **Open Project…** and the last projects; click one to
open it.

The window title shows the project's name. A dot (•) in front of it means
there are changes that are not saved yet. Before StackWerk starts a new
project, opens another one or closes, it asks whether to save these changes:
**Save**, **Don't Save** or **Cancel**.

## Where the frames are

A project does not contain the images. It refers to the frames by their
place relative to the project file, so you can move or copy a folder with
the project and its frames together, also to another computer. Frames on
another drive than the project (Windows) are stored with their full path.

If frames are missing when you open a project, StackWerk opens the others
and names the missing ones above the workspace.

Results are not part of a project either: render the stack again after
opening it. StackWerk aligns and fuses quickly, and the result is always made
from your original frames.

## After a crash

While you work, StackWerk keeps a recovery copy of unsaved changes in your
user profile (next to the settings, see
[Settings](./settings.md#where-settings-are-stored)). When StackWerk closes
normally, the copy is deleted. If StackWerk, the computer or the power fails,
the copy remains, and the next start offers to restore it:

<img class="screenshot" src="/screenshots/project-recovery.png" alt="The dialog that offers to restore the last session">

**Restore** opens the frames, their order and your choices again; the work
is still unsaved, so save it as a project if you want to keep it. **Discard**
deletes the copy.

## The file format

A `.stackwerk` file is plain JSON, for example:

```json
{
  "format": "stackwerk-project",
  "version": 1,
  "frames": [
    { "path": "Hoverfly/DSC00001.ARW", "included": true },
    { "path": "Hoverfly/DSC00002.ARW", "included": false }
  ],
  "fusion": { "preset": "insects", "method": "pyramid" },
  "selected": 0
}
```

`preset` is one of `insects`, `minerals`, `flowers`, `product` or `null`
(a method chosen on its own); `method` is `pyramid`, `depthmap` or
`weighted`. StackWerk refuses files of another format or a newer version.
Until version 1.0.0, project files may change between versions.
