/**
 * Release helpers: the 31 assets every release must have (ROADMAP §7),
 * release notes from CHANGELOG.md and the pre-release disclaimer.
 */

export const REPOSITORY = 'Ujap1994/StackWerk';

/** The disclaimer every release below 1.0.0 carries (CLAUDE.md §3.3). */
export const DISCLAIMER =
  '> **Pre-release software.** StackWerk is under active development and has not\n' +
  '> reached version 1.0.0. Features may change, and results and project files may\n' +
  '> not be compatible between versions. Keep your original images and do not rely\n' +
  '> on StackWerk as your only tool for important work. Provided "as is", without\n' +
  '> warranty of any kind.';

/** `true` for versions below 1.0.0 and for release candidates. */
export function isPrerelease(version) {
  return version.startsWith('0.') || version.includes('-');
}

/** The exact file names of a release (24 desktop packages, 6 CLI archives, checksums). */
export function expectedAssets(version) {
  const app = (suffix) => `StackWerk-${version}-${suffix}`;
  const assets = [];
  for (const arch of ['x64', 'arm64']) {
    assets.push(app(`win-${arch}-setup.exe`), app(`win-${arch}-portable.exe`));
  }
  for (const arch of ['universal', 'arm64', 'x64']) {
    assets.push(app(`mac-${arch}.dmg`), app(`mac-${arch}.zip`));
  }
  for (const format of ['AppImage', 'deb', 'rpm', 'pacman', 'snap', 'flatpak', 'tar.gz']) {
    for (const arch of ['x64', 'arm64']) {
      assets.push(app(`linux-${arch}.${format}`));
    }
  }
  const cli = (suffix) => `stackwerk-cli-${version}-${suffix}`;
  for (const arch of ['x64', 'arm64']) {
    assets.push(cli(`linux-${arch}.tar.gz`));
  }
  assets.push(cli('mac-arm64.tar.gz'), cli('mac-x64.tar.gz'));
  for (const arch of ['x64', 'arm64']) {
    assets.push(cli(`win-${arch}.zip`));
  }
  assets.push('SHA256SUMS.txt');
  return assets;
}

/** Compares file names with the expected assets. */
export function checkAssets(names, version) {
  const expected = expectedAssets(version);
  return {
    missing: expected.filter((name) => !names.includes(name)),
    unexpected: names.filter((name) => !expected.includes(name)),
  };
}

/** Uniform architecture names for Linux packages (deb says amd64, rpm x86_64/aarch64). */
export function normalizeAssetName(name) {
  return name
    .replace(/-linux-(amd64|x86_64)\./u, '-linux-x64.')
    .replace(/-linux-aarch64\./u, '-linux-arm64.');
}

/** Returns the body of `## [version]` in a Keep-a-Changelog file, or null. */
export function changelogSection(changelog, version) {
  const lines = changelog.split(/\r?\n/u);
  const escaped = version.replace(/[.*+?^${}()|[\]\\]/gu, '\\$&');
  const header = new RegExp(`^## \\[${escaped}\\]`, 'u');
  const start = lines.findIndex((line) => header.test(line));
  if (start === -1) {
    return null;
  }
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((line) => /^## /u.test(line) || /^\[[^\]]+\]:/u.test(line));
  return (end === -1 ? rest : rest.slice(0, end)).join('\n').trim();
}

/** Points repository-relative images and links at the tagged files on GitHub. */
export function absoluteLinks(markdown, tag) {
  return markdown
    .replace(
      /(!\[[^\]]*\]\()(?!https?:)([^)]+)\)/gu,
      `$1https://raw.githubusercontent.com/${REPOSITORY}/${tag}/$2)`,
    )
    .replace(
      /((?<!!)\[[^\]]*\]\()(?!https?:|#)([^)]+)\)/gu,
      `$1https://github.com/${REPOSITORY}/blob/${tag}/$2)`,
    );
}

/** Download guide appended to every release. */
export function downloadGuide(version) {
  const file = (suffix) => `\`StackWerk-${version}-${suffix}\``;
  return `## Downloads

| System | File |
| --- | --- |
| Windows (installer) | ${file('win-x64-setup.exe')} · ${file('win-arm64-setup.exe')} |
| Windows (portable, no installation) | ${file('win-x64-portable.exe')} · ${file('win-arm64-portable.exe')} |
| macOS (Apple Silicon and Intel) | ${file('mac-universal.dmg')} |
| macOS (Apple Silicon only / Intel only) | ${file('mac-arm64.dmg')} · ${file('mac-x64.dmg')} |
| Ubuntu, Debian, Linux Mint | ${file('linux-x64.deb')} · ${file('linux-arm64.deb')} |
| Fedora, openSUSE, RHEL | ${file('linux-x64.rpm')} · ${file('linux-arm64.rpm')} |
| Arch Linux, CachyOS, Manjaro | ${file('linux-x64.pacman')} · ${file('linux-arm64.pacman')} |
| Any Linux (AppImage) | ${file('linux-x64.AppImage')} · ${file('linux-arm64.AppImage')} |
| Flatpak / Snap | ${file('linux-x64.flatpak')} · ${file('linux-x64.snap')} (and arm64) |
| Command-line tool \`stackwerk\` | \`stackwerk-cli-${version}-<system>-<architecture>\` archives |

StackWerk is open source and **not code-signed** yet. macOS and Windows show a
warning on first start; the [installation guide](https://ujap1994.github.io/StackWerk/guide/installation)
explains how to open the app safely. Verify downloads with \`SHA256SUMS.txt\`.`;
}

/** The complete release notes for `version` from the changelog section. */
export function releaseNotes(version, section) {
  const tag = `v${version}`;
  const icon =
    `<p align="center"><img src="https://raw.githubusercontent.com/${REPOSITORY}/${tag}/` +
    `docs/public/icon-256.png" width="96" height="96" alt="StackWerk"></p>`;
  const parts = [icon];
  if (isPrerelease(version)) {
    parts.push(DISCLAIMER);
  }
  parts.push(absoluteLinks(section, tag), downloadGuide(version));
  return `${parts.join('\n\n')}\n`;
}
