import { defineConfig } from 'vitepress';

// Documentation site (published on GitHub Pages from milestone M10).
export default defineConfig({
  title: 'StackWerk',
  description: 'Free, open-source focus stacking for macro photography',
  base: '/StackWerk/',
  lang: 'en-US',
  cleanUrls: true,
  lastUpdated: true,
  head: [
    ['link', { rel: 'icon', type: 'image/svg+xml', href: '/StackWerk/icon.svg' }],
    ['link', { rel: 'alternate icon', type: 'image/png', href: '/StackWerk/favicon.png' }],
  ],
  themeConfig: {
    logo: '/icon.svg',
    nav: [
      { text: 'Guide', link: '/guide/' },
      { text: 'Reference', link: '/reference/cli' },
      { text: 'Development', link: '/development/' },
      { text: 'Releases', link: 'https://github.com/Ujap1994/StackWerk/releases' },
    ],
    sidebar: [
      {
        text: 'User guide',
        items: [
          { text: 'Introduction', link: '/guide/' },
          { text: 'Installation', link: '/guide/installation' },
          { text: 'Getting started', link: '/guide/getting-started' },
          { text: 'Stacking a focus stack', link: '/guide/stacking' },
          { text: 'Projects', link: '/guide/projects' },
          { text: 'Commands and shortcuts', link: '/guide/commands' },
          { text: 'Settings', link: '/guide/settings' },
        ],
      },
      {
        text: 'Reference',
        items: [
          { text: 'Command-line tool', link: '/reference/cli' },
          { text: 'Menus', link: '/reference/menus' },
        ],
      },
      {
        text: 'Development',
        items: [
          { text: 'Setup and commands', link: '/development/' },
          { text: 'Architecture', link: '/development/architecture' },
          { text: 'Testing and quality gates', link: '/development/testing' },
          { text: 'Quality lab', link: '/development/quality-lab' },
          { text: 'Profiling and performance', link: '/development/profiling' },
          { text: 'Releasing', link: '/development/releasing' },
          { text: 'Provenance', link: '/PROVENANCE' },
        ],
      },
    ],
    socialLinks: [{ icon: 'github', link: 'https://github.com/Ujap1994/StackWerk' }],
    editLink: {
      pattern: 'https://github.com/Ujap1994/StackWerk/edit/main/docs/:path',
      text: 'Edit this page on GitHub',
    },
    footer: {
      message: 'Released under the MIT License.',
      copyright: 'Copyright © 2026 StackWerk contributors',
    },
    search: { provider: 'local' },
  },
});
