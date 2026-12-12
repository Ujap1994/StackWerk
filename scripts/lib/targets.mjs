/**
 * Rust target triples of the six release platforms and how they are named
 * in Node.js (`process.platform`/`process.arch`) and in release file names.
 */
export const TARGETS = {
  'aarch64-apple-darwin': { platform: 'darwin', arch: 'arm64', os: 'mac' },
  'x86_64-apple-darwin': { platform: 'darwin', arch: 'x64', os: 'mac' },
  'x86_64-pc-windows-msvc': { platform: 'win32', arch: 'x64', os: 'win' },
  'aarch64-pc-windows-msvc': { platform: 'win32', arch: 'arm64', os: 'win' },
  'x86_64-unknown-linux-gnu': { platform: 'linux', arch: 'x64', os: 'linux' },
  'aarch64-unknown-linux-gnu': { platform: 'linux', arch: 'arm64', os: 'linux' },
};

/** Looks up a target triple; throws for unsupported ones. */
export function target(triple) {
  const entry = TARGETS[triple];
  if (entry === undefined) {
    throw new Error(`unsupported target: ${triple}`);
  }
  return entry;
}

/** File name of the native library cargo builds for a Node.js platform. */
export function libraryFileName(platform) {
  if (platform === 'win32') return 'stackwerk_node.dll';
  if (platform === 'darwin') return 'libstackwerk_node.dylib';
  return 'libstackwerk_node.so';
}

/** The host triple from `rustc -vV` output. */
export function hostTriple(rustcOutput) {
  const line = rustcOutput.split(/\r?\n/u).find((entry) => entry.startsWith('host: '));
  if (line === undefined) {
    throw new Error('could not determine the Rust host target');
  }
  return line.slice('host: '.length).trim();
}
