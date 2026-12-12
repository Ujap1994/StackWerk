import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';

import type { NativeEngine } from './host';

/**
 * File names the native engine may have in `directory`, best match first:
 * the exact platform/architecture build, then a macOS universal build.
 */
export function addonCandidates(
  directory: string,
  platform: string = process.platform,
  arch: string = process.arch,
): string[] {
  return [
    join(directory, `stackwerk_node.${platform}-${arch}.node`),
    join(directory, `stackwerk_node.${platform}-universal.node`),
  ];
}

/** Returns the first existing native engine file, or `undefined`. */
export function findAddon(directory: string): string | undefined {
  return addonCandidates(directory).find((candidate) => existsSync(candidate));
}

/** Loads the native engine from `directory`; throws if it is missing. */
export function loadAddon(directory: string): NativeEngine {
  const file = findAddon(directory);
  if (file === undefined) {
    throw new Error(`native engine not found in "${directory}"`);
  }
  const require = createRequire(import.meta.url);
  return require(file) as NativeEngine;
}
