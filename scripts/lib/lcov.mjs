/**
 * Reading, merging and summarizing LCOV coverage reports. CI produces one
 * report per tool and operating system; the merged report must cover 100 %
 * of lines and branches (CLAUDE.md §3.5).
 */

/** Folders the repository's source files live in (used to make paths relative). */
const SOURCE_ROOTS = ['apps/', 'crates/', 'scripts/', 'tools/'];

/**
 * Makes a report path repository-relative with forward slashes, whatever
 * machine wrote it (`C:\a\StackWerk\crates\x.rs` → `crates/x.rs`).
 */
export function normalizePath(file) {
  const slashed = file.replaceAll('\\', '/');
  for (const root of SOURCE_ROOTS) {
    if (slashed.startsWith(root)) {
      return slashed;
    }
  }
  const positions = SOURCE_ROOTS.map((root) => slashed.indexOf(`/${root}`)).filter((i) => i >= 0);
  return positions.length === 0 ? slashed : slashed.slice(Math.min(...positions) + 1);
}

function fileEntry(files, name) {
  let entry = files.get(name);
  if (entry === undefined) {
    entry = { lines: new Map(), branches: new Map() };
    files.set(name, entry);
  }
  return entry;
}

/**
 * Parses LCOV text into `files` (a Map from repository-relative path to line
 * and branch hit counts), adding to counts that are already there.
 */
export function addLcov(files, text) {
  let current = null;
  for (const raw of text.split(/\r?\n/u)) {
    const line = raw.trim();
    if (line.startsWith('SF:')) {
      current = fileEntry(files, normalizePath(line.slice(3)));
    } else if (line === 'end_of_record') {
      current = null;
    } else if (current !== null && line.startsWith('DA:')) {
      const [number, hits] = line.slice(3).split(',');
      current.lines.set(number, (current.lines.get(number) ?? 0) + Number(hits));
    } else if (current !== null && line.startsWith('BRDA:')) {
      const [number, block, branch, taken] = line.slice(5).split(',');
      const key = `${number},${block},${branch}`;
      const hits = taken === '-' ? 0 : Number(taken);
      current.branches.set(key, (current.branches.get(key) ?? 0) + hits);
    }
  }
  return files;
}

/** Merges several LCOV texts. */
export function mergeLcov(texts) {
  const files = new Map();
  for (const text of texts) {
    addLcov(files, text);
  }
  return files;
}

/** Totals and the uncovered lines and branches of merged coverage. */
export function summarize(files) {
  const totals = { lines: { found: 0, hit: 0 }, branches: { found: 0, hit: 0 } };
  const uncovered = [];
  for (const name of [...files.keys()].sort()) {
    const { lines, branches } = files.get(name);
    const missedLines = [...lines].filter(([, hits]) => hits === 0).map(([n]) => Number(n));
    const missedBranches = [...branches].filter(([, hits]) => hits === 0).map(([key]) => key);
    totals.lines.found += lines.size;
    totals.lines.hit += lines.size - missedLines.length;
    totals.branches.found += branches.size;
    totals.branches.hit += branches.size - missedBranches.length;
    if (missedLines.length > 0 || missedBranches.length > 0) {
      uncovered.push({
        file: name,
        lines: missedLines.sort((a, b) => a - b),
        branches: missedBranches,
      });
    }
  }
  return { totals, uncovered };
}

/** Percentage with two decimals (100 for an empty set). */
export function percent({ found, hit }) {
  return found === 0 ? 100 : Math.floor((hit / found) * 10_000) / 100;
}
