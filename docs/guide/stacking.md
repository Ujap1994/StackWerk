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
are read at half size for the thumbnails, which is fast, and several frames
are read at the same time; the full resolution is used when you render.

## 2. Check the frames

<img class="screenshot" src="/screenshots/workspace-frames.png" alt="The workspace with the imported frames on the left">

The **Frames** list on the left shows every frame with its thumbnail and its
position in the stack. Click a thumbnail to look at that frame in the viewer.

- **Include or leave out** a frame with its check box, for example a frame
  where the subject moved. The counter shows how many frames take part.
- **Change the order** with the arrows next to each frame. The stack is used
  in the order of this list, from the first focus position to the last.
- **Add…** imports more frames; **Clear** starts over.

### Sharpness of every frame

Above the list, the **Sharpness** curve shows how much detail is in focus in
each frame, from the first frame (left) to the last (right). Every frame also
shows its value below its name and as a bar under its thumbnail; the
sharpest frame of the stack is 100 %.

- In a regular stack the curve changes smoothly: it rises where the focus
  moves over large parts of the subject and falls where it moves over little.
- A **sudden dip** marks a frame that is blurred as a whole, for example by a
  moving subject, a bumped tripod or a missed flash. Look at it and leave it
  out if it adds nothing.
- Frames at the **ends** with a low value often show only blur in front of or
  behind the subject.

Point at the curve to see a frame's number and value, and click it to select
that frame. Frames you left out are marked with a tick below the curve.

### Panel sizes

Drag the border between the frame list and the viewer, or between the viewer
and the **Fusion** panel, to make a panel wider or narrower. With the keyboard,
move the focus to the border (<kbd>Tab</kbd>) and use <kbd>←</kbd> and
<kbd>→</kbd>; <kbd>Home</kbd> and <kbd>End</kbd> jump to the narrowest and
widest size. A double click on the border goes back to the standard width.
StackWerk remembers the widths.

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

### Several methods and the result history

**Render all methods** renders Pyramid, Depth Map and Weighted one after the
other; the second and third reuse the alignment of the first, so they take
less time. Every finished render is kept in the **Results** list of the
**Fusion** panel, newest first, with its method, subject, number of frames
and time:

- Click a result to show it again. Zooming, the loupe, the histogram and
  **Export…** then work on that result. Switching is instant in the fitted
  view; the full-resolution pixels follow within about a second.
- **✕** removes a result.
- Results stay when you include, leave out, reorder or add frames, so you can
  compare a stack with and without a frame. **Clear** removes them with the
  frames.

StackWerk keeps the result in use in memory and the others without any loss
in its scratch folder (see [Settings](./settings.md#scratch-folder)); it keeps
up to eight results and removes the oldest beyond that. The results are
deleted when you close StackWerk.

## 5. Look at the result

<img class="screenshot" src="/screenshots/workspace-result.png" alt="The rendered result in the viewer">

The viewer shows the result fitted to the window. **100 %** shows it at full
resolution, **+** and **−** zoom in steps up to 1600 %, the mouse wheel zooms
at the pointer, and dragging moves the image. **Fit** shows the whole image
again.

At 100 %, one pixel of the result is one pixel of your screen, also on
high-density (Retina) displays, so you judge sharpness and noise as they
really are. From about a third of full size, the viewer loads the
full-resolution pixels of the visible area; from 100 % on it loads them
without any compression, and above 100 % every pixel is drawn as a sharp
square instead of being smoothed.

### Loupe

<img class="screenshot" src="/screenshots/workspace-loupe.png" alt="The loupe over the result and the histogram in the Fusion panel">

**Loupe** shows the actual pixels under the pointer in a round magnifier,
while the rest of the image stays fitted: at 100 %, or at twice the current
zoom when you have already zoomed in. Move the pointer to check fine detail
anywhere in the picture without zooming in and out. Click **Loupe** again to
turn it off. The loupe works on full renders, not on the quick preview of
another method.

### Comparing

<img class="screenshot" src="/screenshots/workspace-compare.png" alt="The result split against a source frame at 100 %">

**Compare** shows the result next to something else, with the same zoom and
position, so that you see the same detail in both:

- **Split**: the result on the left of a line, the other image on its right.
  Drag the line, or focus it with <kbd>Tab</kbd> and use <kbd>←</kbd> and
  <kbd>→</kbd>.
- **Side by side**: both images next to each other, each in half of the
  viewer. Zooming and moving one moves the other.

The list next to it chooses what to compare with: the frame selected in the
frame list, aligned and cropped exactly like the result, so that you see what
stacking added, or another result from the **Results** list, for example
another method. Choosing another frame in the frame list switches the
comparison to it. Both images load their full-resolution pixels when you
zoom in. While comparing, **Contributions** and **Loupe** are off.

### Histogram and clipping

Below the export button, the **Histogram** shows how the result's brightness
values are distributed: the gray area is the brightness, the colored lines
are red, green and blue, from black (left) to white (right). It is measured
on every pixel of the full result, as it will look when exported in sRGB.

**Show clipping** marks pixels that are pure white in red (clipped
highlights: at least one color channel at its maximum) and pure black in
blue (clipped shadows), in the whole image, in the loupe and when zoomed in.
The percentages below tell how much of the picture is clipped. A few clipped
specular highlights are normal; large clipped areas usually come from the
exposure of the frames, which stacking cannot bring back.

The result is cropped to the area every frame covers, so no frame leaves an
empty border.

### Which frame is used where

<img class="screenshot" src="/screenshots/workspace-contributions.png" alt="The contribution map over the result, naming the frame under the pointer">

**Contributions** colors the result by the frame that is in best focus at
each point: light blue for the first frames, dark blue for the last ones,
as the legend shows. This is where the Depth Map method takes its pixels from
and where the other methods give a frame the most weight.

- Point at the image to see the frame's number and name; click to select
  that frame in the list.
- **Opacity** in the legend blends the map with the result.
- With the map on, every frame in the list also shows its **share**: the part
  of the picture where it is in best focus. A frame with a share of 0 % adds
  no sharp detail; the stack may not need it. Frames whose shares are spread
  in small specks over a flat area usually only add noise there.

The map is measured from the small copies of the aligned frames, so it is
available as soon as a render (or a preview of another method) is shown.
Click **Contributions** again to hide it.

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
