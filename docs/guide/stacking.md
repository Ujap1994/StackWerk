# Stacking a focus stack

This page walks through a complete stack: import the frames, check their
order, choose a method, render, look at the result and export it.

To try everything without your own photos, write the synthetic demo stack
with the command-line tool and open its folder:

```console
$ stackwerk demo "~/Pictures/StackWerk Demo"
Wrote 12 frames to ~/Pictures/StackWerk Demo
```

## 1. Import the frames

On the start screen, click **Open Files…** to choose image files, or
**Open Folder…** to take every supported image in a folder (sorted by name).
You can also drop files or folders anywhere on the window. StackWerk reads
RAW files from most cameras, DNG, TIFF, JPEG, PNG and WebP; other files are
skipped.

While the frames are read, a progress bar shows how many are done. RAW files
are read at half size for the thumbnails, which is fast; the full resolution
is used when you render.

## 2. Check the frames

<img class="screenshot" src="/screenshots/workspace-frames.png" alt="The workspace with the imported frames on the left">

The **Frames** list on the left shows every frame with its thumbnail and its
position in the stack. Click a thumbnail to look at that frame in the viewer.

- **Include or leave out** a frame with its check box, for example a frame
  where the subject moved. The counter shows how many frames take part.
- **Change the order** with the arrows next to each frame. The stack is used
  in the order of this list, from the first focus position to the last.
- **Add…** imports more frames; **Clear** starts over.

## 3. Choose a method

The **Fusion** panel on the right offers a preset for your kind of subject
and the three methods behind them:

| Subject                 | Method    | Strength                                                            |
| ----------------------- | --------- | ------------------------------------------------------------------- |
| Insects, hairy subjects | Pyramid   | Keeps fine overlapping detail such as hairs, antennae and bristles. |
| Minerals, textures      | Depth Map | Continuous surfaces with the most faithful colors and contrast.     |
| Flowers, soft subjects  | Weighted  | The most natural look on soft subjects.                             |
| Products, studio        | Depth Map | A calmer depth map for large clean surfaces.                        |

Choosing a method directly switches the preset to **Custom**.

## 4. Render

Click **Render**. StackWerk then

1. checks the order of the frames,
2. aligns every frame to the middle one (shift, rotation, focus breathing,
   brightness differences and color fringes) and fuses it into the result
   right away, while the next frames are already being read (the Depth Map
   method reads the frames a second time to compose the result).

StackWerk uses at most a quarter of the computer's memory for this; on a
computer with more memory it reads more frames at the same time.

The progress bar names the current step. **Cancel** stops the work at once;
nothing is changed on disk. Frames worth a second look — a sudden jump
(bumped camera), a moving subject or a frame that could not be aligned
precisely — are listed below the button after rendering.

### Trying another method

<img class="screenshot" src="/screenshots/workspace-preview.png" alt="A preview of another method while the full resolution renders">

After the first render, choose another subject or method at any time: within
about a second the viewer shows a **preview** of the new setting, made from
small copies of the aligned frames, and the inspector says so. StackWerk then
renders the new setting at full resolution, reusing the alignment, so this
takes less time than the first render. While it runs you can keep trying other
settings; each choice replaces the one before. The preview cannot be zoomed
into at full resolution or exported; both work again once the full render is
done.

## 5. Look at the result

<img class="screenshot" src="/screenshots/workspace-result.png" alt="The rendered result in the viewer">

The viewer shows the result fitted to the window. **100 %** shows it at full
resolution, **+** and **−** zoom in steps, the mouse wheel zooms at the
pointer, and dragging moves the image. From about a third of full size, the
viewer loads the full-resolution pixels of the visible area, so what you see
at 100 % is the real result. **Fit** shows the whole image again.

The result is cropped to the area every frame covers, so no frame leaves an
empty border.

## 6. Export

<img class="screenshot" src="/screenshots/export-dialog.png" alt="The export dialog">

Click **Export…**, choose the format and its options, then **Choose
Location…**. The suggested name is the first frame's name with `-stacked`,
next to your source files.

| Option                   | Values                                                                                   |
| ------------------------ | ---------------------------------------------------------------------------------------- |
| Format                   | TIFF, PNG, JPEG, or DNG (linear, for further processing in a RAW editor)                 |
| Bit depth                | 16-bit (default), 8-bit, or 32-bit floating point (TIFF and DNG)                         |
| Color space              | sRGB, Display P3, Adobe RGB (compatible), ProPhoto RGB or linear Rec. 2020 (not for DNG) |
| Remove personal metadata | Leaves out GPS position, serial numbers and owner names                                  |
| Depth map                | With the Depth Map method: also saves the depth map as a 16-bit gray PNG                 |

Descriptive metadata of the middle frame (camera, lens, exposure) is copied
to the result, together with a note of how StackWerk made it.

## When something goes wrong

Problems appear as a message at the top of the window. If the image engine
stops unexpectedly, it restarts by itself; just try again. Every problem is
also written to a log file, which helps when you report an issue:

| System  | Log file                                 |
| ------- | ---------------------------------------- |
| macOS   | `~/Library/Logs/StackWerk/stackwerk.log` |
| Windows | `%APPDATA%\StackWerk\logs\stackwerk.log` |
| Linux   | `~/.config/StackWerk/logs/stackwerk.log` |
