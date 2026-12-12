#!/usr/bin/env node
/**
 * Merges LCOV reports (several tools, several operating systems) and fails
 * unless 100 % of lines and branches are covered.
 *
 * Usage: node scripts/coverage-gate.mjs <report.lcov>...
 */
import { readFileSync } from 'node:fs';

import { mergeLcov, percent, summarize } from './lib/lcov.mjs';

const reports = process.argv.slice(2);
if (reports.length === 0) {
  console.error('usage: coverage-gate.mjs <report.lcov>...');
  process.exit(2);
}
const { totals, uncovered } = summarize(
  mergeLcov(reports.map((file) => readFileSync(file, 'utf8'))),
);
console.log(
  `Coverage of ${reports.length} report(s): lines ${percent(totals.lines)} % ` +
    `(${totals.lines.hit}/${totals.lines.found}), branches ${percent(totals.branches)} % ` +
    `(${totals.branches.hit}/${totals.branches.found})`,
);
if (uncovered.length > 0) {
  for (const { file, lines, branches } of uncovered) {
    console.error(
      `  ${file}: lines ${lines.join(', ') || '–'}; branches ${branches.join(' ') || '–'}`,
    );
  }
  console.error('✗ coverage is below 100 %');
  process.exit(1);
}
console.log('✓ 100 % of lines and branches are covered');
