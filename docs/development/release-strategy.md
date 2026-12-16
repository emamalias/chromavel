# Release Strategy

How Chromavel is versioned, built, released and kept compatible. Release contents are defined by the [roadmap](../roadmap/overview.md); this document covers the mechanics and the compatibility promises.

## Release train

| Release | Contents | Roadmap |
| --- | --- | --- |
| v0.1 | MVP: local-first editor in the browser | Phases 1 – 2, M3.1 – M3.12, M4.1 – M4.2 |
| v0.2 | Editing depth: snapping, rulers, crop, filters, presets | M3.13 – M3.14, M4.3 – M4.8 |
| v0.3 | Graphics and typography | Phase 5 |
| v0.4 | Server, accounts, templates and assets | Phase 6 |
| v0.5 | Import and export breadth | Phase 7 |
| v1.0 | Advanced editing; stability promises begin | Phase 8 |
| v1.x | Collaboration, AI | Phases 9 – 10 |
| v2.x | Animation and video, desktop, plugin ecosystem | Phases 11 – 12 |

Releases are scope-driven, not date-driven: a release ships when its milestones meet their acceptance criteria. Patch releases ship when fixes are ready.

## Version numbers

The product uses semantic versioning, `MAJOR.MINOR.PATCH`:

- **Before 1.0** (`0.MINOR.PATCH`): a minor release may change anything except the ability to open files written by earlier versions. Patch releases contain fixes only.
- **From 1.0:** a major release is required to break a public contract. Minor releases add features compatibly. Patch releases fix bugs.

Several things are versioned independently of the product, because they have different audiences:

