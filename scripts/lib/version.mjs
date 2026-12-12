/**
 * Keeps one version in every manifest (package.json files and the Rust
 * workspace) and turns the "Unreleased" changelog section into a release.
 */
import { REPOSITORY } from './release.mjs';

export const SEMVER = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/u;
const CARGO_VERSION = /(\[workspace\.package\][^[]*?\nversion = ")([^"]+)(")/u;

/** The version in a package.json text. */
export function packageVersion(text) {
  return JSON.parse(text).version;
}

/** A package.json text with a new version (formatted like npm does). */
export function setPackageVersion(text, version) {
  const json = JSON.parse(text);
  json.version = version;
  return `${JSON.stringify(json, null, 2)}\n`;
}

/**
 * package-lock.json with a new version for the root package and the given
 * workspaces. Only these fields change; npm writes the same format.
 */
export function setLockVersion(text, version, workspaces) {
  const lock = JSON.parse(text);
  lock.version = version;
  for (const path of ['', ...workspaces]) {
    if (lock.packages?.[path] === undefined) {
      throw new Error(`package-lock.json has no entry "${path}"`);
    }
    lock.packages[path].version = version;
  }
  return `${JSON.stringify(lock, null, 2)}\n`;
}

/** The workspace version in Cargo.toml, or undefined. */
export function cargoVersion(text) {
  return CARGO_VERSION.exec(text)?.[2];
}

/** Cargo.toml with a new workspace version; throws if there is none. */
export function setCargoVersion(text, version) {
  if (cargoVersion(text) === undefined) {
    throw new Error('Cargo.toml has no [workspace.package] version');
  }
  return text.replace(CARGO_VERSION, `$1${version}$3`);
}

/** Validates a version argument (`v` prefix allowed) and returns it without the prefix. */
export function parseVersion(argument) {
  const version = String(argument ?? '').replace(/^v/u, '');
  if (!SEMVER.test(version)) {
    throw new Error(`not a version: "${String(argument)}"`);
  }
  return version;
}

/**
 * Moves the "Unreleased" section of a Keep-a-Changelog file under a new
 * version heading and updates the comparison links at the end.
 */
export function releaseChangelog(changelog, version, date) {
  const lines = changelog.split('\n');
  const start = lines.findIndex((line) => line.startsWith('## [Unreleased]'));
  if (start === -1) {
    throw new Error('CHANGELOG.md has no "## [Unreleased]" section');
  }
  const next = lines.findIndex(
    (line, index) => index > start && (line.startsWith('## ') || /^\[[^\]]+\]:/u.test(line)),
  );
  const body = lines.slice(start + 1, next === -1 ? undefined : next).join('\n');
  if (body.trim() === '') {
    throw new Error('the "Unreleased" section is empty: nothing to release');
  }
  const previous = /^## \[(\d[^\]]*)\]/mu.exec(changelog)?.[1];
  const compare = (from, to) => `https://github.com/${REPOSITORY}/compare/${from}...${to}`;
  const links = [
    `[Unreleased]: ${compare(`v${version}`, 'HEAD')}`,
    `[${version}]: ${
      previous === undefined
        ? `https://github.com/${REPOSITORY}/releases/tag/v${version}`
        : compare(`v${previous}`, `v${version}`)
    }`,
  ];
  const result = [
    ...lines.slice(0, start),
    '## [Unreleased]',
    '',
    `## [${version}] - ${date}`,
    ...lines.slice(start + 1).filter((line) => !line.startsWith('[Unreleased]:')),
  ]
    .join('\n')
    .trimEnd();
  const firstLink = result.search(/^\[[^\]]+\]: /mu);
  return firstLink === -1
    ? `${result}\n\n${links.join('\n')}\n`
    : `${result.slice(0, firstLink)}${links.join('\n')}\n${result.slice(firstLink)}\n`;
}
