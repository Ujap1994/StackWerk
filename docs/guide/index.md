# Introduction

StackWerk is a free, open-source **focus-stacking** application for macro
photography. You photograph a subject several times while moving the plane of
focus a little each time (a _focus stack_); StackWerk combines the sharp parts
of every frame into one image that is sharp from front to back.

<img class="screenshot" src="/screenshots/main-window-light.png" alt="The StackWerk main window">

## What StackWerk does

StackWerk does one job and aims to do it very well:

1. **Import** a stack of RAW, TIFF, JPEG, PNG or WebP images. RAW files are
   decoded neutrally; StackWerk is not a RAW editor.
2. **Align** the frames: shift, rotation, the slight change of magnification
   while focusing (_focus breathing_), brightness flicker and chromatic
   aberration.
3. **Fuse** the frames with one of several complementary methods: Depth Map,
   Pyramid and Weighted.
4. **Retouch** the result by painting details back in from any source frame.
5. **Export** a 16-bit TIFF, DNG, JPEG or PNG with metadata and color profile,
   ready for your own photo editor.

## Current status

::: warning Early preview
This is version 0.2. The desktop app does not stack images yet; alignment and
fusion arrive in the next releases (see the
[roadmap](https://github.com/Ujap1994/StackWerk/blob/main/ROADMAP.md)). The
image engine can already read, color-manage and write every supported format,
which the [command-line tool](../reference/cli) makes available.
:::

What works in this version:

- the desktop app for Windows, macOS and Linux (x64 and arm64) in 24 package
  formats, plus the `stackwerk` command-line tool;
- the pre-release notice on first start and in the About dialog;
- English and German, switchable at any time without a restart;
- the image engine, which runs in its own process and restarts automatically
  if it ever crashes;
- reading TIFF, JPEG, PNG, WebP and camera RAW files and writing TIFF, PNG,
  JPEG and linear DNG with color management and metadata, through
  `stackwerk info` and `stackwerk convert`.

## Next steps

- [Install StackWerk](./installation) on your computer.
- Take the [tour of the main window](./getting-started).
- [Stack your first focus stack](./stacking) and keep it as a [project](./projects).
- Choose your [language, appearance and more](./settings).
