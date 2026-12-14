import { useState, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import { SAVE_EXTENSIONS, type SaveExtension } from '@shared/api';
import type { ExportDefaults } from '@shared/settings';

import { Modal } from '../components/Modal';
import { COLOR_SPACES, type ColorSpaceName, type ExportOptions } from './use-workspace';

/** i18n keys of the color spaces. */
const COLOR_KEYS: Record<ColorSpaceName, string> = {
  srgb: 'srgb',
  'display-p3': 'displayP3',
  'adobe-rgb-compatible': 'adobeRgbCompatible',
  prophoto: 'prophoto',
  'linear-rec2020': 'linearRec2020',
};

/** Bit depths each format supports, the default first. */
const DEPTHS: Record<SaveExtension, readonly [8 | 16 | 32, ...(8 | 16 | 32)[]]> = {
  tif: [16, 8, 32],
  png: [16, 8],
  jpg: [8],
  dng: [16, 32],
};

export function ExportDialog({
  open,
  hasDepthMap,
  defaults,
  onExport,
  onClose,
}: {
  open: boolean;
  hasDepthMap: boolean;
  /** The first choices (those of the last export). */
  defaults: ExportDefaults;
  onExport: (options: ExportOptions) => void;
  onClose: () => void;
}): ReactElement {
  const { t } = useTranslation();
  const [extension, setExtension] = useState<SaveExtension>(defaults.extension);
  const [depth, setDepth] = useState<8 | 16 | 32>(defaults.depth);
  const [colorSpace, setColorSpace] = useState<ColorSpaceName>(defaults.colorSpace);
  const [stripPersonal, setStripPersonal] = useState(defaults.stripPersonal);
  const [depthMap, setDepthMap] = useState(false);
  const depths = DEPTHS[extension];
  const bits = depths.includes(depth) ? depth : depths[0];
  return (
    <Modal open={open} title={t('export.title')} onClose={onClose} testId="export-dialog">
      <div className="form">
        <label className="control">
          <span className="control__label">{t('export.format')}</span>
          <select
            data-testid="export-format"
            value={extension}
            onChange={(event) => {
              setExtension(event.target.value as SaveExtension);
            }}
          >
            {SAVE_EXTENSIONS.map((value) => (
              <option key={value} value={value}>
                {t(`export.formats.${value}`)}
              </option>
            ))}
          </select>
        </label>
        <label className="control">
          <span className="control__label">{t('export.depth')}</span>
          <select
            data-testid="export-depth"
            value={bits}
            onChange={(event) => {
              setDepth(Number(event.target.value) as 8 | 16 | 32);
            }}
          >
            {depths.map((value) => (
              <option key={value} value={value}>
                {t(`export.bits${value}`)}
              </option>
            ))}
          </select>
        </label>
        <label className="control">
          <span className="control__label">{t('export.colorSpace')}</span>
          <select
            data-testid="export-color"
            value={colorSpace}
            disabled={extension === 'dng'}
            onChange={(event) => {
              setColorSpace(event.target.value as ColorSpaceName);
            }}
          >
            {COLOR_SPACES.map((value) => (
              <option key={value} value={value}>
                {t(`export.colorSpaces.${COLOR_KEYS[value]}`)}
              </option>
            ))}
          </select>
        </label>
        <label className="choice">
          <input
            type="checkbox"
            checked={stripPersonal}
            onChange={(event) => {
              setStripPersonal(event.target.checked);
            }}
          />
          <span>{t('export.stripPersonal')}</span>
        </label>
        {hasDepthMap ? (
          <label className="choice">
            <input
              type="checkbox"
              checked={depthMap}
              onChange={(event) => {
                setDepthMap(event.target.checked);
              }}
            />
            <span>{t('export.depthMap')}</span>
          </label>
        ) : null}
      </div>
      <div className="modal__actions">
        <button type="button" className="button" onClick={onClose}>
          {t('export.cancel')}
        </button>
        <button
          type="button"
          className="button button--primary"
          data-testid="export-choose"
          onClick={() => {
            onExport({
              extension,
              depth: bits,
              colorSpace,
              stripPersonal,
              depthMap: hasDepthMap && depthMap,
            });
          }}
        >
          {t('export.choose')}
        </button>
      </div>
    </Modal>
  );
}
