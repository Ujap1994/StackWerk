import type { TFunction } from 'i18next';

import type { Method, Preset } from './model';

/** The name of a fusion setting: the method, and the subject of a preset. */
export function fusionLabel(t: TFunction, method: Method, preset: Preset | null): string {
  const name = t(`inspector.methods.${method}`);
  return preset === null ? name : `${name} · ${t(`inspector.presets.${preset}`)}`;
}
