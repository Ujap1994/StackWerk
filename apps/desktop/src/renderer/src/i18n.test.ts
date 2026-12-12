import { describe, expect, it } from 'vitest';

import { createI18n } from './i18n';

describe('UI i18n', () => {
  it('starts in English by default and in the requested language', () => {
    expect(createI18n().t('welcome.title')).toBe('Welcome to StackWerk');
    expect(createI18n('de').t('welcome.title')).toBe('Willkommen bei StackWerk');
  });
});
