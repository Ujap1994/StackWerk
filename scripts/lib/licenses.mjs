/**
 * License policy for npm packages (CLAUDE.md §3.1). Code that ships inside
 * the app may only use the permissive licenses in RUNTIME_LICENSES. Build
 * and test tools that never ship may also use public-domain-like licenses.
 * GPL-family licenses are never allowed.
 */

/** Licenses allowed for code that ships inside the app. */
export const RUNTIME_LICENSES = [
  'MIT',
  'Apache-2.0',
  'BSD-2-Clause',
  'BSD-3-Clause',
  'ISC',
  'Zlib',
  'MPL-2.0',
];

/** Licenses additionally allowed for development tools (never shipped). */
export const TOOLING_LICENSES = [
  ...RUNTIME_LICENSES,
  '0BSD',
  'BlueOak-1.0.0',
  'CC-BY-4.0',
  'CC0-1.0',
  'MIT-0',
  'PSF-2.0',
  'Python-2.0',
  'Unlicense',
  'WTFPL',
];

/** The npm packages whose code is bundled into the app (plus their dependencies). */
export const RUNTIME_ROOTS = ['react', 'react-dom', 'i18next', 'react-i18next'];

function tokenize(expression) {
  return expression.replaceAll('(', ' ( ').replaceAll(')', ' ) ').trim().split(/\s+/u);
}

/**
 * `true` if an SPDX license expression can be satisfied with `allowed`
 * licenses (`A OR B` needs one, `A AND B` needs both).
 */
export function licenseAllowed(expression, allowed) {
  if (typeof expression !== 'string' || expression.trim() === '') {
    return false;
  }
  const tokens = tokenize(expression);
  let position = 0;
  const atom = () => {
    const token = tokens[position++];
    if (token === '(') {
      const value = or();
      position++; // ")"
      return value;
    }
    if (tokens[position] === 'WITH') {
      position += 2; // exceptions only add permissions
    }
    return allowed.includes(token) && !/GPL/u.test(token);
  };
  const and = () => {
    let value = atom();
    while (tokens[position] === 'AND') {
      position++;
      value = atom() && value;
    }
    return value;
  };
  const or = () => {
    let value = and();
    while (tokens[position] === 'OR') {
      position++;
      value = and() || value;
    }
    return value;
  };
  return or();
}

/** The package name of a lockfile path (`node_modules/a/node_modules/@s/b` → `@s/b`). */
export function packageName(path) {
  return path.slice(path.lastIndexOf('node_modules/') + 'node_modules/'.length);
}

/** Finds the lockfile path Node.js would load for `name` required from the package at `from`. */
export function resolveDependency(packages, from, name) {
  let base = from;
  for (;;) {
    const candidate = base === '' ? `node_modules/${name}` : `${base}/node_modules/${name}`;
    if (candidate in packages) {
      return candidate;
    }
    if (base === '') {
      return null;
    }
    const index = base.lastIndexOf('/node_modules/');
    base = index === -1 ? '' : base.slice(0, index);
  }
}

/** Lockfile paths of `roots` (required from `from`) and all their dependencies. */
export function runtimeClosure(packages, roots, from = '') {
  const found = new Set();
  const visit = (path) => {
    if (path === null || found.has(path)) {
      return;
    }
    found.add(path);
    const entry = packages[path];
    const names = [
      ...Object.keys(entry.dependencies ?? {}),
      ...Object.keys(entry.optionalDependencies ?? {}),
    ];
    for (const name of names) {
      visit(resolveDependency(packages, path, name));
    }
  };
  for (const root of roots) {
    const path = resolveDependency(packages, from, root);
    if (path === null) {
      throw new Error(`runtime package ${root} is not installed`);
    }
    visit(path);
  }
  return found;
}

/**
 * Checks every installed package of an npm lockfile (v3). Returns the
 * violations; an empty list means the policy holds.
 */
export function checkLockfile(lock, roots = RUNTIME_ROOTS, from = 'apps/desktop') {
  const packages = lock.packages;
  const runtime = runtimeClosure(packages, roots, from);
  const violations = [];
  for (const [path, entry] of Object.entries(packages)) {
    if (!path.includes('node_modules/') || entry.link === true) {
      continue; // the workspace itself
    }
    const shipped = runtime.has(path);
    const allowed = shipped ? RUNTIME_LICENSES : TOOLING_LICENSES;
    if (!licenseAllowed(entry.license, allowed)) {
      violations.push({
        name: packageName(path),
        version: entry.version,
        license: entry.license ?? '(none)',
        shipped,
      });
    }
  }
  return violations;
}
