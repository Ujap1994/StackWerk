/**
 * Benchmark results: parsing criterion's bencher output, normalizing by the
 * calibration benchmark and comparing with a baseline.
 */

/** The benchmark every other one is divided by. */
export const CALIBRATION = 'calibration';

/** Allowed slowdown before CI fails (ROADMAP §5.1: 10 %). */
export const MAX_REGRESSION = 0.1;

/** Parses lines like `test name ... bench: 1,234 ns/iter (+/- 56)`. */
export function parseBencher(text) {
  const results = {};
  for (const line of text.split(/\r?\n/u)) {
    const match = /^test (\S+) \.\.\. bench:\s+([\d,.]+) ns\/iter/u.exec(line);
    if (match !== null) {
      results[match[1]] = Number(match[2].replaceAll(',', ''));
    }
  }
  return results;
}

/** Divides every timing by the calibration timing. */
export function normalize(results) {
  const calibration = results[CALIBRATION];
  if (calibration === undefined || calibration <= 0) {
    throw new Error('the calibration benchmark is missing');
  }
  return Object.fromEntries(
    Object.entries(results).map(([name, ns]) => [name, { ns, normalized: ns / calibration }]),
  );
}

/**
 * Compares normalized timings with a baseline. Returns the benchmarks that
 * became slower by more than `limit`, and those without a baseline value.
 */
export function compare(current, baseline, limit = MAX_REGRESSION) {
  const regressions = [];
  const unknown = [];
  for (const [name, { normalized }] of Object.entries(current)) {
    const before = baseline[name]?.normalized;
    if (before === undefined) {
      unknown.push(name);
    } else if (normalized > before * (1 + limit)) {
      regressions.push({ name, before, after: normalized, change: normalized / before - 1 });
    }
  }
  return { regressions, unknown };
}
