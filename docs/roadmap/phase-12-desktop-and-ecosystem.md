# Phase 12 — Desktop and Ecosystem

**Goal:** Chromavel becomes a platform others build on: extension packs, sandboxed plugins, a desktop application and an automation API.

**Release:** v2.x · **Status:** see [milestones.md](milestones.md#phase-12--desktop-and-ecosystem)

**Architecture to read first:** [plugin-architecture.md](../architecture/plugin-architecture.md), [security.md](../architecture/security.md#plugins), [ADR-016](../architecture/technical-decisions.md#adr-016-desktop-through-tauri).

**Phase exit:** a third-party developer publishes a plugin that adds a generator and a panel, a user installs it with a permission prompt, and the same plugin runs in the browser and in the desktop application; a script generates a batch of images from a template through the public API.

**Planning note:** milestones here are largely independent of each other and of Phases 9 – 11. M12.5 and M12.4 can be scheduled earlier if demand warrants; M12.1 can follow Phase 6 directly.

---

## M12.1 — Declarative extension packs

- **Objective:** content and simple filters can be distributed without code.
- **Scope:** pack format and manifest; contributions: presets, lookup tables, templates, palettes, fonts, icon sets, shader filters with parameter schemas; pack validation; install and remove locally and per workspace; shader filter sandboxing (fixed entry signature, validation, complexity limits).
- **Features:** PL-09 (packs); extends PH-10, TP-01.
- **Technical considerations:** write SPEC-PLG-001 first; follow [Tier 2](../architecture/plugin-architecture.md#tier-2-declarative-packs); packs are untrusted archives ([security.md](../architecture/security.md#untrusted-content)); shader filters must work on the WebGL2 baseline; licenses are mandatory manifest fields.
- **Dependencies:** M4.6, M6.6.
- **Deliverables:** pack loader; validation tool in the CLI; example pack; author documentation.
- **Testing:** malformed and malicious pack corpus; shader validation tests (rejecting disallowed constructs); documents using a removed pack still open.
- **Performance:** installing a pack with 100 presets under 1 s.
- **Acceptance criteria:**
  - [ ] A pack adds visible content without an application rebuild.
  - [ ] A document using a shader filter from a missing pack opens and reports the missing filter.
  - [ ] An invalid or over-limit shader is rejected with an explanatory message.
- **Complexity:** Medium

## M12.2 — Sandboxed plugin runtime and API

- **Objective:** third-party code can extend Chromavel safely.
- **Scope:** plugin runtime decision and implementation for browser and native; manifest and permission model; host API version 1 (read snapshots, submit transactions, assets, storage, proxied network, notifications); plugin UI in sandboxed iframes with a message bridge; commands, panels, generators, importers and exporters as contribution types; resource limits and termination; developer tooling (template project, local loading, logging).
- **Features:** PL-13; PR-31.
- **Technical considerations:** write SPEC-PLG-002 first; resolve [OQ-11](../architecture/open-questions.md#oq-11-plugin-runtime) with a prototype; follow [Tier 3](../architecture/plugin-architecture.md#tier-3-code-plugins); transactions from plugins are validated exactly like remote ops; API surface kept deliberately small for version 1; an external security review is strongly recommended.
- **Dependencies:** M12.1.
- **Deliverables:** runtime; host API with documentation generated from its interface definition; SDK; two example plugins; ADR resolving OQ-11.
- **Testing:** conformance suite run against both browser and native hosts; permission-denial tests for every API call; hostile-plugin tests (infinite loop, memory growth, malformed transactions, UI spoofing attempts).
- **Performance:** host call overhead measured and documented; a plugin inserting 1,000 nodes completes within 1 s.
- **Acceptance criteria:**
  - [ ] A plugin without a permission cannot perform the corresponding action by any API path.
  - [ ] A misbehaving plugin can be terminated without affecting the document or the editor.
  - [ ] Every plugin edit is a single undoable transaction attributed to the plugin.
  - [ ] The same plugin binary runs in browser and native hosts.
- **Complexity:** Very Large — prototype first, then split into runtime, API, UI sandbox and tooling.

## M12.3 — Plugin management and registry

- **Objective:** users and administrators can find, install, update and control plugins and packs.
- **Scope:** plugin manager UI (installed, permissions, enable, disable, remove, update); workspace-level installation and allow-lists for administrators; registry index format and a reference registry; integrity verification and optional signatures; update flow with permission-change approval.
- **Features:** PL-09.
- **Technical considerations:** write SPEC-PLG-003 first; self-hosted instances can use their own registry or none; the registry is a static index so it can be hosted anywhere; submission review process documented.
- **Dependencies:** M12.2, M6.9.
- **Deliverables:** manager UI; server endpoints; registry tooling; publishing guide.
- **Testing:** install, update and removal flows; tampered-archive rejection; administrator policy enforcement.
- **Performance:** registry browsing within 500 ms.
- **Acceptance criteria:**
  - [ ] An administrator can restrict a workspace to approved plugins.
  - [ ] An update that requests new permissions is not applied without approval.
  - [ ] A tampered archive is refused.
- **Complexity:** Large

## M12.4 — Desktop application

- **Objective:** an installable application for Windows, macOS and Linux.
- **Scope:** Tauri shell hosting the web build; native file dialogs and file associations for `.chromavel`; local project folder instead of browser storage; system fonts available to the engine through the host; native menus and shortcuts; offline by default with optional sign-in; auto-update; native engine used for heavy exports and batch operations; signed installers.
- **Features:** PL-14.
- **Technical considerations:** write SPEC-PLT-007 first; confirm [ADR-016](../architecture/technical-decisions.md#adr-016-desktop-through-tauri) by resolving [OQ-19](../architecture/open-questions.md#oq-19-desktop-webview-gpu-support); the persistence layer from M3.11 gets a file-system implementation; system fonts raise the embedding question from [OQ-15](../architecture/open-questions.md#oq-15-font-embedding-in-project-files) again; an installable progressive web app is a cheaper interim step and can ship much earlier.
- **Dependencies:** M8.9 (recommended), technically M3.11.
- **Deliverables:** desktop app in `apps/desktop`; release pipeline with signing; ADR update.
- **Testing:** end-to-end smoke suite per operating system; file association and update tests; rendering parity with the web build.
- **Performance:** meets the same NFR targets as the web app on each platform's webview, or the fallback in OQ-19 is adopted.
- **Acceptance criteria:**
  - [ ] Double-clicking a `.chromavel` file opens it.
  - [ ] The application works fully offline.
  - [ ] Rendering matches the web build within tolerance on all three operating systems.
- **Complexity:** Large

## M12.5 — Automation API and bulk generation

- **Objective:** developers can generate and render designs programmatically.
- **Scope:** public HTTP endpoints for stateless rendering and for rendering stored projects with **data substitution** (text by node name, images by node name, colors, visibility); batch jobs from tabular data; CLI equivalents for local use; API documentation and examples; token scopes and rate limits; optional webhooks for job completion.
- **Features:** PL-15; journey [J8](../product/user-journeys.md#j8--bulk-generation).
- **Technical considerations:** write SPEC-PLT-008 first; substitutions are expressed as ordinary commands applied to a copy of the document, so behavior equals the editor's; text overflow policy for substituted text (shrink, truncate, or report) must be specified; server-side request forgery controls for image URLs ([security.md](../architecture/security.md#outbound-requests)).
- **Dependencies:** M6.5.
- **Deliverables:** endpoints; CLI `generate` subcommand; documentation; bulk-create UI in the editor that uses the same API.
- **Testing:** golden tests of substituted renders; abuse and limit tests; documentation examples executed in CI.
- **Performance:** 1,000 renders of the reference template complete with bounded memory; throughput documented per worker.
- **Acceptance criteria:**
  - [ ] The same template and data produce identical output through the CLI, the API and the editor.
  - [ ] Invalid substitutions are reported per row without failing the whole batch.
  - [ ] Documentation examples run successfully in CI.
- **Complexity:** Large
