# API Design

Conventions and resource outline for the server API (Phase 6 onward). Endpoint-level detail is written in the specification of the milestone that introduces each resource, and the generated OpenAPI document becomes the reference once code exists. Architecture: [backend-architecture.md](backend-architecture.md).

This document covers the **server API**. The engine's own interface is the bridge ([SPEC-ENG-003](../specifications/engine/engine-bridge.md)).

## Style decision

| Style | Verdict | Reason |
| --- | --- | --- |
| **REST with JSON** | Chosen | Resource-shaped domain, cacheable, simple clients, good tooling, natural for third-party automation |
| GraphQL | Rejected | Flexible querying is not needed; complicates authorization, caching and rate limiting |
| gRPC | Rejected | Poor browser fit; no advantage for this workload |
| WebSocket | Used for real-time only | Collaboration, presence, job progress |

## Conventions

| Topic | Rule |
| --- | --- |
| Base path | `/api/v1` |
| Versioning | Major version in the path. Additive changes do not bump it. Breaking changes create `/api/v2` and a deprecation period. |
| Format | JSON, UTF-8, `snake_case` field names |
| Identifiers | UUID strings; asset blobs addressed by SHA-256 hex |
| Timestamps | RFC 3339 in UTC |
| Collections | Cursor pagination: `?limit=&cursor=`; responses include `next_cursor` |
| Filtering and sorting | Explicit, documented query parameters per collection; no generic query language |
| Partial update | `PATCH` with a JSON merge patch |
| Custom actions | `POST /resource/{id}:action` |
| Idempotency | `Idempotency-Key` header honored on `POST` that creates resources or starts jobs |
| Concurrency | `ETag` and `If-Match` on mutable resources; project saves carry `base_version_id` |
| Errors | `application/problem+json` (RFC 9457) with a stable `code`, human `title`, `detail`, and field errors |
| Long operations | Return `202` with a job resource; progress by polling or WebSocket |
| Rate limiting | `429` with `Retry-After`; limits per user, token and IP address |
| Localization | Error `code` is stable; messages are English; clients localize by code |

### Error shape

```json
{
  "type": "https://chromavel.example/problems/version-conflict",
  "title": "Project was changed elsewhere",
  "status": 409,
  "code": "project.version_conflict",
  "detail": "The base version is no longer the current version.",
  "current_version_id": "0193…"
}
```

## Authentication

| Client | Mechanism |
| --- | --- |
| First-party web app | Session cookie: `HttpOnly`, `Secure`, `SameSite=Lax`; CSRF protection through a custom header requirement on state-changing requests |
| CLI, scripts, integrations | Personal access tokens with scopes and expiry, sent as `Authorization: Bearer` |
| Single sign-on | OpenID Connect authorization code flow with PKCE; the result is a normal session |
| Shared links (Phase 9) | Unguessable capability token in the URL, mapped to a role on one project |

Details and threat considerations: [security.md](security.md#authentication).

## Authorization

- Every request resolves an **actor** (user, token or share link) and a **scope** (workspace, sometimes project).
- Roles: `owner`, `admin`, `editor`, `viewer` at organization or workspace level; per-project overrides arrive with sharing in Phase 9.
- Token scopes restrict what a token may do regardless of its owner's role (for example `projects:read`, `render:run`).
- Not-found is returned instead of forbidden when the caller may not know that a resource exists.

## Resources

Introduced by the milestone shown. Paths are indicative until specified.

| Resource | Path prefix | Operations | Milestone |
| --- | --- | --- | --- |
| Service metadata | `/meta` | Version, enabled features, limits | M6.1 |
| Authentication | `/auth` | Register, log in, log out, OpenID Connect callbacks, password reset | M6.2 |
| Current user | `/me` | Profile, preferences, tokens | M6.2 |
| Workspaces | `/workspaces` | List, read, update | M6.2, M6.7 |
| Projects | `/workspaces/{id}/projects` | Create, list, read, rename, move, trash, restore | M6.3 |
| Project versions | `/projects/{id}/versions` | Create (save), list, read document, restore | M6.3 |
| Folders | `/workspaces/{id}/folders` | Create, list, rename, delete | M6.3 |
| Asset blobs | `/workspaces/{id}/blobs` | Prepare, complete, read by hash | M6.3 |
| Library assets | `/workspaces/{id}/assets` | Create, list, search, tag, favorite, delete | M6.4 |
| Jobs | `/jobs` | Read, cancel | M6.5 |
| Rendering | `/projects/{id}:render` | Start export job | M6.5 |
| Templates | `/templates` | Browse, search, read, publish, instantiate | M6.6 |
| Organizations | `/organizations` | Members, invitations, roles | M6.7 |
| Stock and icon providers | `/providers/{name}/search` | Proxied search and import | M6.8 |
| Administration | `/admin` | Instance settings, users, quotas, usage | M6.9 |
| Fonts | `/fonts` | Catalog listing, font files | M5.6 (static manifest), M6.4 (uploads) |
| Share links | `/projects/{id}/shares` | Create, list, revoke | M9.2 |
| Comments | `/projects/{id}/comments` | Threads, replies, resolve | M9.3 |
| AI | `/ai/tasks` | Start a task, list capabilities | M10.1 |
| Plugins | `/plugins` | Registry, install per workspace | M12.3 |
| Automation | `/render` | Stateless render of a supplied document with data substitutions | M12.5 |

### Example: saving a project

```http
POST /api/v1/projects/0193a7…/versions
If-Match: "0193b2…"
Content-Type: application/json

{
  "base_version_id": "0193b2…",
  "document": { "…": "document.json content" },
  "asset_hashes": ["3f2a…c1", "9be0…7a"],
  "kind": "autosave"
}
```

Responses: `201` with the new version; `409` `project.version_conflict`; `422` `project.missing_assets` listing hashes to upload first; `413` when over quota.

## WebSocket

| Endpoint | Purpose | From |
| --- | --- | --- |
| `/api/v1/ws/events` | Per-user stream: job progress, notifications | M6.5 |
| `/api/v1/ws/projects/{id}` | Collaboration session: ops, presence, cursors | M9.5 |

Rules: authenticate during the handshake using the session or a short-lived ticket; JSON messages with a `type` field and a protocol version; heartbeats; the server may close with a reason code; clients reconnect with backoff and resume from a sequence number. The collaboration message set is defined in Phase 9.

## OpenAPI and clients

- The OpenAPI document is generated from handler annotations and committed; CI fails if it is out of date.
- The web app's TypeScript client is generated from it.
- Breaking-change detection runs on the document in CI.

## Limits

Server-enforced and reported by `/meta`: maximum upload size, maximum document size, maximum render dimensions, rate limits, job concurrency per workspace. Defaults are in the configuration reference; operators can change them.

## Webhooks and events (later)

Outbound webhooks for project and job events are a candidate for M12.5. Design requirements when added: signed payloads, retries with backoff, per-workspace configuration, and protection against server-side request forgery ([security.md](security.md#outbound-requests)).
