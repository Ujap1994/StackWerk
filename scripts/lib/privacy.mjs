/**
 * Finds personal data that must never reach GitHub (CLAUDE.md §3.2): home
 * directory paths with real user names, e-mail addresses, access tokens and
 * private keys, plus any extra terms from a local, git-ignored deny list.
 */

/** Placeholder user names that may appear in documentation. */
const PLACEHOLDER_USERS = new Set(['runner', 'shared', 'user', 'username', 'me', 'you', 'name']);

/** E-mail domains that are not personal. */
const ALLOWED_EMAIL_DOMAINS = [
  'users.noreply.github.com',
  'noreply.github.com',
  'example.com',
  'example.org',
  'example.net',
];

const HOME_PATH = /(?:\/Users\/|\/home\/|[A-Za-z]:\\{1,2}Users\\{1,2})([^\s/\\'"`<>)]+)/gu;
const EMAIL = /[A-Za-z0-9._%+-]+@((?:[A-Za-z0-9-]+\.)+[A-Za-z]{2,})\b/gu;
const SECRETS = [
  { kind: 'GitHub token', pattern: /\bgh[pousr]_[A-Za-z0-9]{30,}\b/gu },
  { kind: 'private key', pattern: /-----BEGIN [A-Z ]*PRIVATE KEY-----/gu },
  { kind: 'AWS access key', pattern: /\bAKIA[0-9A-Z]{16}\b/gu },
];

/** Files whose third-party license texts legitimately contain authors' e-mail addresses. */
const LICENSE_TEXT_FILES = /(^|\/)THIRD_PARTY_NOTICES\.md$/u;

function lineOf(text, index) {
  return text.slice(0, index).split('\n').length;
}

function emailAllowed(address, domain) {
  const lower = domain.toLowerCase();
  return (
    ALLOWED_EMAIL_DOMAINS.some((allowed) => lower === allowed || lower.endsWith(`.${allowed}`)) ||
    address.toLowerCase().startsWith('git@')
  );
}

/**
 * Returns the findings in one file: `{ file, line, kind, match }`.
 * `denyTerms` are extra words (case-insensitive) from the local deny list.
 */
export function scanText(file, text, denyTerms = []) {
  const findings = [];
  const add = (kind, match, index) => {
    findings.push({ file, line: lineOf(text, index), kind, match });
  };
  for (const match of text.matchAll(HOME_PATH)) {
    if (!PLACEHOLDER_USERS.has(match[1].toLowerCase()) && !match[1].startsWith('$')) {
      add('home directory', match[0], match.index);
    }
  }
  if (!LICENSE_TEXT_FILES.test(file)) {
    for (const match of text.matchAll(EMAIL)) {
      if (!emailAllowed(match[0], match[1])) {
        add('e-mail address', match[0], match.index);
      }
    }
  }
  for (const { kind, pattern } of SECRETS) {
    for (const match of text.matchAll(pattern)) {
      add(kind, match[0], match.index);
    }
  }
  const lower = text.toLowerCase();
  for (const term of denyTerms) {
    let index = lower.indexOf(term.toLowerCase());
    while (index !== -1) {
      add('denied term', text.slice(index, index + term.length), index);
      index = lower.indexOf(term.toLowerCase(), index + term.length);
    }
  }
  return findings;
}

/** Terms from the local deny list: one per line, `#` starts a comment. */
export function parseDenyList(text) {
  return text
    .split(/\r?\n/u)
    .map((line) => line.replace(/#.*/u, '').trim())
    .filter((line) => line.length >= 3);
}

/** `true` for files that are not text (they contain a NUL byte). */
export function isBinary(buffer) {
  return buffer.includes(0);
}
