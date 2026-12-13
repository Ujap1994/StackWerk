# Profiling and performance

This page explains how StackWerk spends time and memory, how to measure
both, and how the performance gate in CI works. The budgets themselves are in
`ROADMAP.md` §6.

## How a stack is processed

`stackwerk_pipeline::stack` reads every frame once (the Depth Map method
reads them twice) and never keeps more than a few frames in memory:

1. **Ordering pass.** Every frame is decoded quickly (RAW files at half
   size) and summarized by its sharpness profile. Up to four frames are
   decoded at the same time, as the memory budget allows.
2. **Alignment and fusion in one pass.** Frames are processed outwards from
   the reference (`r, r − 1, …, 0, r + 1, …, n − 1`), so each frame's
   neighbor towards the reference has just been aligned. Each frame is
   aligned, resampled channel by channel (the decoded channel is freed as
   soon as it is resampled) and added to the fusion right away.
   Background threads decode the next frames meanwhile (up to two, each
   holding at most one finished frame).
3. **Second pass (Depth Map only).** The depth map is planned from the
   observed focus, then the frames are read once more and composed.
4. **Export.** Color conversion and TIFF compression run in parallel blocks
   and strips straight from the result's planes.

The state a fusion keeps does not depend on the number of frames: a stack
of 600 frames needs the same memory as one of 60.

## The memory budget

`StackRequest::memory_budget` (CLI: `--memory <GiB>`, default 4 GiB; the
desktop app: a quarter of the computer's memory) decides how much work runs
at the same time. `crates/stackwerk-pipeline/src/memory.rs` holds the peak
bytes per pixel that were measured on the reference stack:

| What                                       | Bytes per pixel |
| ------------------------------------------ | --------------: |
| Weighted, first pass                       |              80 |
| Pyramid, first pass                        |             115 |
| Depth Map, first pass                      |              95 |
| Depth Map, second pass                     |              50 |
| Extra depth map with another method        |             +28 |
| Each frame decoded ahead                   |             +30 |
| Each half-size preview (per preview pixel) |              72 |

When the desktop app asks for proxies (small copies of the aligned frames
for previews of other settings, about 50 megapixels for the whole stack in
half floats), up to 350 MB of the budget are set aside for them first.

The pipeline decodes as many frames ahead (0, 1 or 2) as fit into the
budget. With 0, decoding and processing alternate: slower, but the least
memory. The budget does not change the result, only the speed (a test
checks this).

The figures scale with the size of a frame, not with the number of frames.
A 33-megapixel frame with the Pyramid method needs about 3.8 GB without
any frame decoded ahead; much larger frames need more than the default
budget, and the pipeline then runs with the least memory it can.

## The frame cache

In the desktop app, frames that are read again — when a new setting is
rendered from the same frames — come from a cache on disk instead of being
decoded again (`crates/stackwerk-pipeline/src/cache.rs`). It stores frames
without loss: as 16-bit integers when every value is one (RAW files decode to
such values), otherwise as 32-bit floats, together with their metadata. It
holds at most twice the size of the input files (the scratch budget in
`ROADMAP.md` §6) and stores frames until that is reached; the others are
decoded again. Its directory in the system's temporary folder is removed when
the frames change or the app ends, and directories left behind by a crash are
removed when StackWerk starts the next time.

On the reference stack, the first render takes about 9 s longer with the
cache (114 s instead of 105 s for the Weighted method), and every new render
of another setting is faster: 83 s instead of 106 s for the Pyramid method
(144 s without the alignment it reuses). The results are identical.

The command-line tool does not use it: on the reference machine the Depth
Map method's second pass was not faster with it (154 s instead of 149 s for
the reference stack), because decoding already runs ahead in the background
and writing the cache costs time.

### Measuring memory

- **macOS:** `/usr/bin/time -l stackwerk stack …` prints the _maximum
  resident set size_ and the _peak memory footprint_. The footprint is what
  Activity Monitor shows as memory.
- **Linux:** `/usr/bin/time -v stackwerk stack …` (_Maximum resident set
  size_).
- **Windows:** the _Peak working set_ of the process in Task Manager's
  details view or Resource Monitor.

The system allocator of macOS keeps freed large blocks for reuse. With
frame-sized buffers that are freed and allocated for every frame, that cache
would grow by gigabytes. The command-line tool therefore maps blocks of a
megabyte and more directly from the system (`crates/stackwerk-cli/src/memory.rs`),
and the desktop app starts its engine process with `MallocLargeCache=0`.
Linux and Windows return large blocks by themselves.

## Measuring time

End to end, on real stacks:

```bash
cargo build --release -p stackwerk-cli
/usr/bin/time -l target/release/stackwerk stack ~/Pictures/Stack/*.ARW --method pyramid -o result.tif
```

To see how much work each step costs regardless of how many cores run it,
limit the engine to one thread: `RAYON_NUM_THREADS=1`. The total CPU time
(`user` in the output of `time`) is the better guide than the wall time on
processors with performance and efficiency cores.

## Profiling

The `profiling` build profile is the release build with symbols:

```bash
cargo build --profile profiling -p stackwerk-cli
```

Then sample the running process with the profiler of your system:

- **macOS:** `sample <pid> 10 -file profile.txt` while the command runs
  (the "Sort by top of stack" list at the end shows the hot functions), or
  Instruments' _Time Profiler_.
- **Linux:** `perf record -g target/profiling/stackwerk stack …`, then
  `perf report`.
- **Any system:** [samply](https://github.com/mstange/samply)
  (`samply record target/profiling/stackwerk stack …`) opens the profile in
  the Firefox Profiler.

On the reference stack, after the optimizations of milestone M5, one frame
costs about 4.4 CPU seconds on one performance core: decoding 0.9 s (LibRaw's
demosaicing), alignment 1.3 s (ECC on the image pyramid), resampling 1.25 s
(bicubic, three channels) and fusion 0.3–0.9 s depending on the method.

## Benchmarks and the CI gate

`npm run bench` runs the criterion benchmarks in
`crates/stackwerk-lab/benches/engine.rs` (decoding, encoding, color
conversion, alignment, resampling and every fusion method on 2-megapixel
frames). Each timing is divided by a fixed calibration workload, and
`benchmarks/baseline.json` keeps one baseline per machine type. The
**Performance** job in CI fails when a benchmark becomes more than 10 %
slower than its baseline (see [Testing](./testing.md#benchmarks)).

When a change makes a benchmark faster, record the new baseline in the same
change: locally with `node scripts/bench.mjs --record`, and for the CI
machine types from the `benchmarks` artifact of the Performance job.
