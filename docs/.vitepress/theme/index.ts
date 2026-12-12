import DefaultTheme from 'vitepress/theme';
import { h, type VNode } from 'vue';

import './custom.css';

/** The pre-release banner (CLAUDE.md §3.3), shown on every page until 1.0.0. */
function PreReleaseBanner(): VNode {
  return h('div', { class: 'pre-release-banner', role: 'note' }, [
    h('strong', 'Pre-release software.'),
    ' StackWerk is under active development and has not reached version 1.0.0. ',
    'Features may change, and results and project files may not be compatible between versions. ',
    'Keep your original images and do not rely on StackWerk as your only tool for important work. ',
    'Provided "as is", without warranty of any kind.',
  ]);
}

export default {
  extends: DefaultTheme,
  Layout: (): VNode => h(DefaultTheme.Layout, null, { 'layout-top': () => h(PreReleaseBanner) }),
};
