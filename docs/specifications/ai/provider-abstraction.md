# SPEC-AI-001 — AI Provider Abstraction

| | |
| --- | --- |
| **Status** | Draft (to be finalized at the start of M10.1) |
| **Milestone** | [M10.1](../../roadmap/phase-10-ai-features.md#m101--provider-abstraction-and-task-plumbing) |
| **Features** | Foundation for AI-01 – AI-09; PR-32 |
| **Priority** | P1 (first consumer is AI-01) |
| **Owner crates and packages** | `chromavel-server` (`ai` module), `chromavel-engine` (task application), `packages/engine-client` (local model runner), `apps/web/src/features/ai` |
| **Last updated** | 2026-12-15 |

## 1. Feature overview

One path for every AI feature: a feature asks for a **capability** (for example "segment the subject"), a **provider** fulfils it (a model running locally in the browser, a self-hosted model server, or a third-party API), and the result comes back as assets and structured data that are applied to the document through normal, undoable commands.

Chromavel must remain fully usable with no AI provider configured, and no AI feature may depend on one specific vendor. This specification defines the capability catalog, the provider interface, the task lifecycle, configuration, metering and the consent rules. It contains no model or feature.

Out of scope: the individual features (M10.2 – M10.5), model selection, prompt design.

## 2. User stories

- **US-1:** As a self-hoster, I choose which providers are enabled, or none, and my users' content goes nowhere I have not configured.
- **US-2:** As a user, before my image is sent to an external service I am told which service, and I can decline.
- **US-3:** As a user, an AI action behaves like any other edit: it shows progress, can be cancelled, and can be undone.
- **US-4:** As a developer adding an AI feature, I request a capability and handle a result; I write no provider-specific code.
- **US-5:** As an operator, I can cap AI usage per workspace.

## 3. Functional requirements

| ID | Requirement |
| --- | --- |
| FR-1 | A fixed, versioned **capability catalog** defines each capability's input and output schema (section 6). Features depend only on capabilities. |
| FR-2 | A provider declares the capabilities it supports, with limits (maximum input size, supported options) and where it runs (`local`, `server`, `external`). |
| FR-3 | Three provider locations are supported: **local** (model executed in the user's browser or desktop app; content never leaves the device), **server** (model run by the Chromavel instance's own infrastructure), **external** (third-party API called from the server). The browser never calls an external provider directly. |
| FR-4 | Routing: for each capability, the instance configuration lists providers in preference order; a workspace may restrict the list further. The first available provider that accepts the input is used. The user may be offered a choice when more than one is available. |
| FR-5 | With no provider available for a capability, features that need it are hidden or show how to enable them; nothing else in the editor is affected. |
| FR-6 | Task lifecycle: `submit → queued → running (progress) → succeeded | failed | cancelled | timed out`. Tasks are cancellable at any point before completion; cancellation is best effort for external providers and never applies a late result. |
| FR-7 | Inputs are assets (by hash) and structured parameters. Outputs are new assets and structured data. Providers never receive or return documents, ops or user identity. |
| FR-8 | Only the minimum content needed is sent: the pixels of the affected region at the resolution the capability needs, not the project. |
| FR-9 | Results are applied by the engine as one transaction with `Origin.kind = AiTask(task_id)`, so they are a single undo step and are identifiable later. |
| FR-10 | Before the first use of an **external** provider in a workspace, the user sees a disclosure naming the provider and what is sent, and must accept. The choice is remembered per user and provider and can be revoked in settings. Local providers need no disclosure about data leaving the device. |
| FR-11 | Instance and workspace administrators can disable external providers entirely ("no outbound" mode). In that mode no request leaves the instance, verified by test. |
| FR-12 | Provider credentials are stored encrypted on the server, are write-only in the settings UI, and are never sent to a browser or written to logs. |
| FR-13 | Usage is metered per workspace and user in provider-neutral units (tasks, megapixels, tokens) and checked against quotas before a task starts. |
| FR-14 | Outputs that are generated or materially altered by a model are recorded with provenance metadata on the asset (capability, provider ID, model name, time). Whether to surface or embed this on export is decided per feature. |
| FR-15 | A deterministic **fake provider** implements every capability for tests and development, with scriptable delay, progress, failure and timeout. |
| FR-16 | Provider failures are mapped to a small set of stable error codes with user-readable messages; raw provider errors go to server logs only, with content redacted. |
| FR-17 | Content-policy refusals from a provider are reported to the user as such, distinct from technical failures. |
| FR-18 | Local models are downloaded on first use after the user confirms the download size, cached, integrity-checked by hash, and can be removed in settings. |

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | Task overhead excluding inference (submit, upload, queue, apply) under 300 ms for a 4 MP input on the reference environment and a local network. |
| TR-2 | Local inference runs in its own worker and never blocks the engine worker or the UI thread; memory is released when the task ends or the tab is under memory pressure. |
| TR-3 | External calls go through the server's outbound request controls ([security.md](../../architecture/security.md#outbound-requests)): allow-listed hosts, timeouts, response size limits, no redirects to private addresses. |
| TR-4 | Server tasks run on the job system ([backend-architecture.md](../../architecture/backend-architecture.md#background-jobs)); they are idempotent by task ID and safe to retry. |
| TR-5 | Timeouts: each capability has a default and a maximum; a timed-out task is failed, and the provider call is aborted where the provider allows it. |
| TR-6 | Adding a provider requires no change to features, the engine or the web app, other than registering it. |
| TR-7 | The capability catalog is versioned; a provider declares the catalog version it implements, and mismatches are detected at registration. |

## 5. Architecture considerations

- Server placement and jobs: [backend-architecture.md](../../architecture/backend-architecture.md). REST conventions: [api-design.md](../../architecture/api-design.md). Security and privacy: [security.md](../../architecture/security.md#privacy).
- AI is an optional module in line with the extension model ([ADR-015](../../architecture/technical-decisions.md#adr-015-three-tier-extension-model)); the engine has no AI dependency. The engine's only involvement is applying a result as a transaction.
- Local model licensing is unresolved ([OQ-20](../../architecture/open-questions.md#oq-20-local-ai-model-licensing)): models are **not** bundled with the application until that is settled; they are downloaded from a configurable location.

```mermaid
sequenceDiagram
    participant UI as Web app (feature)
    participant R as AI router (client)
    participant L as Local runner (worker)
    participant S as Server AI module
    participant P as Provider (server or external)
    participant E as Engine

    UI->>R: request(capability, inputs)
    R->>R: resolve provider (config, consent, quota hint)
    alt local provider
        R->>L: run(model, inputs)
        L-->>R: progress…, result
    else server or external provider
        R->>S: POST /ai/tasks
        S->>S: authorize, check quota, enqueue
        S->>P: call provider
        P-->>S: result
        S-->>R: progress events, result (asset references)
    end
    R->>E: ApplyAiResult command (one transaction, Origin = AiTask)
    E-->>UI: view models updated
```

- **Why the server mediates external calls:** credentials stay on the server (FR-12), quotas and audit are enforceable, and outbound policy is applied in one place.
- **Limitation acknowledged:** a self-hosted instance without a GPU cannot run heavy server-side models at useful speed; for such instances the practical options are local browser models (small models only) or external providers. The documentation for operators must say this plainly.
- **Limitation acknowledged:** in-browser models are constrained by download size, memory, and WebGPU availability; quality will be below large hosted models. Each feature documents the quality to expect per provider location.

## 6. Data structures

### Capability catalog (version 1)

| Capability | Inputs | Outputs | First consumer |
| --- | --- | --- | --- |
| `segment.subject` | image | mask (8-bit, same size) | AI-01 (M10.2) |
| `upscale` | image, factor (2 or 4) | image | AI-03 (M10.3) |
| `inpaint` | image, mask, optional prompt | image | AI-04, AI-05 (M10.4) |
| `image.generate` | prompt, size, optional seed, count | images | AI-02 (M10.4) |
| `image.edit` | image, instruction, optional mask | image | AI-07 (M10.4) |
| `text.generate` | instruction, context text, constraints | text alternatives | AI-09 (M10.5) |
| `layout.suggest` | structured description of nodes and artboard | structured layout proposals | AI-06, AI-08 (M10.5) |

Exact schemas are fixed when each consuming milestone starts; `segment.subject` is fixed in M10.1 because the fake provider and M10.2 need it.

### Types

```rust
pub trait AiProvider: Send + Sync {
    fn descriptor(&self) -> ProviderDescriptor;
    async fn run(&self, request: AiRequest, ctx: TaskContext) -> Result<AiOutput, AiError>;
}

pub struct ProviderDescriptor {
    pub id: ProviderId,                 // "chromavel.fake", "local.onnx", "ext.<vendor>"
    pub display_name: String,
    pub location: ProviderLocation,     // Local | Server | External
    pub catalog_version: u32,
    pub capabilities: Vec<CapabilitySupport>,  // capability, limits, options
    pub data_handling: DataHandling,    // text shown in the disclosure: who processes, retention if known
}

pub struct AiRequest {
    pub capability: CapabilityId,
    pub inputs: Vec<AiInput>,           // Asset(hash) | Text | Json
    pub params: Params,                 // validated against the capability schema
}

pub struct TaskContext { /* progress sink, cancellation token, deadline, asset access */ }

pub struct AiOutput {
    pub outputs: Vec<AiOutputItem>,     // Asset(bytes, media_type) | Text | Json
    pub usage: Usage,                   // tasks, megapixels, tokens
    pub model: Option<String>,
}

pub enum AiError {
    Unavailable, InvalidInput, InputTooLarge, QuotaExceeded,
    Refused { reason: Option<String> }, Timeout, Cancelled, Provider { retryable: bool },
}

pub struct Provenance { capability: CapabilityId, provider: ProviderId, model: Option<String>, created_at: Timestamp }
```

The browser has a matching TypeScript interface for local providers with the same request and output shapes.

### Storage (server)

| Table | Contents |
| --- | --- |
| `ai_providers` | Instance provider configuration: ID, enabled, encrypted credentials, options |
| `ai_workspace_settings` | Per workspace: allowed providers, preference order, external allowed flag |
| `ai_consents` | User, provider, accepted at, revoked at |
| `ai_tasks` | Task ID, workspace, user, capability, provider, state, timestamps, usage, error code (no content) |
| `ai_usage` | Aggregated usage per workspace and period |

**File-format impact:** asset metadata gains an optional `provenance` object (additive).

## 7. API or engine interfaces

| Interface | Kind | Description |
| --- | --- | --- |
| `GET /api/v1/ai/capabilities` | REST | Capabilities available to the caller, with provider choices, limits and whether consent is needed |
| `POST /api/v1/ai/tasks` | REST | Submit: capability, input asset hashes, params, optional provider; returns task ID |
| `GET /api/v1/ai/tasks/{id}` | REST | State, progress, result references |
| `GET /api/v1/ai/tasks/{id}/events` | Server-sent events | Progress and completion |
| `DELETE /api/v1/ai/tasks/{id}` | REST | Cancel |
| `POST /api/v1/ai/consents` / `DELETE …/{provider}` | REST | Record or revoke consent |
| `GET, PUT /api/v1/admin/ai/providers…` | REST (admin) | Provider configuration; credentials write-only |
| `GET, PUT /api/v1/workspaces/{id}/ai-settings` | REST (workspace admin) | Allowed providers, order, external flag |
| `aiClient.request(capability, inputs, options)` | TypeScript API | Used by features; hides routing; returns a handle with progress, cancel and result |
| `ApplyAiResult { task, target, result }` | Engine command | Applies outputs as one transaction with `AiTask` origin; capability-specific appliers are registered per feature |

| Code | When |
| --- | --- |
| `ai.unavailable` | No provider for the capability |
| `ai.consent_required` | External provider and no recorded consent |
| `ai.external_disabled` | Outbound disabled by policy |
| `ai.quota_exceeded` | Workspace or user quota reached |
| `ai.input_too_large` | Input exceeds the provider's limits; params include the limit |
| `ai.refused` | Provider declined on content-policy grounds |
| `ai.timeout`, `ai.cancelled`, `ai.provider_error` | As named |

## 8. UI requirements

- **Feature entry points** are owned by each feature; they query `capabilities` and hide or explain when unavailable.
- **Task UI (shared component):** progress with stage text, cancel button, error display with retry when the error is retryable; the editor stays usable while a task runs; completion and failure are announced to assistive technology.
- **Disclosure dialog:** provider name, what is sent ("the selected image"), where it is processed, link to the provider's terms; Accept and Decline; shown once per user and external provider.
- **Provider indicator:** results list or toast names the provider used; a "runs on your device" label for local providers.
- **Settings, user:** consents (revoke), downloaded local models (size, remove).
- **Settings, workspace admin:** allowed providers and order; external on or off; usage and quota.
- **Settings, instance admin:** provider configuration, credentials (write-only), test-connection button, global outbound switch.
- **Model download prompt:** size and purpose before the first download.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| Result arrives after the target node was deleted or changed | The result is offered as a new asset; it is not applied to the document automatically |
| Result arrives after the user cancelled | Discarded; not billed where the provider allows |
| User closes the tab during a server task | Task completes or times out on the server; result is retained briefly and discarded if unclaimed |
| Provider returns an image of unexpected size or type | Treated as untrusted input: decoded with the standard limits; mismatch is a provider error |
| Provider returns malformed data | `ai.provider_error`; nothing applied |
| Quota reached mid-batch | Remaining tasks are not started; completed ones are kept |
| Consent revoked while a task runs | Running task may finish; no new external tasks start |
| Outbound disabled while tasks are queued | Queued external tasks fail with `ai.external_disabled` |
| Local model download interrupted | Resumable or restarted; partial files are never executed (hash check) |
| Device lacks WebGPU or memory for the local model | Local provider reports unavailable; routing falls to the next provider or `ai.unavailable` |
| Two providers support the capability with different limits | Router picks the first that accepts the input size |
| Input image has adjustments or a crop | The feature decides whether to send original or rendered pixels; the abstraction sends what it is given |
| Undo after applying a result | One step back; the generated asset becomes unreferenced and is garbage-collected under normal asset rules |

## 10. Testing scenarios

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Unit | Capability schema validation; catalog version mismatch at registration | FR-1, TR-7 |
| T-2 | Unit | Routing: preference order, workspace restriction, size limits, consent, no provider | FR-4, FR-5 |
| T-3 | Integration | Fake provider: success with progress; failure; timeout; cancel at each stage | FR-6, FR-15 |
| T-4 | Integration | Late result after cancel is not applied | FR-6 |
| T-5 | Integration | Result applied as one transaction with `AiTask` origin; single undo | FR-9 |
| T-6 | Integration | Consent required, accepted, revoked | FR-10 |
| T-7 | Integration | No-outbound mode: network egress from the server is blocked in the test and no call is attempted | FR-11 |
| T-8 | Security | Credentials never appear in any API response, event or log line | FR-12 |
| T-9 | Integration | Quota check before start; usage recorded after | FR-13 |
| T-10 | Integration | Provenance stored on output assets | FR-14 |
| T-11 | Security | Malformed and oversized provider responses are rejected safely | FR-16, TR-3 |
| T-12 | Integration | Local runner: model download with hash check; removal; unavailable on unsupported devices | FR-18, TR-2 |
| T-13 | End-to-end | Feature flow with the fake provider including disclosure and cancel, keyboard only | Section 8 |
| T-14 | Performance | Overhead excluding inference | TR-1 |
| T-15 | Contract | Every registered provider passes a shared conformance suite for the capabilities it declares | TR-6 |

## 11. Acceptance criteria

- [ ] A feature can switch providers by configuration only.
- [ ] With no provider configured, AI entry points are hidden or explain how to enable them, and the rest of the editor is unaffected.
- [ ] No provider credential is ever sent to a browser.
- [ ] No content is sent to an external provider without recorded consent, and none at all in no-outbound mode.
- [ ] An AI result is one undo step and carries provenance.
- [ ] The fake provider drives the full lifecycle in automated tests, including failure, timeout and cancellation.
- [ ] Quotas are enforced before tasks start.

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | M6.5 (job system, server rendering), M6.1 – M6.2 (accounts, asset storage), M6.7 (workspaces, roles); `Origin` from [SPEC-COL-001](../collaboration/collaboration-readiness.md) |
| Requires (decisions) | [OQ-20](../../architecture/open-questions.md#oq-20-local-ai-model-licensing) before any model is distributed; choice of in-browser inference runtime (evaluate ONNX Runtime Web: MIT; WebGPU and WebAssembly backends) recorded as an ADR in M10.1 |
| Third-party libraries | An in-browser inference runtime (to be decided); an HTTP client already used by the server |
| Enables | M10.2 – M10.5 |

## 13. Implementation checklist

- [ ] 1. Finalize this specification; fix the `segment.subject` schema; record the inference-runtime ADR.
- [ ] 2. Capability catalog types and validation (T-1).
- [ ] 3. `AiProvider` trait, registry, fake provider, conformance suite (T-3, T-15).
- [ ] 4. Server: tables and migrations; task endpoints on the job system; progress events (T-3, T-4).
- [ ] 5. Server: provider configuration with encrypted credentials; outbound controls; no-outbound mode (T-7, T-8, T-11).
- [ ] 6. Server: workspace settings, consent, quotas and usage (T-6, T-9).
- [ ] 7. Client: `aiClient` router; local runner worker with model cache and hash check (T-2, T-12).
- [ ] 8. Engine: `ApplyAiResult` with the applier registry and `AiTask` origin; provenance on assets (T-5, T-10).
- [ ] 9. UI: shared task component, disclosure dialog, settings pages (T-13).
- [ ] 10. Performance and security tests (T-14); operator documentation including the limitations in section 5.
- [ ] 11. Update statuses.

## Open questions

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | In-browser inference runtime | M10.1 step 1 | Evaluate; record ADR |
| 2 | Local model licensing and hosting | Before M10.2 ships | [OQ-20](../../architecture/open-questions.md#oq-20-local-ai-model-licensing) |
| 3 | Should provenance be embedded in exported files (for example as content credentials)? | M10.4 | Open |
| 4 | Local providers in a browser-only deployment with no server: allowed? | M10.1 | Leaning yes: the local runner has no server dependency, so `segment.subject` can work in the local-first build |
| 5 | Retention period for unclaimed server results | M10.1 | Open; propose 24 hours |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-15 | Created |
