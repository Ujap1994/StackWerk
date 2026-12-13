# Getting started

This page walks through everything you see when you start StackWerk. How to
stack your photos is described in [Stacking a focus stack](./stacking).

## First start: the pre-release notice

The very first time StackWerk starts, it shows a notice that this is
pre-release software. Please read it: until version 1.0.0, features can
change and results or project files may not be compatible between versions.

<img class="screenshot" src="/screenshots/first-start-notice.png" alt="The pre-release notice on first start">

Click **I understand** to continue. The notice cannot be closed any other way
the first time, and it does not appear again on later starts. You can read it
again at any time under **Help → Pre-release Notice**, and it is part of the
[About dialog](#the-about-dialog).

## The main window

<img class="screenshot" src="/screenshots/main-window-light.png" alt="The main window in the light theme">

From top to bottom:

- **Header.** The StackWerk icon and name. On the right, the gear button
  opens the [settings](./settings) and the _i_ button opens the About dialog.
- **Welcome.** The steps of focus stacking that StackWerk covers, and the
  buttons to **open files** or **open a folder** — the start of
  [stacking a focus stack](./stacking). You can also drop files on the window.
- **Pre-release.** A short note about the current state, with a link to the
  roadmap on GitHub (it opens in your web browser).
- **Image engine.** Live information from the image engine (see below).
- **Status bar.** The engine state on the left (a green dot means _ready_),
  the interface language and the version on the right.

StackWerk follows your system's light or dark appearance automatically:

<img class="screenshot" src="/screenshots/main-window-dark.png" alt="The main window in the dark theme">

## The image engine

All image processing in StackWerk happens in a separate engine written in
Rust. It runs in its own process, so even a crash while processing a damaged
file can never take the window down with it: the engine simply restarts and
the window reconnects.

The **Image engine** card shows what the engine reports about itself:

| Field       | Meaning                                                                  |
| ----------- | ------------------------------------------------------------------------ |
| Version     | The engine version (always the same as the app version).                 |
| Platform    | Operating system and CPU architecture the engine was built for.          |
| CPU threads | How many threads the engine can use for processing.                      |
| Build       | _Release_ for the downloadable packages, _Debug_ for development builds. |
| Round trip  | How long a message takes from the window to the engine and back.         |

**Test connection** sends another message to the engine and measures the round
trip again. The badge next to the title and the status bar show the state:

| State                     | Meaning                                                                                         |
| ------------------------- | ----------------------------------------------------------------------------------------------- |
| Engine starting…          | The engine process is starting.                                                                 |
| Connecting to the engine… | The engine runs; the window is connecting to it.                                                |
| Engine ready              | Everything works.                                                                               |
| Engine restarting…        | The engine stopped unexpectedly and restarts by itself.                                         |
| Engine failed             | The engine could not start (or crashed several times in a row). Please report this as an issue. |

## The About dialog

Open it with the _i_ button in the header, or under **StackWerk → About
StackWerk** (macOS) or **Help → About StackWerk** (Windows and Linux).

<img class="screenshot" src="/screenshots/about-dialog.png" alt="The About dialog">

It shows the version, the pre-release notice and the versions of the engine,
Electron, Chromium and Node.js, plus your operating system and architecture.
Please include these details when you report a problem. The links open the
documentation and the source code in your browser.

## Closing StackWerk

Closing the window quits StackWerk completely, on every operating system
(also on macOS, where many apps keep running without a window). Only one
StackWerk window runs at a time: starting StackWerk again brings the existing
window to the front.
