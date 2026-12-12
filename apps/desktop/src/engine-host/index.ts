/**
 * Engine host: runs inside an Electron utility process, loads the native
 * Rust engine and serves requests that arrive over MessagePorts.
 */
import { loadAddon } from './addon';
import { startHost } from './host';

startHost(
  process.parentPort,
  () => loadAddon(process.env['STACKWERK_NATIVE_DIR'] ?? ''),
  (code) => process.exit(code),
);