| Contract | Version | Changes when | Promise |
| --- | --- | --- | --- |
| Project file format | Integer `format_version` in the manifest | The document encoding changes incompatibly | See [File format compatibility](#file-format-compatibility) |
| Bridge protocol (UI ↔ engine) | Integer, checked at handshake | Any message changes | None across builds: UI and engine always ship together from one commit |
| REST API (from v0.4) | Path prefix `/api/v1` | Breaking change to the API | A major API version is supported for at least 12 months after its successor ships |
| Database schema | Forward-only migrations | Any schema change | Upgrades from any release within the previous two minor versions are tested |
| Plugin API (from v2.x) | Semantic version declared in plugin manifests | Host API changes | Plugins declare a compatible range; the host refuses incompatible plugins with a clear message |
| Rust crates | Workspace version, same as the product | Every release | Not published to crates.io and no API stability before 1.0; reconsidered at 1.0 |
| Adjustment and effect IDs | The ID itself (`chromavel.adjust.exposure`) | Never for a shipped ID | The meaning of a shipped ID never changes; a changed algorithm gets a new ID or a migration |

## File format compatibility

User files are the most valuable thing Chromavel touches. The specification is [SPEC-ENG-004](../specifications/engine/project-file-format.md); the policy is:

1. **Backward compatibility is permanent.** Every released version of Chromavel can open every file written by any earlier released version. Migrations are never removed.
2. **Additive changes do not bump the version.** New optional members with defaults, new node kinds, new adjustment IDs. Readers preserve unknown members and unknown kinds on round trip, so an older build that opens a newer file with the same `format_version` does not destroy what it does not understand.
3. **Incompatible changes bump `format_version`** and ship with: a migration from the previous version, operating on the JSON value tree; a committed fixture file of the old version; a test that loads the fixture, migrates it and compares the render with a golden image; an entry in the specification's change log.
4. **Forward compatibility is refusal, not guessing.** A build refuses a file whose `format_version` is higher than it supports, tells the user which version is needed, and never modifies the file.
5. **Saving never downgrades silently.** A file is always written at the current version. Opening and saving an old file upgrades it; the previous file is kept as a backup where the storage allows.
6. **Appearance is part of the contract.** A file must render the same after a migration. If an algorithm must change (for example an adjustment formula), the old behavior stays available under its ID and the new behavior gets a new one.
7. **Format changes are batched.** At most one `format_version` bump per minor release, decided at the start of the release, to keep the migration chain short.
8. **Pre-release builds** (nightly, branches) may write files that no release can read; such builds mark files with a `prerelease` flag in the manifest, and released builds refuse them with an explanation.
9. **From 1.0** the format specification is published as a stable public document, with a JSON Schema, so that other tools can read and write Chromavel files.

A change that touches persisted types must say in its pull request which of rules 2 or 3 applies. CI loads every fixture of every released version on every change. Fixtures live in `tests/fixtures/format/v<N>/`, each with its golden image beside it; the JSON Schema of the current version, generated from the Rust types (`just gen-schema`), is [project-file-format.schema.json](../specifications/engine/project-file-format.schema.json).

## Branching and release process

- `main` is always releasable; features that are incomplete are behind feature flags or not reachable from the UI.
- A release is a tag `vX.Y.Z` on `main`. Patch releases for the latest minor are made from a `release/X.Y` branch created only when a fix cannot wait for `main`.
- Only the latest minor release receives fixes before 1.0. From 1.0, the latest minor of the previous major receives security fixes for 12 months.

### Checklist for a release

1. All milestones in scope have status `Done` in [milestones.md](../roadmap/milestones.md), with acceptance criteria ticked.
2. CI is green on the release commit, including nightly tiers (extended property tests, fuzzing, full cross-backend goldens).
3. Performance scenarios measured on real reference hardware and recorded ([performance-guidelines.md](performance-guidelines.md#regression-control)).
4. Manual passes: the journeys in [user-journeys.md](../product/user-journeys.md) on current Chrome, Firefox and Safari; accessibility checks from [testing-strategy.md](testing-strategy.md#accessibility-tests).
5. File-format fixtures for this version are committed; older fixtures load.
6. Security checkpoint for the phase completed ([security.md](../architecture/security.md#security-review-checkpoints)); dependency audit clean.
7. [known-limitations.md](../tasks/known-limitations.md) and the change log are updated; release notes are written for users, not from commit messages.
8. Third-party license notices are regenerated and included in the build.
9. Tag, build, publish artifacts, deploy the hosted demo.
10. After release: open the next release section in the change log; triage incoming reports within the first week.

## Artifacts

| Artifact | From | Notes |
| --- | --- | --- |
| Static web application (HTML, JavaScript, CSS, WebAssembly, bundled fonts) | v0.1 | Deployable to any static host; this **is** the product for the local-first releases |
| `chromavel-cli` binaries for Linux, macOS and Windows | v0.1 | Headless render and export |
| Server container image and `docker compose` example | v0.4 | Includes the web application; configuration reference in the operator documentation |
| Desktop installers | v2.x | Tauri; signed and notarized; update channel decided in Phase 12 |
| Source archive with a software bill of materials | v0.1 | |

Builds are produced by CI from the tag, not from developer machines. Artifacts carry checksums; signing and build provenance attestations are added before 1.0 ([security.md](../architecture/security.md#supply-chain-and-build-integrity)).

### Hosting requirements for the web application

Stated in the release notes because they affect self-hosters:

- Served over HTTPS (required for OPFS, service workers and WebGPU).
- `.wasm` served with the `application/wasm` media type so that streaming compilation works.
- Hashed asset files served with long-lived immutable caching; `index.html` with no caching.
- No cross-origin isolation headers are required, because the engine does not use shared memory ([ADR-005](../architecture/technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded)).
- A content security policy as recommended in [security.md](../architecture/security.md#client-side-controls).

## Updating the web application safely

A browser tab can outlive a deployment. Rules:

- The UI bundle and the engine WebAssembly are fetched as a matched set identified by one build ID; a mismatch detected at the bridge handshake triggers a reload prompt, never a silent partial update.
- A new version is activated on the next load, not under a running editor. The user is told that an update is available.
- Locally stored projects are files in the versioned format, so an updated application opens them through the normal migration path. A rollback to an older application version may therefore meet a newer file; rule 4 above applies, which is why file-format bumps are rare and announced.
- Local storage schemas (IndexedDB) have their own version and upgrade functions, tested from each previous release.

## Server upgrades (from v0.4)

- Database migrations run automatically at startup under an advisory lock, or by an explicit command for operators who prefer it.
- Migrations are forward-only. Rollback is by restoring a backup; the operator documentation says so plainly, and the release notes flag any release whose migration is slow or irreversible in practice.
- Upgrades skipping more than two minor versions are not tested; operators upgrade stepwise.
- Configuration changes are backward compatible within a major version; removed settings produce a startup error that names the replacement.

## Deprecation

Something that users or integrators rely on (an API endpoint, a setting, a plugin API, an export option) is removed only after: an announcement in the release notes, at least one minor release in which it still works and warns, and a documented replacement. File-format reading support is never deprecated.

## Change log and release notes

- `CHANGELOG.md` at the repository root follows the "Keep a Changelog" structure (Added, Changed, Fixed, Removed, Security), written for users, with feature IDs where helpful.
- Commits follow Conventional Commits, which lets tooling draft the list; a person edits it.
- Each release notes its file-format version, any migration, any new limitation, and upgrade instructions for self-hosters.

## Stability promises at 1.0

Reaching 1.0 means the project commits to: the file format specification as a public, stable document; semantic versioning for the REST API; the accessibility and performance targets in the NFRs as release-blocking; and a published support policy. Until then, everything except "old files keep opening" may change between minor releases.
