# Security Policy

## Supported versions

Chromavel has not made a release yet. Until the first release, only the `main` branch receives security fixes. This section will list supported release lines once they exist ([release-strategy.md](docs/development/release-strategy.md)).

## Reporting a vulnerability

**Do not open a public issue, discussion or pull request for a security problem.**

Report it privately through GitHub: open the [Security tab](https://github.com/emamalias/chromavel/security) of the repository and choose **Report a vulnerability**, or go directly to [the advisory form](https://github.com/emamalias/chromavel/security/advisories/new). Only the maintainers can see the report.

Please include:

- The affected component (engine, web app, CLI, server) and commit or version.
- Steps to reproduce, and a file or input that triggers the problem if one exists. Files that crash or hang a parser are welcome; attach them to the private report, never to a public issue.
- The impact you expect: what an attacker can read, change or disrupt.

## What happens next

1. A maintainer acknowledges the report and confirms whether it is accepted as a vulnerability.
2. The fix is developed privately in the advisory.
3. The fix is released together with a published advisory (coordinated disclosure), and the change is noted in the release notes. Reporters are credited unless they prefer otherwise.

## Scope

In scope: anything that lets untrusted input (project files, images, fonts, SVG, bridge messages, and later network requests and plugins) crash, hang, read or modify data it should not, or execute code. The threat model and the controls the project commits to are in [docs/architecture/security.md](docs/architecture/security.md).
