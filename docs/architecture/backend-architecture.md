# Backend Architecture

The server arrives in Phase 6. The MVP has none ([ADR-012](technical-decisions.md#adr-012-the-mvp-is-local-first-with-no-backend)). This document fixes the shape so earlier work does not block it. Stack decisions: [ADR-013](technical-decisions.md#adr-013-backend-stack), [ADR-018](technical-decisions.md#adr-018-postgresql-backed-job-queue-redis-optional). API conventions: [api-design.md](api-design.md). Schema: [data-model.md](data-model.md#server-schema).

## Role of the server

| The server provides | The server does not |
| --- | --- |
| Identity, sessions, organizations, roles | Run editing sessions for users (editing is client-side) |
| Storage and versioning of projects and assets | Interpret documents beyond metadata extraction |
| Templates and asset libraries, search | Implement rendering separately (it embeds the engine) |
| Background jobs: thumbnails, server-side export, AI calls | Hold provider secrets in the client |
| Collaboration relay and presence (Phase 9) | |
| Administration, quotas, audit | |

## Technology evaluation

| Concern | Choice | Alternatives considered | Limitation to watch |
| --- | --- | --- | --- |
| HTTP framework | Axum | Actix Web, Poem | Compile times with large routers; keep handlers thin |
| Runtime | Tokio | — | Rendering jobs are CPU and GPU bound: run them outside the async executor |
| Database | PostgreSQL through SQLx | SeaORM, Diesel; SQLite | Compile-time query checking needs a database or prepared metadata in CI |
| Object storage | `object_store` crate: S3-compatible services and local filesystem | Vendor SDKs | Presigned-URL support differs per backend; local filesystem needs a proxy path |
| API style | REST with JSON, OpenAPI generated with `utoipa` | GraphQL, gRPC | Keep the specification in sync through CI |
| Real-time | WebSocket | Server-sent events, WebTransport | Sticky routing or shared pub/sub when scaled out |
| Jobs | PostgreSQL queue | Redis queues, message brokers | Throughput bounded by the database |
| Cache and pub/sub | None required; Redis optional for multi-node | — | Do not introduce a hard dependency |
| Authentication | Sessions in PostgreSQL, Argon2id password hashing, OpenID Connect | JWT-only sessions | See [security.md](security.md#authentication) |
| Search | PostgreSQL full-text search | Dedicated search engines | Revisit if template and asset libraries grow large |

## Structure

```mermaid
flowchart TB
    Client["Web app / CLI / API clients"] --> Edge["Reverse proxy / TLS"]
    Edge --> App
    subgraph App["chromavel-server"]
        Router["HTTP + WebSocket router"]
        MW["Middleware: request ID, auth, rate limit, tenant scope"]
        Handlers["Handlers (thin)"]
        Services["Domain services<br/>projects · assets · templates · orgs · jobs · ai"]
        Repo["Repositories (SQLx)"]
        Store["Storage adapter"]
        Runner["Job runner"]
        EngineLib["chromavel-engine (native)"]
    end
    Router --> MW --> Handlers --> Services
    Services --> Repo --> PG[("PostgreSQL")]
    Services --> Store --> OBJ[("Object storage")]
    Services --> Runner
    Runner --> EngineLib
    Runner --> Ext["External providers<br/>(AI, stock, email)"]
```

Layering rules:

- **Handlers** parse, authorize and translate. No SQL, no business rules.
- **Services** hold business rules and transactions. They take an authenticated `Actor` and a tenant scope; they cannot be called without them.
- **Repositories** contain all SQL. Every workspace-scoped query takes the workspace ID as a required argument.
- **Adapters** isolate storage, email, identity providers and AI providers behind traits so self-hosters can swap implementations by configuration.

## Process model

One binary, several roles selected by configuration:

| Role | Does |
| --- | --- |
| `api` | Serves HTTP and WebSocket |
| `worker` | Runs background jobs, including rendering with the native engine |
| `all` | Both, for small installations |

Migrations run at startup under an advisory lock, or explicitly with a subcommand for controlled upgrades.

## Asset flow

```mermaid
sequenceDiagram
    participant C as Client
    participant A as API
    participant S as Object storage
    C->>C: hash file (SHA-256)
    C->>A: POST /assets:prepare {hash, size, type}
    alt blob already exists in workspace
        A-->>C: 200 exists
    else new
        A-->>C: 201 upload target (presigned URL or proxy URL)
        C->>S: PUT bytes
        C->>A: POST /assets:complete {hash}
        A->>S: verify size and hash
        A->>A: enqueue scan + metadata + thumbnail job
        A-->>C: 201 asset
    end
```

- Uploads go directly to object storage when the backend supports presigned URLs, otherwise through a streaming proxy endpoint.
- The server verifies the hash and sniffs the content type; it never trusts client metadata.
- Downloads are served through short-lived signed URLs or an authenticated proxy, from a separate origin for user content ([security.md](security.md#serving-user-content)).

## Project save flow

1. Client uploads any assets the server lacks (by hash).
2. Client sends `document.json` with the base version ID.
3. Server creates a new immutable `project_version`, records referenced hashes, updates the project's head.
4. If the base version is not the current head, the server rejects with a conflict; the client offers "save as copy" or "overwrite" until real-time collaboration exists.
5. A job renders the thumbnail and extracts search metadata.

Autosave versions are coalesced by a retention policy (for example keep every version for an hour, then hourly, then daily).

## Background jobs

| Job | Trigger | Uses engine |
| --- | --- | --- |
| Thumbnail | Project save, template publish | Yes |
| Server-side export | API request, bulk generation | Yes |
| Asset processing | Upload | Decode only |
| Metadata extraction | Project save | No |
| Garbage collection | Schedule | No |
| AI task | User action | No (calls a provider) |
| Email | Invitations, notifications | No |

Jobs are rows with state (`queued`, `running`, `succeeded`, `failed`, `cancelled`), attempts, progress and a result reference. Workers claim rows with `SKIP LOCKED`, heartbeat, and are retried with backoff. Progress is pushed to clients over WebSocket and is also pollable.

**Rendering on servers** requires a GPU or a software adapter ([ADR-014](technical-decisions.md#adr-014-one-gpu-implementation-of-image-adjustments)). The reference container image includes a software Vulkan implementation so rendering works on machines without a GPU, at lower speed. Rendering jobs run with resource limits (time, memory, output size) because documents are untrusted input.

## Configuration

- Twelve-factor style: environment variables, with an optional configuration file; every option documented in a generated reference.
- Validation at startup with precise error messages; the process refuses to start on invalid configuration ([J7](../product/user-journeys.md#j7--self-hosted-installation)).
- Feature flags for optional integrations (stock providers, AI providers, public registration, outbound requests) so an instance can be fully self-contained ([PR-24](../product/product-requirements.md#platform)).
- Secrets only through environment or mounted files; never logged.

## Deployment topologies

| Size | Components |
| --- | --- |
| Smallest | One container in `all` role, PostgreSQL, a local storage directory |
| Typical | `api` × N behind a reverse proxy, `worker` × M, PostgreSQL, S3-compatible storage |
| Collaborative at scale | As above plus Redis for cross-node pub/sub, sticky WebSocket routing |

The reference deployment is a Compose file; a Helm chart is a later community-level addition. The web application is static files served by the reverse proxy or by the server itself.

## Multi-tenancy and quotas

- Tenancy boundary is the **workspace**; organizations group workspaces and members.
- Plans map to entitlements (limits and feature flags) stored in the database; the open-source build ships a default "unlimited" plan. Hosted operators can assign other plans. No billing code is included ([PL-06](../product/feature-inventory.md#m-platform-and-administration-pl)).
- Usage counters (storage bytes, job minutes, AI calls) are updated transactionally with the operations they count and checked before expensive work.

## Observability

- Structured logs with request and job IDs.
- Metrics endpoint in Prometheus format: request latency, job queue depth and duration, storage operations, error rates.
- Health endpoints: liveness, readiness (database and storage reachable).
- Optional OpenTelemetry tracing export.
- No user content in logs.

## Backup and restore

- State is PostgreSQL plus the object store. Both must be backed up; a documented procedure and a CLI subcommand produce a consistent export and verify it.
- Because assets are content-addressed, object storage can be backed up incrementally and verified by hash.
- Restore is tested in CI on a small dataset ([NFR-67](../product/non-functional-requirements.md#reliability-and-data-safety)).
- Users can always export their own projects as `.chromavel` files ([PR-14](../product/product-requirements.md#projects-and-data)).

## Collaboration relay

Outlined only; the design is decided in [M9.1](../roadmap/phase-09-collaboration.md). The server will hold an authoritative in-memory session per open document, validate and order incoming ops, broadcast them, and persist periodic versions. Prerequisites that the earlier design must respect are listed in [SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md).
