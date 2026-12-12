# Provenance

StackWerk is written from scratch. This register records where every
algorithm and every design idea in the image engine comes from, so that anyone
can verify that the project is original work built on published knowledge.

## Rules

1. Every algorithm is implemented from **published scientific literature** or
   from **own design**. Each one gets an entry below before (or together with)
   the commit that introduces it.
2. Commercial focus-stacking products are never inspected, decompiled, traced
   or compared against, and are not named anywhere in the project.
3. No source code is copied from other projects. Third-party libraries are used
   only as declared dependencies with compatible licenses (see
   [`THIRD_PARTY_NOTICES.md`](https://github.com/Ujap1994/StackWerk/blob/main/THIRD_PARTY_NOTICES.md)).
4. Open-source stacking tools may only serve as external black-box baselines in
   the benchmark suite: never linked, bundled or read as source.
5. Before a newer method is implemented, its patent status is checked and
   recorded in its entry.

## Entry format

Each entry lists:

- **Component:** crate and module, for example `stackwerk-align::phase`.
- **Method:** a short description in our own words.
- **Sources:** full citations (authors, title, venue, year, DOI or URL).
- **Own design:** what StackWerk adds or changes compared with the sources.
- **Patent check:** date and result, where relevant.

## Register

### Foundation (v0.1.0)

| Component                   | Method                                                                | Sources                                                                                                                          | Own design                                                                       |
| --------------------------- | --------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| `stackwerk-core::engine`    | JSON request/response dispatch between the desktop app and the engine | Own design                                                                                                                       | Method names, error codes and the message format are defined in this repository. |
| `apps/desktop` engine host  | Crash-isolated engine process with automatic restart                  | Own design, following the Electron process model documentation (<https://www.electronjs.org/docs/latest/tutorial/process-model>) | Restart limits and status reporting are defined in this repository.              |
| `assets/icon/stackwerk.svg` | Project icon: thin focus planes merging into one sharp layer          | Own design                                                                                                                       | Drawn by hand as SVG for this project.                                           |

No image-processing algorithms exist yet. The first entries arrive with the
image core in milestone M1 (color pipeline, synthetic stack generator and
quality metrics).
