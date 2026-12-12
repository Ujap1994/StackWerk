/** Public web addresses of the project. */
export const LINKS = {
  repository: 'https://github.com/Ujap1994/StackWerk',
  documentation: 'https://ujap1994.github.io/StackWerk/',
  issues: 'https://github.com/Ujap1994/StackWerk/issues',
  releases: 'https://github.com/Ujap1994/StackWerk/releases',
  roadmap: 'https://github.com/Ujap1994/StackWerk/blob/main/ROADMAP.md',
  license: 'https://github.com/Ujap1994/StackWerk/blob/main/LICENSE',
} as const;

const PREFIXES = [`${LINKS.repository}/`, LINKS.documentation];

/** `true` for the project's own pages (the only links the app opens in a browser). */
export function isProjectUrl(url: string): boolean {
  return url === LINKS.repository || PREFIXES.some((prefix) => url.startsWith(prefix));
}
