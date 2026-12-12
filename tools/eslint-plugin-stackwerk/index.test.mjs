import { describe, it } from 'node:test';

import { RuleTester } from 'eslint';

import plugin from './index.js';

RuleTester.describe = describe;
RuleTester.it = it;

const tester = new RuleTester({
  languageOptions: { parserOptions: { ecmaFeatures: { jsx: true } } },
});

tester.run('no-literal-ui-text', plugin.rules['no-literal-ui-text'], {
  valid: [
    'const a = <p>{t("x")}</p>;',
    'const a = <p> · </p>;',
    'const a = <p>  </p>;',
    'const a = <img alt={t("logo")} />;',
    'const a = <img alt="" />;',
    'const a = <div data-testid="engine-status" />;',
    'const a = <div title={42} />;',
    'const a = <div aria-label />;',
    'const a = <Foo.Bar title={x} />;',
    'const a = <div {...props} />;',
    'const a = <div xlink:href="x" />;',
  ],
  invalid: [
    { code: 'const a = <p>Hello</p>;', errors: [{ messageId: 'literal' }] },
    { code: 'const a = <p>Größe</p>;', errors: [{ messageId: 'literal' }] },
    { code: 'const a = <img alt="Logo" />;', errors: [{ messageId: 'literal' }] },
    { code: 'const a = <button aria-label="Close" />;', errors: [{ messageId: 'literal' }] },
  ],
});
