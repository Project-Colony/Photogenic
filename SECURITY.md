# Security Policy

Photogenic has no network code. It reads pictures that can come from anywhere, the
clipboard, its own preferences and what the desktop says of its windows. It writes
captures, its preferences, what can still be changed in a photo and a log.

What is in scope:

- a hidden pixel that can be found again: under a mask, outside a crop or in a band that
  was cut out, in a saved file, the clipboard, a thumbnail or the files that Photogenic
  keeps
- a picture, a preferences file or a kept file that crashes the program, hangs it or makes
  it write anywhere else
- a file replaced without a question, or readable by other users of the computer when the
  README says that only you can open it

## Supported versions

Only the **latest release** receives security fixes. The fix for a vulnerability is the
next release, not a patch to an older one. Before the first release, report against the
`main` branch.

## Reporting a vulnerability

Please report vulnerabilities **privately** via
[GitHub Security Advisories](https://github.com/Project-Colony/Photogenic/security/advisories/new)
("Report a vulnerability"). Do not open a public issue for exploitable bugs.

Include the version (`photogenic --version`) or the commit, the platform and the steps or
the file that reproduce it. The report stays private until a fix is out.
