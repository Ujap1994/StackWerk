import { describe, expect, it } from 'vitest';

import {
  createTranslator,
  de,
  effectiveLanguage,
  en,
  LANGUAGE_SETTINGS,
  LANGUAGES,
  resources,
  systemLanguage,
  translationKeys,
} from '.';

function values(tree: object): string[] {
  return Object.values(tree).flatMap((value: unknown) =>
    typeof value === 'object' && value !== null ? values(value) : [String(value)],
  );
}

describe('translations', () => {
  it('German and English have exactly the same keys', () => {
    expect(translationKeys(de)).toEqual(translationKeys(en));
  });

  it('no text is empty', () => {
    for (const language of LANGUAGES) {
      for (const text of values(resources[language].translation)) {
        expect(text.trim()).not.toBe('');
      }
    }
  });

  it('the English disclaimer is the required wording', () => {
    expect(en.disclaimer.body).toBe(
      'StackWerk is under active development and has not reached version 1.0.0. Features may change, and results and project files may not be compatible between versions. Keep your original images and do not rely on StackWerk as your only tool for important work. Provided "as is", without warranty of any kind.',
    );
  });

  it('interpolation placeholders match between languages', () => {
    const placeholders = (tree: object) =>
      translationKeys(tree).map((key) => {
        const text = key
          .split('.')
          .reduce<unknown>((node, part) => (node as Record<string, unknown>)[part], tree);
        return [
          key,
          String(text)
            .match(/\{\{\w+\}\}/gu)
            ?.sort() ?? [],
        ];
      });
    expect(placeholders(de)).toEqual(placeholders(en));
  });
});

describe('translationKeys', () => {
  it('lists nested keys sorted', () => {
    expect(translationKeys({ b: 'x', a: { d: 'y', c: 'z' } })).toEqual(['a.c', 'a.d', 'b']);
  });
});

describe('languages', () => {
  it('settings offer the system language and every UI language', () => {
    expect(LANGUAGE_SETTINGS).toEqual(['system', 'en', 'de']);
  });

  it.each([
    [['de-DE'], 'de'],
    [['de_AT', 'en-US'], 'de'],
    [['fr-FR', 'DE-CH'], 'de'],
    [['en-GB'], 'en'],
    [['fr-FR', 'it-IT'], 'en'],
    [[], 'en'],
  ])('system preference %j → %s', (preferred, expected) => {
    expect(systemLanguage(preferred)).toBe(expected);
  });

  it('the setting wins over the system language', () => {
    expect(effectiveLanguage('system', 'de')).toBe('de');
    expect(effectiveLanguage('en', 'de')).toBe('en');
    expect(effectiveLanguage('de', 'en')).toBe('de');
  });

  it('creates synchronous translators', () => {
    expect(createTranslator('de')('menu.about')).toBe('Über StackWerk');
    expect(createTranslator('en')('menu.about')).toBe('About StackWerk');
    expect(createTranslator('en')('settings.system', { language: 'Deutsch' })).toBe(
      'System default (Deutsch)',
    );
  });
});
