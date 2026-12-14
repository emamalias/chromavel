# Security

Threat model and required controls. Controls are implemented in the milestone that introduces the affected component; each relevant specification must reference the sections here.

## Assets worth protecting

| Asset | Why |
| --- | --- |
| User documents and uploaded files | Confidential work, sometimes unreleased commercial material |
| Accounts and sessions | Access to the above |
| The user's device | The editor parses hostile files and (later) runs third-party plugins |
| Server infrastructure | Runs rendering on untrusted documents; holds provider secrets |
| Integrity of releases | Users and self-hosters run what the project ships |

## Trust boundaries

```mermaid
flowchart LR
    Files["Imported files<br/>(untrusted)"] --> Parsers
    Plugins["Plugins<br/>(untrusted)"] --> Sandbox
    subgraph Client["Browser"]
        Parsers["Decoders / importers<br/>(WebAssembly)"] --> Engine
        Sandbox["Plugin sandbox"] --> Engine
        Engine --> UI
    end
    UI <-->|"authenticated API"| Server
    Shared["Shared links / collaborators<br/>(partially trusted)"] --> Server
    Server --> Jobs["Render and AI jobs<br/>(process untrusted documents)"]
    Server --> Providers["External providers"]
```

## Untrusted content

Every imported file is hostile until proven otherwise. This applies in the browser, in the CLI and on the server.

| Threat | Control |
| --- | --- |
| Memory corruption in parsers | Parsers are safe Rust; `unsafe` is forbidden in importer code; any C dependency needs explicit approval and sandboxing consideration |
| Decompression bombs (images, ZIP, fonts) | Check declared dimensions and sizes before allocating; cap decoded bytes, entry count, total uncompressed size and compression ratio |
| Algorithmic denial of service | Time and memory budgets per import; cancellable jobs |
| Path traversal in archives | Never use archive paths as file system paths; accept only expected entry names |
| Malicious SVG | Treat as data: no script execution, no external references, no entity expansion; convert to nodes through a strict parser; never insert SVG into the application DOM |
| Malicious fonts | Parse with a memory-safe font library; never hand untrusted font bytes to the operating system or browser font engine |
| Document-level abuse | Validate documents on load: node count, nesting depth, numeric ranges, referenced assets present; reject or clamp |
| Metadata leaks | Strip location and personal metadata from exports by default |

