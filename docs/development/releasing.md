# Releasing

Releases are built, tested and published by GitHub Actions. A release is done
only when all **31 assets** exist.

## Steps

1. Make sure `main` is green and `CHANGELOG.md` lists every change under
   **Unreleased**.
2. Regenerate the documentation screenshots if the UI changed:
   `npm run docs:screenshots`.
3. Prepare the version: `npm run release:prepare -- 0.2.0`. This sets the
   version in both `package.json` files and the Rust workspace, updates both
   lock files and moves the Unreleased changelog entries under the new version.
4. Commit (`chore(release): 0.2.0`), tag (`git tag v0.2.0`) and push both.
5. The tag starts `.github/workflows/release.yml`:
   - checks that the tag matches every manifest;
   - builds on native runners: Windows x64 and arm64, macOS (universal, arm64
     and x64 from one runner), Linux x64 and arm64;
   - runs a smoke test of every packaged app (`--smoke-test`: the app starts,
     its engine answers, it quits);
   - builds the six command-line archives;
   - checks that exactly the 31 expected files exist, writes
     `SHA256SUMS.txt` and publishes the release (marked as pre-release below
     1.0.0, with the disclaimer in the notes).

## The 31 assets

| Platform                    | Files                                                                                          |
| --------------------------- | ---------------------------------------------------------------------------------------------- |
| Windows x64, arm64          | installer `…-setup.exe` and `…-portable.exe` each                                              |
| macOS universal, arm64, x64 | `.dmg` and `.zip` each                                                                         |
| Linux x64, arm64            | `.AppImage`, `.deb`, `.rpm`, `.pacman`, `.snap`, `.flatpak`, `.tar.gz` each                    |
| Command-line tool           | `stackwerk-cli-…` for Linux x64/arm64, macOS arm64/x64 (`.tar.gz`), Windows x64/arm64 (`.zip`) |
| Checksums                   | `SHA256SUMS.txt`                                                                               |

`node scripts/check-assets.mjs <version> --release` verifies a published
release.

## When the Snap Store is unreachable

Building snaps needs the Snap Store. If it is down, the release workflow
publishes everything else and fails with a list of the missing snaps. Run the
**Release snap** workflow later with the tag and the architecture; it builds
the snap from the tagged source, uploads it and updates `SHA256SUMS.txt`.

## Code signing

Builds are not code-signed yet (open decision D2 in the roadmap). macOS builds
are ad-hoc signed so they run on Apple Silicon; the
[installation guide](../guide/installation) explains the first-start warnings.
