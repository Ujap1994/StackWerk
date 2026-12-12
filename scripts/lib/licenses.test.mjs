import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import {
  checkLockfile,
  licenseAllowed,
  packageName,
  resolveDependency,
  RUNTIME_LICENSES,
  runtimeClosure,
  TOOLING_LICENSES,
} from './licenses.mjs';

describe('licenseAllowed', () => {
  it('evaluates SPDX expressions', () => {
    assert.equal(licenseAllowed('MIT', RUNTIME_LICENSES), true);
    assert.equal(licenseAllowed('GPL-3.0-only', RUNTIME_LICENSES), false);
    assert.equal(licenseAllowed('(MIT OR GPL-3.0)', RUNTIME_LICENSES), true);
    assert.equal(licenseAllowed('MIT AND GPL-2.0', RUNTIME_LICENSES), false);
    assert.equal(licenseAllowed('MIT AND (ISC OR BSD-3-Clause)', RUNTIME_LICENSES), true);
    assert.equal(licenseAllowed('Apache-2.0 WITH LLVM-exception', RUNTIME_LICENSES), true);
    assert.equal(licenseAllowed('WTFPL OR ISC', RUNTIME_LICENSES), true);
    assert.equal(licenseAllowed('BlueOak-1.0.0', RUNTIME_LICENSES), false);
    assert.equal(licenseAllowed('BlueOak-1.0.0', TOOLING_LICENSES), true);
  });

  it('never allows the GPL family or a missing license', () => {
    assert.equal(licenseAllowed('LGPL-2.1', ['LGPL-2.1']), false);
    assert.equal(licenseAllowed(undefined, TOOLING_LICENSES), false);
    assert.equal(licenseAllowed('  ', TOOLING_LICENSES), false);
  });
});

const PACKAGES = {
  '': { name: 'root' },
  'apps/desktop': { name: '@stackwerk/desktop' },
  'node_modules/@stackwerk/desktop': { link: true, resolved: 'apps/desktop' },
  'node_modules/react': { version: '19.0.0', license: 'MIT', dependencies: { scheduler: '1' } },
  'node_modules/react/node_modules/scheduler': { version: '2.0.0', license: 'MIT' },
  'node_modules/scheduler': { version: '1.0.0', license: 'MIT' },
  'node_modules/ui-lib': {
    version: '1.0.0',
    license: 'BlueOak-1.0.0',
    optionalDependencies: { 'missing-opt': '1' },
  },
  'apps/desktop/node_modules/@scope/tool': {
    version: '3.0.0',
    license: 'GPL-3.0',
    dependencies: { react: '19' },
  },
  'node_modules/no-license': { version: '0.1.0' },
};

describe('dependency resolution', () => {
  it('follows the Node.js lookup rules', () => {
    assert.equal(packageName('node_modules/a/node_modules/@s/b'), '@s/b');
    assert.equal(
      resolveDependency(PACKAGES, 'node_modules/react', 'scheduler'),
      'node_modules/react/node_modules/scheduler',
    );
    assert.equal(resolveDependency(PACKAGES, 'apps/desktop', 'react'), 'node_modules/react');
    assert.equal(
      resolveDependency(PACKAGES, 'apps/desktop', '@scope/tool'),
      'apps/desktop/node_modules/@scope/tool',
    );
    assert.equal(
      resolveDependency(PACKAGES, 'node_modules/react/node_modules/scheduler', 'ui-lib'),
      'node_modules/ui-lib',
    );
    assert.equal(resolveDependency(PACKAGES, '', 'nothing'), null);
  });

  it('collects the runtime closure', () => {
    assert.deepEqual(
      [...runtimeClosure(PACKAGES, ['react', 'ui-lib', '@scope/tool'], 'apps/desktop')].sort(),
      [
        'apps/desktop/node_modules/@scope/tool',
        'node_modules/react',
        'node_modules/react/node_modules/scheduler',
        'node_modules/ui-lib',
      ],
    );
    assert.throws(() => runtimeClosure(PACKAGES, ['nothing']), /nothing is not installed/u);
  });
});

describe('checkLockfile', () => {
  it('applies the stricter policy to shipped packages', () => {
    assert.deepEqual(checkLockfile({ packages: PACKAGES }, ['react', 'ui-lib']), [
      { name: 'ui-lib', version: '1.0.0', license: 'BlueOak-1.0.0', shipped: true },
      { name: '@scope/tool', version: '3.0.0', license: 'GPL-3.0', shipped: false },
      { name: 'no-license', version: '0.1.0', license: '(none)', shipped: false },
    ]);
  });

  it('passes the default roots', () => {
    const packages = Object.fromEntries(
      ['react', 'react-dom', 'i18next', 'react-i18next'].map((name) => [
        `node_modules/${name}`,
        { version: '1.0.0', license: 'MIT' },
      ]),
    );
    assert.deepEqual(checkLockfile({ packages }), []);
  });
});
