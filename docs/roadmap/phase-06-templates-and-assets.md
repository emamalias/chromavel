# Phase 6 — Platform, Templates and Assets

**Goal:** an optional server that adds accounts, cloud projects, shared asset libraries, templates and team management, deployable by anyone.

**Release:** v0.4 · **Status:** see [milestones.md](milestones.md#phase-6--platform-templates-and-assets)

**Architecture to read first:** [backend-architecture.md](../architecture/backend-architecture.md), [api-design.md](../architecture/api-design.md), [data-model.md](../architecture/data-model.md#server-schema), [security.md](../architecture/security.md).

**Phase exit:** journeys [J4](../product/user-journeys.md#j4--design-from-a-template) and [J7](../product/user-journeys.md#j7--self-hosted-installation) pass. The editor still works fully without a server.

**Invariant for this phase:** local-first mode keeps working. The server is additive, and all server features degrade gracefully when signed out or offline.

```mermaid
flowchart LR
    M61["M6.1 Server foundation"] --> M62["M6.2 Accounts"]
    M62 --> M63["M6.3 Cloud projects"]
    M63 --> M64["M6.4 Asset library"]
    M61 --> M65["M6.5 Jobs + rendering"]
    M63 --> M66["M6.6 Templates"]
    M65 --> M66
    M62 --> M67["M6.7 Organizations"]
    M64 --> M68["M6.8 Stock + icons"]
    M63 --> M69["M6.9 Self-hosting + admin"]
```

---

## M6.1 — Server foundation

- **Objective:** a running, observable, configurable server skeleton.
- **Scope:** `chromavel-server` with Axum; configuration loading and validation; PostgreSQL pool and migrations; storage adapter for S3-compatible and local filesystem; request IDs, structured logging, metrics, health endpoints; error model as problem documents; OpenAPI generation; `/meta` endpoint; container image; Compose file for development.
- **Features:** foundation for all `PL` features.
- **Technical considerations:** write SPEC-PLT-001 first; layering rules from the backend architecture; roles `api`, `worker`, `all`; SQLx offline metadata for CI; integration tests against a real PostgreSQL instance.
- **Dependencies:** M1.2.
- **Deliverables:** server crate; migrations directory; container build; API client generation for the web app.
- **Testing:** integration tests for health, configuration errors and storage adapters (both backends); OpenAPI staleness check in CI.
- **Performance:** cold start under 2 s; `/meta` 95th percentile under 10 ms.
- **Acceptance criteria:**
  - [ ] Invalid configuration prevents startup with a precise message.
  - [ ] Both storage backends pass the same test suite.
  - [ ] The OpenAPI document is generated and verified in CI.
- **Complexity:** Large

## M6.2 — Accounts and authentication

- **Objective:** users can register, sign in and manage their account securely.
- **Scope:** registration (can be disabled), email and password login, logout, sessions, password reset, email verification, OpenID Connect login, personal access tokens, account settings, account deletion, personal workspace creation, rate limiting; sign-in UI; signed-out local mode remains.
- **Features:** PL-01, PL-02.
- **Technical considerations:** write SPEC-PLT-002 first; every control in [security.md](../architecture/security.md#authentication); email through a pluggable adapter with a development sink; first registered user becomes instance administrator.
- **Dependencies:** M6.1.
- **Deliverables:** auth module; UI flows; security review notes.
- **Testing:** integration tests for every flow including failure and abuse cases; session fixation and cross-site request forgery tests; OpenID Connect tests against a mock provider.
- **Performance:** login 95th percentile under 500 ms with the chosen password-hash parameters.
- **Acceptance criteria:**
  - [ ] All authentication requirements in the security document are implemented and tested.
  - [ ] The editor works identically signed out, with cloud features hidden.
  - [ ] Tokens are scoped, revocable and stored hashed.
- **Complexity:** Large

## M6.3 — Cloud projects and versions

- **Objective:** projects can be stored on the server, versioned and opened from any device.
- **Scope:** blob upload by hash; project create, list, rename, move, trash, restore; version creation with conflict detection; folders; autosave to the cloud with offline queueing; migration of a local project to the cloud and download of a cloud project as a file; project list UI with thumbnails; retention policy for versions.
- **Features:** PL-03 (cloud), CO-05 (storage).
- **Technical considerations:** write SPEC-PLT-003 first; flows in [backend-architecture.md](../architecture/backend-architecture.md#project-save-flow); the client keeps a local copy as cache and offline fallback; conflict handling without real-time sync; tenant isolation tests for every endpoint.
- **Dependencies:** M6.2, M3.11.
- **Deliverables:** endpoints; sync layer in the web app; garbage collection job for unreferenced blobs.
- **Testing:** integration tests including quota, conflict and missing-asset cases; end-to-end offline edit then reconnect; cross-tenant access tests.
- **Performance:** save of a document with no new assets under 300 ms; [NFR-72](../product/non-functional-requirements.md#scalability-server).
- **Acceptance criteria:**
  - [ ] Editing offline and reconnecting saves without data loss or reports a conflict with choices.
  - [ ] The same asset uploaded twice in a workspace is stored once.
  - [ ] A user can export every cloud project as a `.chromavel` file.
  - [ ] No endpoint returns another workspace's data.
- **Complexity:** Large

## M6.4 — Asset library

- **Objective:** workspaces have a searchable library of images, vectors and fonts.
- **Scope:** upload (images, fonts; SVG when M7.2 exists), library listing with thumbnails, folders or collections, tags, favorites, recent, search by name and tag; asset panel in the editor with drag to canvas; workspace fonts available in the font picker; usage tracking for storage accounting.
- **Features:** AS-04, AS-08, AS-09, AS-10, AS-03 (workspace fonts).
- **Technical considerations:** write SPEC-AST-002 first; library entries point to blobs; processing job produces thumbnails and metadata; uploads are untrusted and sniffed; user content served from a separate origin.
- **Dependencies:** M6.3.
- **Deliverables:** endpoints; asset panel; processing jobs.
- **Testing:** upload of malformed and mislabeled files; search tests; isolation tests; end-to-end drag from library to canvas.
- **Performance:** library of 10,000 assets lists and searches within 200 ms; panel virtualized.
- **Acceptance criteria:**
  - [ ] Dragging a library asset to the canvas creates a node referencing the existing blob.
  - [ ] Tags, favorites and recent work per user or workspace as specified.
  - [ ] Deleting a library asset does not break documents that use it.
- **Complexity:** Large

## M6.5 — Background jobs and server rendering

- **Objective:** the server can run asynchronous work, including rendering documents with the native engine.
- **Scope:** job table and runner with retries, heartbeats and cancellation; per-user event WebSocket and polling; thumbnail job; server-side export job with limits; container image including a software GPU adapter.
- **Features:** supports PL-15, TP-01, AI-*.
- **Technical considerations:** write SPEC-PLT-004 first; [ADR-018](../architecture/technical-decisions.md#adr-018-postgresql-backed-job-queue-redis-optional); rendering runs outside the async executor with resource limits ([security.md](../architecture/security.md#server-side-rendering-jobs)).
- **Dependencies:** M6.1, M1.6.
- **Deliverables:** job framework; two job types; progress UI component.
- **Testing:** worker crash and retry tests; cancellation; rendering parity with the CLI golden images inside the container; limit enforcement.
- **Performance:** thumbnail of the reference document under 2 s on the software adapter; queue latency under 1 s at idle.
- **Acceptance criteria:**
  - [ ] A killed worker's job is retried exactly once more per policy and never duplicated.
  - [ ] Server rendering matches golden images on a machine without a GPU.
  - [ ] Oversized render requests are rejected before work starts.
- **Complexity:** Medium

## M6.6 — Templates

- **Objective:** users can start from templates and publish their own.
- **Scope:** template = published project snapshot with title, description, category, tags, dimensions and preview; browse and search UI; create project from template; save project as workspace template; instance-level starter library; template placeholders using image frames and named text nodes; a first set of original social media templates.
- **Features:** TP-01, TP-02, TP-09, TP-10; TP-03 – TP-07 as content grows.
- **Technical considerations:** write SPEC-AST-003 first; templates are ordinary documents, so they are also distributable as files and in extension packs; all template content must be original or openly licensed with recorded attribution ([competitive-analysis.md](../product/competitive-analysis.md#licensing-restrictions)); fonts in templates must come from the catalog.
- **Dependencies:** M6.3, M6.5. Placeholder frames need M5.10; if Phase 6 is implemented before Phase 5, placeholders are plain image nodes replaced through a "replace image" command and are upgraded to frames later.
- **Deliverables:** endpoints; template browser; starter set with a content checklist (license, fonts, accessibility of text contrast).
- **Testing:** instantiate every starter template and compare with its preview; search tests; missing-font check in CI for bundled templates.
- **Performance:** template browser first page within 500 ms.
- **Acceptance criteria:**
  - [ ] Creating from a template yields an independent project.
  - [ ] Dropping a photo on a placeholder frame replaces it correctly.
  - [ ] Every bundled template passes the content checklist.
- **Complexity:** Large

## M6.7 — Organizations, roles and permissions

- **Objective:** teams can share a workspace with controlled access.
- **Scope:** organizations, invitations, membership, roles (owner, admin, editor, viewer); multiple workspaces per organization; role enforcement in services; member management UI; audit events for membership and role changes.
- **Features:** PL-04, PL-05, CO-02, CO-07.
- **Technical considerations:** write SPEC-PLT-005 first; policy layer with deny-by-default; permission matrix in the specification and tested exhaustively; viewer role opens projects read-only in the editor (engine session in read-only mode rejects mutating commands).
- **Dependencies:** M6.2.
- **Deliverables:** policy module; endpoints; management UI; read-only editor mode.
- **Testing:** generated tests from the permission matrix for every endpoint and role; invitation abuse cases.
- **Performance:** authorization adds under 1 ms per request.
- **Acceptance criteria:**
  - [ ] Every endpoint is covered by the permission matrix tests.
  - [ ] A viewer cannot change a project by any path, including direct API calls.
  - [ ] Role and membership changes appear in the audit log.
- **Complexity:** Large

## M6.8 — Stock, icon and background sources

- **Objective:** users can pull in openly available content without leaving the editor.
- **Scope:** `AssetProvider` interface on the server; one or two stock photo providers configured with the operator's API key; bundled icon sets and a small set of backgrounds and textures served locally; search UI in the asset panel; attribution recorded with the asset and shown where the provider requires it.
- **Features:** AS-05, AS-06, AS-07.
- **Technical considerations:** write SPEC-AST-004 first; follow each provider's terms exactly; proxied through the server so keys stay secret and requests are controlled ([security.md](../architecture/security.md#outbound-requests)); all providers can be disabled; icons are inserted as vector nodes once SVG import exists (M7.2), otherwise as raster.
- **Dependencies:** M6.4.
- **Deliverables:** provider interface and implementations; bundled content with license records; UI.
- **Testing:** provider tests against recorded responses; outbound request restrictions; license metadata presence check in CI.
- **Performance:** search results within provider latency plus 100 ms; bundled icon search under 50 ms.
- **Acceptance criteria:**
  - [ ] With all providers disabled the server makes no outbound requests.
  - [ ] Imported stock assets carry attribution metadata.
  - [ ] Bundled sets have verifiable licenses that permit redistribution.
- **Complexity:** Medium

## M6.9 — Self-hosting, administration and quotas

- **Objective:** a third party can run Chromavel in production from documentation.
- **Scope:** production Compose file and configuration reference; backup, restore and upgrade guides with a tested procedure; admin dashboard (instance settings, users, organizations, storage usage, job queue, feature toggles); plans and entitlements; storage quotas and usage limits with enforcement; hardening guide.
- **Features:** PL-06, PL-07, PL-08, PL-10, PL-11.
- **Technical considerations:** write SPEC-PLT-006 first; default plan is unlimited; quotas checked transactionally; upgrade path tested from the previous release; outbound-request kill switch ([PR-24](../product/product-requirements.md#platform)).
- **Dependencies:** M6.3.
- **Deliverables:** deployment artifacts; operator documentation; admin UI; backup CLI subcommand.
- **Testing:** CI job that installs from the documentation, creates data, backs up, wipes, restores and verifies; upgrade test from the prior version; quota enforcement tests.
- **Performance:** runs within [NFR-70](../product/non-functional-requirements.md#scalability-server).
- **Acceptance criteria:**
  - [ ] Journey J7 completes from documentation alone on a clean machine.
  - [ ] Backup and restore are verified automatically in CI.
  - [ ] Exceeding a quota blocks the specific operation with a clear message and never loses existing data.
- **Complexity:** Large