**Fuzzing** is required for every parser and for document loading before the format ships ([testing-strategy.md](../development/testing-strategy.md#fuzzing)).

## Client-side controls

| Area | Control |
| --- | --- |
| Content security policy | Strict policy: no inline script, no `eval` except what WebAssembly requires, explicit `connect-src`, `worker-src` and `img-src`; `frame-src` limited to the plugin UI origin |
| Dependencies | Lockfiles, pinned versions, automated audit, review of new dependencies |
| Local data | Stored per origin by the browser; not encrypted beyond the platform's protection; users are told that browser storage is not a backup |
| Clipboard | Read only on user gesture; pasted HTML and SVG are treated as untrusted input |
| Links and embeds | User-provided URLs are never fetched automatically by the client without an explicit action |

## Authentication

Applies from M6.2.

| Topic | Requirement |
| --- | --- |
| Passwords | Argon2id with per-user salt and tuned parameters; minimum length; breached-password check optional and local |
| Sessions | Random opaque identifiers stored server-side; cookies `HttpOnly`, `Secure`, `SameSite=Lax`; rotation on login and privilege change; idle and absolute timeouts; revocation list per user |
| Cross-site request forgery | Same-site cookies plus a required custom header on state-changing requests |
| Single sign-on | OpenID Connect authorization code flow with PKCE; validate issuer, audience, nonce and signature; map identities by issuer and subject, never by email alone |
| Multi-factor | Time-based one-time passwords as a later option; SSO deployments delegate it to the identity provider |
| Tokens | Personal access tokens shown once, stored hashed, scoped, expiring, revocable |
| Brute force | Rate limits per account and IP address; generic error messages |
| Account recovery | Single-use, short-lived tokens; do not reveal whether an email exists |

## Authorization

| Requirement | Detail |
| --- | --- |
| Deny by default | Handlers must obtain an authorization decision from the policy layer; a lint or test fails routes without one |
| Tenant isolation | Every workspace-scoped query is filtered by workspace; verified by tests that attempt cross-tenant access for every endpoint |
| Role checks in services | Not only in the UI or the router |
| Object references | Identifiers are unguessable but never treated as proof of access |
| Share links | High-entropy tokens, role-limited, revocable, optional expiry and password; no indexing headers |
| Administrative actions | Recorded in the audit log |

## Serving user content

- Uploaded and generated files are served from a **separate origin** from the application, with `Content-Disposition`, `X-Content-Type-Options: nosniff` and a restrictive content security policy, so a malicious file cannot run in the application's origin.
- Content types are determined by sniffing on upload against an allow-list, not from the client.
- SVG uploads are stored as assets but only ever rendered through the engine or rasterized thumbnails.
- Download URLs are short-lived signed URLs or go through an authenticated proxy.

## Outbound requests

The server makes outbound requests for identity providers, stock providers, AI providers, URL imports and (later) webhooks.

| Threat | Control |
| --- | --- |
| Server-side request forgery | Resolve and validate destinations; block private, loopback and link-local ranges; re-validate after redirects; allow-list provider hosts where possible |
| Secret leakage | Provider keys stay on the server, encrypted at rest with a key from configuration; never sent to clients; redacted in logs |
| Data disclosure to providers | AI features state clearly what is sent; operators can disable every outbound integration ([PR-24](../product/product-requirements.md#platform)) |
| Response abuse | Size and time limits on responses; treat returned files as untrusted content |

## Server-side rendering jobs

Documents rendered on the server are untrusted input executing inside the engine.

- Limits on output dimensions, node count, time and memory per job.
- Jobs run in a worker role that can be deployed with reduced privileges, no access to the database credentials beyond what the job needs, and no outbound network.
- A crashing job cannot take down the API role.

## Plugins

From Phase 12; design in [plugin-architecture.md](plugin-architecture.md).

| Threat | Control |
| --- | --- |
| Data theft | Capability-based API; no ambient network; per-origin network permission through a host proxy |
| Document corruption | Writes only as validated transactions |
| UI spoofing and phishing | Plugin UI confined to clearly labeled panels and dialogs in sandboxed iframes on a separate origin |
| Resource exhaustion | Time and memory limits; termination |
| Supply chain | Pinned hashes, optional signatures, curated registry, administrator control per workspace |

## Collaboration

From Phase 9.

- Every incoming op is validated and authorized on the server; clients are never trusted to enforce roles.
- Per-connection rate limits and message size limits.
- Presence data exposes only what the role allows.
- Comment content is rendered as text, never as HTML.

## Supply chain and build integrity

| Control | Tooling |
| --- | --- |
| Vulnerability audit | `cargo audit` or `cargo deny advisories`; `pnpm audit` |
| License policy | `cargo deny` allow-list; equivalent check for npm packages |
| Banned or duplicate crates | `cargo deny bans` |
| Reproducibility | Lockfiles committed; pinned toolchains |
| CI hardening | Least-privilege tokens, pinned action versions, no secrets on untrusted pull requests |
| Releases | Built in CI from tagged commits; checksums published; container images signed |
| `unsafe` policy | Forbidden by default at crate level; allowed only in designated modules with a written safety justification and review |

## Privacy

- **No telemetry by default.** Any usage analytics or crash reporting is opt-in, documented, and absent from self-hosted builds unless enabled.
- **No third-party requests from the client by default**: fonts, icons and scripts are self-hosted ([OQ-16](open-questions.md#oq-16-font-catalog-hosting)).
- **Data minimization:** the server stores what it needs; logs exclude document content and personal data beyond identifiers.
- **Export and deletion:** users can export all their data and delete their account; deletion removes blobs once unreferenced.
- **Local-first mode** sends nothing anywhere.

## Vulnerability handling

- [`SECURITY.md`](../../SECURITY.md) defines the private reporting channel: GitHub private vulnerability reporting.
- Coordinated disclosure; fixes released with advisories.
- Security-relevant changes are noted in release notes.

## Security review checkpoints

| When | What |
| --- | --- |
| Each importer milestone | Limits, fuzzing, review against [Untrusted content](#untrusted-content) |
| M6.2 | Authentication review |
| M6.3 – M6.7 | Tenant-isolation tests for every endpoint |
| M6.9 | Self-hosting hardening guide |
| M9.5 | Collaboration protocol review |
| M12.2 | Plugin sandbox review, ideally external |
| Before v1.0 | Full threat-model revision of this document |
