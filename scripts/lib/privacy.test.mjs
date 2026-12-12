import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { isBinary, parseDenyList, scanText } from './privacy.mjs';

const kinds = (findings) => findings.map(({ kind, match, line }) => `${line}:${kind}:${match}`);

describe('scanText', () => {
  it('finds home directories with real user names', () => {
    const text =
      'a /Users/alice/x\nb /home/bob/y\nc C:\\Users\\carol\\z\nd C:\\\\Users\\\\dave\\\\w';
    assert.deepEqual(kinds(scanText('f.md', text)), [
      '1:home directory:/Users/alice',
      '2:home directory:/home/bob',
      '3:home directory:C:\\Users\\carol',
      '4:home directory:C:\\\\Users\\\\dave',
    ]);
  });

  it('accepts placeholders and variables', () => {
    const text = '/Users/<name> /home/runner/work C:\\Users\\<name> /Users/Shared /home/$USER';
    assert.deepEqual(scanText('f.md', text), []);
  });

  it('finds personal e-mail addresses only', () => {
    const text = [
      'someone@mail.example.de',
      '123+bot@users.noreply.github.com',
      'a@example.com',
      'git@github.com:org/repo',
      'lefthook@2.3.2',
      '@types/node',
    ].join('\n');
    assert.deepEqual(kinds(scanText('f.md', text)), ['1:e-mail address:someone@mail.example.de']);
    assert.deepEqual(scanText('THIRD_PARTY_NOTICES.md', 'Copyright <someone@mail.example.de>'), []);
  });

  it('finds tokens and keys', () => {
    const token = `ghp_${'a'.repeat(36)}`;
    const text = `${token}\n-----BEGIN OPENSSH PRIVATE KEY-----\nAKIAABCDEFGHIJKLMNOP`;
    assert.deepEqual(
      scanText('f', text).map((finding) => finding.kind),
      ['GitHub token', 'private key', 'AWS access key'],
    );
  });

  it('finds terms of the local deny list, ignoring case', () => {
    assert.deepEqual(kinds(scanText('f', 'Hello SECRETNAME and secretname', ['SecretName'])), [
      '1:denied term:SECRETNAME',
      '1:denied term:secretname',
    ]);
  });
});

describe('helpers', () => {
  it('parses the deny list', () => {
    assert.deepEqual(parseDenyList('# comment\nname  # trailing\n\nab\r\nmachine-01\n'), [
      'name',
      'machine-01',
    ]);
  });

  it('recognizes binary files', () => {
    assert.equal(isBinary(Buffer.from([1, 0, 2])), true);
    assert.equal(isBinary(Buffer.from('text')), false);
  });
});
