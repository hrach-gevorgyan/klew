# Security

Klew is a draft kept by one person. There is no security team and no promised
response time, but real problems are taken seriously.

## Reporting a problem

**Please do not open a public issue.** Use GitHub's private reporting: open the
[Security tab](https://github.com/hrach-gevorgyan/klew/security) and choose
**Report a vulnerability**.

**Never include real study code, data or a report made from them.** Reproduce the
problem with invented SAS.

Only the latest version is supported.

## What counts

- **Anything that makes Klew use the network.** It must never happen.
- **A file that crashes or hangs Klew**, or makes it use unlimited memory.
- **A report that runs code or loads something from outside** because of what was
  in a study's files.
- **Source code left in a report made with `--no-snippets`.**

A finding Klew missed or got wrong is an ordinary bug: open an issue.

## Worth knowing

- `audit.html` and `audit.json` contain your source code unless you use
  `--no-snippets`. Protect them as you protect the programs.
- The "code identity" in a report shows whether the code changed. It is not a
  tamper-proof seal.
