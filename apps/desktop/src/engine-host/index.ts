/**
 * Engine host: runs inside an Electron utility process, loads the native
 * Rust engine and serves requests that arrive over MessagePorts.
 */
import { totalmem } from 'node:os';

import { loadAddon } from './addon';
import { startHost } from './host';

startHost(
  process.parentPort,
  () => loadAddon(process.env['STACKWERK_NATIVE_DIR'] ?? ''),
  (code) => process.exit(code),
  // The engine may use a quarter of the memory (it decides how many frames
  // it decodes at the same time).
  { memoryBudget: Math.floor(totalmem() / 4) },
);
