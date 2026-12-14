# Product Requirements

This document states what the product must achieve at each release. It does not list individual features (see [feature-inventory.md](feature-inventory.md)) or describe behavior in detail (see [specifications](../specifications/README.md)).

## Goals

| ID | Goal |
| --- | --- |
| G1 | Let non-designers produce good-looking graphics quickly. |
| G2 | Let advanced users perform real photo and vector edits in the same document. |
| G3 | Keep user work portable: open format, full export, offline capability. |
| G4 | Support hosted and self-hosted deployments from one codebase. |
| G5 | Provide a reusable engine that runs in the browser, natively and headless. |
| G6 | Allow third parties to extend the product safely. |

## Non-goals

- Feature parity with Photoshop, Figma or Krita.
- CMYK prepress workflows, spot colors and professional color proofing before 1.0. See [OQ-09](../architecture/open-questions.md#oq-09-color-management-beyond-srgb).
- Native mobile applications. The web app must be usable on tablets; phones are view-and-light-edit at best.
- Operating a content marketplace.

## Releases

| Release | Theme | Contents | Exit condition |
| --- | --- | --- | --- |
| **v0.1 (MVP)** | Prove the architecture | Phases 1 and 2, milestones M3.1–M3.12, M4.1–M4.2 | [mvp-definition.md](mvp-definition.md#exit-criteria) |
| v0.2 | Photo | Remainder of Phase 3 and Phase 4 | Non-destructive photo adjustments, filters and adjustment layers usable on 24 MP images |
| v0.3 | Design | Phase 5 | Vector paths, rich typography, effects, masks |
| v0.4 | Platform | Phase 6 | Accounts, cloud projects, asset library, templates, self-hosting package |
| v0.5 | Interchange | Phase 7 | SVG, PDF, WebP, GIF, scoped PSD import |
| **v1.0** | Complete editor | Phase 8 | Pixel tools, stable file format, hardening pass |
| v1.x | Collaboration, AI | Phases 9 and 10 | Per phase |
| v2.x | Motion, ecosystem | Phases 11 and 12 | Per phase |

Phases after 8 depend on the 1.0 base but not strictly on each other; their order can be changed. See [roadmap/overview.md](../roadmap/overview.md).

## Product requirements

Requirements use "must" for obligations at the stated release and "should" for strong preferences.

### Editing

| ID | Requirement | From |
| --- | --- | --- |
| PR-01 | Every document edit must be undoable and redoable, including edits made by plugins and AI features. | v0.1 |
| PR-02 | Image adjustments, crops, masks, effects and text must remain editable after saving and reopening. | v0.1 |
| PR-03 | Operations that destroy information (pixel painting, flattening, rasterizing) must be explicit user choices. | v0.6 |
| PR-04 | Every editing action must be reachable by keyboard, either by shortcut or through the command palette. | v0.1 for implemented actions |
| PR-05 | The editor must remain responsive while long operations run; long operations show progress and can be cancelled. | v0.1 |
| PR-06 | On-screen rendering and exported output must match, within the tolerances in [testing-strategy.md](../development/testing-strategy.md#golden-image-tests). | v0.1 |

### Projects and data

| ID | Requirement | From |
| --- | --- | --- |
| PR-10 | A project must be storable as a single self-contained file including all assets needed to reopen it. | v0.1 |
| PR-11 | Files written by any released version must open in all later versions through automatic migration. | v0.1 |
| PR-12 | The editor must work without a network connection and without an account for local projects. | v0.1 |
| PR-13 | Unsaved work must survive a tab crash or accidental close through automatic local saving. | v0.1 |
| PR-14 | Users must be able to export all their cloud projects and assets in the open format. | v0.4 |
| PR-15 | The file format specification must be public and versioned. | v0.1 |

### Platform

| ID | Requirement | From |
| --- | --- | --- |
| PR-20 | The server must be deployable by a third party with documented configuration, backup and restore. | v0.4 |
| PR-21 | The hosted and self-hosted products must come from the same codebase; hosted-only behavior is configuration. | v0.4 |
| PR-22 | Access to projects and assets must be governed by workspace membership and roles. | v0.4 |
| PR-23 | The architecture must permit plans, quotas and usage limits without a rewrite; payment processing itself is not required. | v0.4 |
| PR-24 | No analytics or telemetry may be sent without explicit opt-in; self-hosted instances must be able to disable all outbound requests. | v0.1 |

### Extensibility

| ID | Requirement | From |
| --- | --- | --- |
| PR-30 | Tools, adjustments, effects, importers and exporters must be registered through engine extension points, including built-in ones. | v0.1 |
| PR-31 | Third-party plugins must run sandboxed with declared permissions. | Phase 12 |
| PR-32 | AI features must work through a provider interface and must be removable without affecting the rest of the product. | Phase 10 |
| PR-33 | The engine must expose document creation, editing, rendering and export without the web UI. | v0.1 (CLI) |

### Quality

Measurable targets for performance, memory, compatibility, accessibility and reliability are in [non-functional-requirements.md](non-functional-requirements.md).

## Assumptions

- Target hardware has a GPU exposed to the browser through WebGPU or WebGL2. Devices with neither are unsupported ([ADR-003](../architecture/technical-decisions.md#adr-003-wgpu-as-the-rendering-backend)).
- Development is incremental and mostly performed by a small team assisted by Claude Code, which is why specifications and checklists are small and explicit.
- The hosted service, if operated, uses the same open-source code plus deployment configuration.

## Constraints

- The engine is written in Rust and must compile for `wasm32-unknown-unknown` and native targets.
- Dependencies must be compatible with the project's MIT license ([ADR-019](../architecture/technical-decisions.md#adr-019-mit-license-for-the-whole-project)).
- No copying of code from GPL-licensed editors unless the license decision makes that compatible; see [competitive-analysis.md](competitive-analysis.md#licensing-restrictions).

## Risks

| Risk | Impact | Mitigation |
| --- | --- | --- |
| GPU rendering in a worker through WebAssembly is less mature than assumed | Blocks the architecture | Validate in spike [M1.4](../roadmap/phase-01-foundation.md#m14--rendering-spike) before building on it |
| Text editing with IME, bidirectional text and complex scripts is harder than planned | Delays MVP | Scope MVP text to a defined subset; isolate behind the text crate; see [SPEC-TYP-001](../specifications/typography/text-foundation.md) |
| WebAssembly memory limits with large images | Crashes on big photos | Size limits, proxies and tiling; see [known-limitations.md](../tasks/known-limitations.md) |
| Scope growth across thirteen feature modules | Nothing ships | Strict MVP, milestone-sized work, priorities enforced through the inventory |
| Rust rendering and text libraries change quickly | Rework | Wrap third-party libraries behind internal traits |
| PSD compatibility expectations | User disappointment | State the supported subset explicitly; treat as import aid, not a native format |
