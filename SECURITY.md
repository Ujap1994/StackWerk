# Security policy

## Supported versions

StackWerk is pre-release software (below version 1.0.0). Security fixes are
made for the **latest release only**. Please update before you report a
problem.

## Reporting a vulnerability

Please **do not** open a public issue for security problems.

Report them privately with the **Report a vulnerability** button on the
repository's Security tab, or directly through GitHub's
[security advisory form](https://github.com/Ujap1994/StackWerk/security/advisories/new).
Only the maintainers see the report until a fix is published. Include:

- the StackWerk version and your operating system and architecture;
- what you did, what happened and what you expected;
- a minimal file or command that reproduces the problem, if you have one
  (please remove personal metadata such as GPS positions or camera serial
  numbers from sample images first).

You will get an answer within a few days. Once a fix is released, the advisory
is published with credit to the reporter unless you prefer to stay anonymous.

## Security model

- The user interface runs in a sandboxed renderer with context isolation and
  without Node.js integration; it talks to the rest of the app only through a
  small, typed preload API.
- The image engine runs in a separate, crash-isolated utility process. Image
  decoders are fuzzed: a corrupt file must never crash the app.
- StackWerk loads no remote content, has no telemetry and works fully offline.
- Original images are opened read-only and are never modified.
