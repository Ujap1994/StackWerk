/**
 * Benchmark results: parsing criterion's bencher output, normalizing by the
 * calibration benchmark and comparing with a baseline.
 */

/** The benchmark every other one is divided by. */
export const CALIBRATION = 'calibration';

/** Allowed slowdown before CI fails (ROADMAP §5.1: 10 %). */
export const MAX_REGRESSION = 0.1;

/** Removes ANSI color codes. */
export function stripAnsi(text) {
  // eslint-disable-next-line no-control-regex -- ANSI escape sequences start with ESC
  return text.replace(/\u001b\[[0-9;]*m/gu, '');
}

/**
 * Parses criterion's bencher output: `test name ... bench: 1,234 ns/iter`.
 * Criterion may print a message between the name and the timing, even across
 * lines, so the two are matched separately.
 */
export function parseBencher(text) {
  const results = {};
  const pattern = /test\s+(\S+)\s+\.\.\.[\s\S]*?bench:\s+([\d,.]+)\s+ns\/iter/gu;
  for (const match of stripAnsi(text).matchAll(pattern)) {
    results[match[1]] = Number(match[2].replaceAll(',', ''));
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

/** The key of a machine in the baseline file: platform and CPU model. */
export function machineKey(platform, cpu) {
  return `${platform} ${cpu.trim().replace(/\s+/gu, ' ')}`;
}

/** The baseline results for one machine, or null if there are none. */
export function baselineFor(file, key) {
  return file?.baselines?.[key] ?? null;
}
