/** Fusion presets and methods, as the engine names them. */

export const PRESETS = ['insects', 'minerals', 'flowers', 'product'] as const;
export type Preset = (typeof PRESETS)[number];
export const METHODS = ['pyramid', 'depthmap', 'weighted'] as const;
export type Method = (typeof METHODS)[number];

/** The method each preset uses (crates/stackwerk-fuse/src/preset.rs). */
export const PRESET_METHOD: Record<Preset, Method> = {
  insects: 'pyramid',
  minerals: 'depthmap',
  flowers: 'weighted',
  product: 'depthmap',
};

/** A preset (with its method) or a method on its own (`preset: null`). */
export interface FusionChoice {
  readonly preset: Preset | null;
  readonly method: Method;
}
