import { describe, expect, it } from 'vitest';

import { isMenuAction, isLogLevel, isOpenKind, isSaveExtension } from './api';
import { isProjectUrl, LINKS } from './links';

describe('menu actions', () => {
  it('accepts known actions only', () => {
    expect(isMenuAction('about')).toBe(true);
    expect(isMenuAction('settings')).toBe(true);
    expect(isMenuAction('disclaimer')).toBe(true);
    expect(isMenuAction('format-disk')).toBe(false);
    expect(isMenuAction(1)).toBe(false);
  });
});

describe('project links', () => {
  it('allows the repository and documentation only', () => {
    expect(isProjectUrl(LINKS.repository)).toBe(true);
    expect(isProjectUrl(LINKS.roadmap)).toBe(true);
    expect(isProjectUrl(LINKS.documentation)).toBe(true);
    expect(isProjectUrl(`${LINKS.documentation}guide/`)).toBe(true);
    expect(isProjectUrl('https://github.com/Ujap1994/StackWerkEvil')).toBe(false);
    expect(isProjectUrl('https://example.com/')).toBe(false);
    expect(isProjectUrl('file:///etc/passwd')).toBe(false);
  });

  it('validates file and log arguments', () => {
    expect(isOpenKind('files')).toBe(true);
    expect(isOpenKind('folder')).toBe(true);
    expect(isOpenKind('x')).toBe(false);
    expect(isSaveExtension('tif')).toBe(true);
    expect(isSaveExtension('exe')).toBe(false);
    expect(isLogLevel('warn')).toBe(true);
    expect(isLogLevel('debug')).toBe(false);
  });
});
