// @ts-check
import eslint from '@eslint/js';
import comments from '@eslint-community/eslint-plugin-eslint-comments/configs';
import eslintReact from '@eslint-react/eslint-plugin';
import prettier from 'eslint-config-prettier';
import reactHooks from 'eslint-plugin-react-hooks';
import globals from 'globals';
import tseslint from 'typescript-eslint';

import stackwerk from './tools/eslint-plugin-stackwerk/index.js';

export default tseslint.config(
  {
    // Generated output is never linted.
    ignores: [
      '**/node_modules/**',
      'third_party/**',
      '**/out/**',
      '**/dist/**',
      '**/release/**',
      '**/target/**',
      '**/coverage/**',
      '**/test-results/**',
      '**/playwright-report/**',
      'docs/.vitepress/cache/**',
      'docs/.vitepress/dist/**',
    ],
  },
  eslint.configs.recommended,
  ...tseslint.configs.strictTypeChecked,
  ...tseslint.configs.stylisticTypeChecked,
  comments.recommended,
  {
    languageOptions: {
      parserOptions: {
        projectService: {
          allowDefaultProject: ['*.js', 'scripts/*.mjs', 'scripts/lib/*.mjs', 'tools/*/*.js'],
        },
        tsconfigRootDir: import.meta.dirname,
      },
    },
    linterOptions: { reportUnusedDisableDirectives: 'error' },
    rules: {
      // Every suppression must explain itself.
      '@eslint-community/eslint-comments/require-description': 'error',
      '@eslint-community/eslint-comments/no-unlimited-disable': 'error',
      '@typescript-eslint/consistent-type-imports': 'error',
      '@typescript-eslint/explicit-module-boundary-types': 'error',
      '@typescript-eslint/no-import-type-side-effects': 'error',
      '@typescript-eslint/switch-exhaustiveness-check': 'error',
      '@typescript-eslint/restrict-template-expressions': ['error', { allowNumber: true }],
      '@typescript-eslint/no-unused-vars': [
        'error',
        { argsIgnorePattern: '^_', varsIgnorePattern: '^_', caughtErrors: 'none' },
      ],
      eqeqeq: ['error', 'always'],
      'no-console': 'error',
      'prefer-const': 'error',
    },
  },
  {
    // Electron's static factories return real instances, but its type
    // declarations make this rule report them.
    files: ['apps/desktop/src/main/**/*.ts'],
    rules: { '@typescript-eslint/no-unsafe-class-instance-assignment': 'off' },
  },
  {
    // Node scripts and tooling.
    files: ['scripts/**/*.mjs', 'tools/**/*.js', 'tools/**/*.mjs', '*.js'],
    languageOptions: { globals: globals.node },
    rules: { 'no-console': 'off' },
  },
  {
    // React UI: hooks rules, React best practices, no hard-coded UI text.
    files: ['apps/desktop/src/renderer/**/*.{ts,tsx}'],
    ...eslintReact.configs['strict-type-checked'],
    languageOptions: { globals: globals.browser },
  },
  {
    files: ['apps/desktop/src/renderer/**/*.{ts,tsx}'],
    plugins: { 'react-hooks': reactHooks, stackwerk },
    rules: {
      ...reactHooks.configs.flat['recommended-latest'].rules,
      'stackwerk/no-literal-ui-text': 'error',
    },
  },
  {
    // Tests may use non-null assertions and loose typing on fixtures.
    files: [
      '**/*.test.ts',
      '**/*.test.tsx',
      'apps/desktop/test/**/*.ts',
      'apps/desktop/e2e/**/*.ts',
    ],
    rules: {
      '@typescript-eslint/no-non-null-assertion': 'off',
      '@typescript-eslint/explicit-module-boundary-types': 'off',
      'stackwerk/no-literal-ui-text': 'off',
    },
  },
  {
    // Plain JavaScript files are not type-checked.
    files: ['**/*.js', '**/*.mjs'],
    ...tseslint.configs.disableTypeChecked,
  },
  {
    files: ['**/*.js', '**/*.mjs'],
    rules: { '@typescript-eslint/explicit-module-boundary-types': 'off' },
  },
  prettier,
);
