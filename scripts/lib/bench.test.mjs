import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { baselineFor, compare, machineKey, normalize, parseBencher } from './bench.mjs';

const OUTPUT = `Gnuplot not found
test calibration ... bench:     2,000,000 ns/iter (+/- 10,000)
test decode/png16-2mp ... bench:       5,000,000 ns/iter (+/- 1)
test lab/ssim-1mp ... bench:   1.5 ns/iter (+/- 0)
\u001b[1mtest\u001b[0m colored  ...  bench:  7 ns/iter (+/- 1)
test interrupted ... Criterion.rs ERROR: error: Failed to access file "x/sample.json"
bench:   9 ns/iter (+/- 1)
something else
`;

describe('benchmarks', () => {
  it('parses criterion bencher output', () => {
    assert.deepEqual(parseBencher(OUTPUT), {
      calibration: 2_000_000,
      'decode/png16-2mp': 5_000_000,
      'lab/ssim-1mp': 1.5,
      colored: 7,
      interrupted: 9,
    });
  });

  it('normalizes by the calibration benchmark', () => {
    const normalized = normalize(parseBencher(OUTPUT));
    assert.deepEqual(normalized['decode/png16-2mp'], { ns: 5_000_000, normalized: 2.5 });
    assert.equal(normalized.calibration.normalized, 1);
    assert.throws(() => normalize({ other: 1 }), /calibration benchmark is missing/u);
    assert.throws(() => normalize({ calibration: 0 }), /calibration/u);
  });

  it('finds regressions above the limit', () => {
    const baseline = { a: { normalized: 1 }, b: { normalized: 2 } };
    const current = { a: { normalized: 1.05 }, b: { normalized: 2.5 }, c: { normalized: 1 } };
    const { regressions, unknown } = compare(current, baseline);
    assert.deepEqual(unknown, ['c']);
    assert.equal(regressions.length, 1);
    assert.equal(regressions[0].name, 'b');
    assert.ok(Math.abs(regressions[0].change - 0.25) < 1e-12);
    assert.deepEqual(compare(current, baseline, 0.3).regressions, []);
  });
});

describe('baselines per machine', () => {
  it('keys baselines by platform and CPU', () => {
    const key = machineKey('linux-x64', '  AMD   EPYC 7763 ');
    assert.equal(key, 'linux-x64 AMD EPYC 7763');
    const file = { baselines: { [key]: { a: { normalized: 1 } } } };
    assert.deepEqual(baselineFor(file, key), { a: { normalized: 1 } });
    assert.equal(baselineFor(file, 'other'), null);
    assert.equal(baselineFor({}, key), null);
    assert.equal(baselineFor(undefined, key), null);
  });
});
