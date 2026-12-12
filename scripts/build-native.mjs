#!/usr/bin/env node
/**
 * Builds the native engine addon (crates/stackwerk-node) and copies it to
 * apps/desktop/native/stackwerk_node.<platform>-<arch>.node.
 *
 * Usage:
 *   node scripts/build-native.mjs [--release] [--target <rust-triple>] [--universal]
 *
 * --universal (macOS only) builds x64 and arm64 and merges them with lipo into
 * stackwerk_node.darwin-universal.node.
 */
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { hostTriple, libraryFileName, target } from './lib/targets.mjs';

const root = resolve(import.meta.dirname, '..');
const outDir = join(root, 'apps', 'desktop', 'native');

const { values } = parseArgs({
  options: {
    release: { type: 'boolean', default: false },
    target: { type: 'string' },
    universal: { type: 'boolean', default: false },
  },
});

function build(triple) {
  const { platform, arch } = target(triple);
  const profile = values.release ? 'release' : 'debug';
  const args = ['build', '-p', 'stackwerk-node', '--target', triple];
  if (values.release) args.push('--release');
  console.log(`> cargo ${args.join(' ')}`);
  execFileSync('cargo', args, { cwd: root, stdio: 'inherit' });
  return {
    built: join(root, 'target', triple, profile, libraryFileName(platform)),
    platform,
    arch,
  };
}

mkdirSync(outDir, { recursive: true });

if (values.universal) {
  if (process.platform !== 'darwin') {
    throw new Error('--universal is only supported on macOS');
  }
  const parts = ['aarch64-apple-darwin', 'x86_64-apple-darwin'].map(
    (triple) => build(triple).built,
  );
  const output = join(outDir, 'stackwerk_node.darwin-universal.node');
  rmSync(output, { force: true });
  execFileSync('lipo', ['-create', '-output', output, ...parts], { stdio: 'inherit' });
  console.log(`✓ ${output}`);
} else {
  const triple = values.target ?? hostTriple(execFileSync('rustc', ['-vV'], { encoding: 'utf8' }));
  const { built, platform, arch } = build(triple);
  const output = join(outDir, `stackwerk_node.${platform}-${arch}.node`);
  copyFileSync(built, output);
  console.log(`✓ ${output}`);
}
