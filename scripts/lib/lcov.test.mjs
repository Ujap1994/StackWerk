import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { addLcov, mergeLcov, normalizePath, percent, summarize } from './lcov.mjs';

describe('normalizePath', () => {
  it('makes paths repository-relative on every OS', () => {
    assert.equal(
      normalizePath('/home/runner/work/StackWerk/StackWerk/crates/a/src/lib.rs'),
      'crates/a/src/lib.rs',
    );
    assert.equal(
      normalizePath('D:\\a\\StackWerk\\StackWerk\\apps\\desktop\\src\\x.ts'),
      'apps/desktop/src/x.ts',
    );
    assert.equal(normalizePath('src/main/app.ts'), 'src/main/app.ts');
    assert.equal(normalizePath('scripts/lib/lcov.mjs'), 'scripts/lib/lcov.mjs');
    assert.equal(normalizePath('/x/tools/a.js'), 'tools/a.js');
  });
});

const LINUX = `TN:
SF:/home/runner/work/StackWerk/crates/a/src/lib.rs
FN:1,f
DA:1,1
DA:2,0
BRDA:2,0,0,1
BRDA:2,0,1,-
LF:2
end_of_record
`;

const WINDOWS = `SF:C:\\a\\StackWerk\\crates\\a\\src\\lib.rs\r
DA:2,3\r
BRDA:2,0,1,2\r
end_of_record\r
`;

describe('merging', () => {
  it('adds hit counts of the same file from different machines', () => {
    const files = mergeLcov([LINUX, WINDOWS]);
    assert.deepEqual([...files.keys()], ['crates/a/src/lib.rs']);
    const { totals, uncovered } = summarize(files);
    assert.deepEqual(totals, { lines: { found: 2, hit: 2 }, branches: { found: 2, hit: 2 } });
    assert.deepEqual(uncovered, []);
  });

  it('lists what is not covered', () => {
    const { totals, uncovered } = summarize(addLcov(new Map(), LINUX));
    assert.deepEqual(totals, { lines: { found: 2, hit: 1 }, branches: { found: 2, hit: 1 } });
    assert.deepEqual(uncovered, [{ file: 'crates/a/src/lib.rs', lines: [2], branches: ['2,0,1'] }]);
  });

  it('sorts files and uncovered lines', () => {
    const text = 'SF:b.ts\nDA:9,0\nDA:3,0\nend_of_record\nSF:a.ts\nDA:1,1\nend_of_record\nDA:5,0\n';
    const { uncovered } = summarize(mergeLcov([text]));
    assert.deepEqual(uncovered, [{ file: 'b.ts', lines: [3, 9], branches: [] }]);
  });
});

describe('percent', () => {
  it('rounds down and treats nothing as complete', () => {
    assert.equal(percent({ found: 3, hit: 2 }), 66.66);
    assert.equal(percent({ found: 0, hit: 0 }), 100);
  });
});
