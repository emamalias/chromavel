# Testing Strategy

What is tested, at which level, with which tools, and what CI enforces. Individual features list their scenarios in their specifications; this document defines the levels those scenarios refer to.

## Goals

1. The same document gives the same pixels on screen, in export, in the browser and natively ([PR-06](../product/product-requirements.md), NFR-22, NFR-23).
2. Undo, redo and file round trips never lose or corrupt work.
3. Untrusted files cannot crash or exploit the engine.
4. Regressions in performance and accessibility are caught automatically.
5. Most behavior is tested **without a browser**, because the engine is the product and runs natively.

## Test levels

```mermaid
flowchart BT
    U[Unit and property tests: Rust, native, milliseconds] --> I[Engine integration and input-script tests: native]
    I --> G[Golden-image tests: native, software GPU]
    G --> W[WebAssembly and cross-backend tests: headless browsers]
    W --> C[UI component tests: Vitest]
    C --> E[End-to-end journeys: Playwright]
```

| Level | Scope | Tools | Runs |
| --- | --- | --- | --- |
| Unit | Functions and types: geometry, ops, serialization, layout math, formulas | `cargo test` | Every change |
| Property | Invariants under random input: op inverses, round trips, tree validity | `proptest` | Every change (bounded cases); extended nightly |
| Engine integration | Commands through a `Session` with a test `Host`: view models, history, tasks | `cargo test` | Every change |
| Input script | Recorded pointer and key sequences driving tools; assert on document and overlay | Engine test harness | Every change |
| Golden image | Rendered output compared with stored references | `chromavel-cli`, software adapter | Every change |
| Snapshot | Serialized formats: document JSON, op encoding, bridge messages, view models | `insta` | Every change |
| WebAssembly | The engine test subset compiled to WebAssembly; bridge protocol | `wasm-bindgen-test`, headless Chromium and Firefox | Every change |
| Cross-backend | Golden subset on WebGPU and WebGL2 in real browsers | Playwright with the golden harness | Every change (subset); full nightly |
| Component | React components against fake view models | Vitest, Testing Library | Every change |
| End-to-end | User journeys in a production build | Playwright | Every change (smoke); full on `main` |
| Accessibility | Automated rule checks and keyboard journeys | axe-core, Playwright | Every change |
| Fuzz | Parsers and decoders | `cargo fuzz` | Nightly; short run per change when a parser changes |
| Performance | Benchmarks and frame-time harness | Criterion, harness | Nightly and on labeled changes |
| Server (Phase 6+) | API, authorization, jobs against real PostgreSQL and object storage | `cargo test`, Testcontainers | Every change touching the server |

## What to test where

| Subject | Primary level | Notes |
| --- | --- | --- |
| Document model invariants | Unit, property | Every invariant in [SPEC-ENG-001](../specifications/engine/document-model.md) has a checker used by all property tests |
| Ops and history | Property | `apply(op); apply(inverse)` restores the document exactly; random command sequences followed by full undo return to the start |
| Tools and gestures | Input script | No browser needed because tools live in the engine ([ADR-017](../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine)) |
| Rendering | Golden | One small scene per feature, plus the reference document |
| Adjustments and effects | Golden and numeric | Formulas checked against independent CPU computation |
| Text | Golden with bundled fonts only | System fonts are never used in tests |
| File format | Snapshot, round trip, migration fixtures | See [release-strategy.md](release-strategy.md#file-format-compatibility) |
| Bridge | Snapshot of messages; WebAssembly tests | Generated types checked for drift in CI |
| UI panels | Component | Given a view model, renders the right controls and sends the right command |
| Whole product | End-to-end | The journeys in [user-journeys.md](../product/user-journeys.md), kept few |

## Golden image tests

**Harness.** Golden tests live in `crates/chromavel-cli/tests/golden.rs`. Each renders a scene with the headless renderer on the software adapter, at a device-pixel ratio of 1, and passes the image to `chromavel_cli::golden::Harness::check` with its reference name and a tolerance class; references are PNGs under `tests/golden/`. `chromavel render <file>` exports an artboard of a project file or a scene script (`--page`, by default the page active when a script ends or a project's first; `--artboard`, `--scale`, `--background`); and `chromavel compare <expected> <actual> --tolerance <class>` applies the same comparison to any two PNGs, which the browser goldens use. Compositor scenes are documents built by command scripts in `tests/golden/scenes/` (bridge commands run through a session, `chromavel_engine::script`; SPEC-RND-001). `apps/web/e2e/compositor.spec.ts` replays the same scripts as commands in the editor's live session of the test-hooks build, sets the canvas to the scene's size and exact view, reads its frame back once the session has settled (the `capture` test hook), and compares each with its reference at the cross-backend tolerance, on the backend the session picks: WebGPU in Chromium with `CHROMAVEL_E2E_GPU=1`, WebGL2 otherwise. Introduced in [M1.6](../roadmap/phase-01-foundation.md#m16--headless-cli-and-golden-image-harness).

**Determinism.**

- References are produced with Lavapipe, Mesa's software Vulkan adapter, pinned in CI to Ubuntu 24.04's `mesa-vulkan-drivers` `24.0.5-1ubuntu1` (the release pocket, which never changes). Lavapipe renders the same scene identically on every run. Upgrading it is a dedicated change that regenerates the references.
- A device-pixel ratio of 1 unless the test states otherwise, bundled fonts only, and no dependence on the clock or locale.

**Tolerance.** A pixel *differs* when one of its channels differs by more than the class's per-channel allowance; a comparison passes when the share of differing pixels and the largest channel difference are within the class. Calibrated in M1.6 on the M1.4 spike scene (256 × 256, 65,536 pixels, since removed) and since on the compositor's scenes:

| Class | Comparison | Passes when | Calibration |
| --- | --- | --- | --- |
| Same backend (`SAME_BACKEND`) | Software adapter, as the reference | At most 0.1% of pixels differ at all, and none by more than 1 | Pinned Lavapipe: identical. Lavapipe from Mesa 26.3.1: 21 pixels differ, by 1. A one-shade change of one quad's colour: 1,355 pixels |
| Cross backend (`CROSS_BACKEND`) | Other backends (WebGPU, WebGL2, native hardware), browser versus native | At most 1% of pixels differ by more than 2 per channel, and none by more than 16 | Anti-aliased shapes (M2.6): Chromium's WebGL2 on SwiftShader differs on up to 0.67% of pixels of rotated shapes, by up to 10; Firefox's WebGL2 is identical. Before M2.6 edges were not anti-aliased and the cap was off (TD-30) |
| Export versus screen at the equivalent zoom | | Same as cross backend | |
| With the 8-bit intermediate fallback ([OQ-06](../architecture/open-questions.md#oq-06-float-render-targets-on-webgl2)) | | Per-test tolerance stated in the test, never above 4 per channel | Lavapipe, 8-bit against 16-bit float: at most 2 |

Everything the compositor draws is anti-aliased since M2.6, so the cross-backend tolerance caps how much a differing pixel may differ ([TD-30](../tasks/technical-debt.md)). Through the editor's session (T-0177), Chromium's WebGL2 on SwiftShader differs on up to 0.65% of pixels of rotated shapes, by up to 10; Firefox's WebGL2 by at most 2.

A test may declare a looser tolerance only with a comment giving the reason (for example a blur with a large radius on a different backend). Tolerances are never loosened to make a failing test pass without understanding the difference.

**Failure output.** On a mismatch the harness writes `expected.png`, `actual.png` and `difference.png` to `target/golden/<name>/`, and the failure message gives the number of differing pixels and the largest difference. In the difference image, unchanged pixels are the reference in dark grey, differences within the per-channel allowance yellow and beyond it magenta, brighter when larger. CI uploads `target/golden/` as an artifact.

**Running.** `just test-golden` runs the golden tests and the tests that need an adapter (`gpu_tests` in `chromavel-render`, `rendering_tests` in `chromavel-engine`, the CLI's `render` tests); they need Lavapipe (`mesa-vulkan-drivers` on Debian and Ubuntu, `vulkan-swrast` on Arch). Plain `cargo test` skips them (`#[ignore]`), because the Rust job has no adapter. A Lavapipe other than the pinned one stays within the same-backend class on the current scenes; if it does not, trust CI.

**Adding a golden test.** Write the scene as a command script in `tests/golden/scenes/` and add a test to `crates/chromavel-cli/tests/golden.rs` that renders it (typically 256 × 256, with `check_scene`) or otherwise renders one small scene and calls `Harness::for_repository().check("<name>", &image, Tolerance::SAME_BACKEND)`, marked `#[ignore = "needs Lavapipe; run with just test-golden"]` like the others. Create its reference with `just golden-update <name>` and commit `tests/golden/<name>.png`.

**Updating references.** `just golden-update <name>[,<name>…]` rewrites only the named references, from this machine's software adapter; nothing is written without naming it. Commit references made with the pinned Lavapipe: CI's "Golden images" job ([CI gates](#ci-gates)) installs the pinned Lavapipe, fails if another adapter renders (`CHROMAVEL_GOLDEN_DRIVER`), and uploads `target/golden/` as the artifact `golden-failures` when a reference differs; a reference can be taken from its `actual.png`. The pull request must say why the output changed, and the reviewer looks at the image diff. Bulk regeneration without explanation is rejected.

**Scope discipline.** Scenes are small (typically 256 × 256) and test one thing. The reference document (defined in [non-functional-requirements.md](../product/non-functional-requirements.md#reference-environments)) is the only large scene.

## Property and determinism tests

- A shared generator produces random valid documents and random valid commands.
- Standard properties, applied to every new op and command: inverse correctness; invariants hold after every step; serialize then deserialize gives an equal document; full undo returns to the initial document; redo returns to the final one.
- Determinism: the same command log gives byte-identical serialized documents natively and in WebAssembly.
- The two-replica simulation from [SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md) runs here.
- Failing cases are saved as regression seeds in the repository.

## Fuzzing

Every parser of untrusted bytes has a fuzz target before it ships ([NFR-81](../product/non-functional-requirements.md#security-and-privacy), [security.md](../architecture/security.md#untrusted-content)):

| Target | From |
| --- | --- |
| `.chromavel` container and `document.json` (including migrations) | M2.8 |
| Image decoding wrapper (dimension and memory limits) | M2.5 |
| Font loading | M2.7 |
| Bridge message decoding | M2.3 |
| SVG import, PDF import, PSD import | Their milestones in Phase 7 |

Rules: a fuzz target asserts "no panic, no hang, bounded memory", and for document inputs "a loaded document satisfies all invariants". Crashes become regression tests with the minimized input committed. Corpora are seeded from the test fixtures.

## UI and end-to-end tests

- **Component tests** use a fake engine client that replays view models and records commands. They do not start the WebAssembly engine.
- **End-to-end tests** run the real engine in real browsers (Chromium, Firefox, WebKit) and cover journeys, not features: create, edit, save, reload, export. Assertions prefer engine state (queried through a test hook) and exported bytes over screenshots of the whole application. The few interface screenshots (SPEC-EDT-010 T-15) are compared only in CI, against baselines taken on the CI image by the manual "Visual snapshot baselines" workflow.
- Canvas content in end-to-end tests is checked by exporting or by reading a test-only state query, not by pixel-matching browser screenshots, which are too unstable.
- **GPU backends:** CI runners have no GPU, so browser tests there render with WebGL2 on a software adapter (SwiftShader in Chromium). Tests that need WebGPU skip themselves when it is unavailable; run them locally on a machine with a GPU with `CHROMAVEL_E2E_GPU=1 just test-e2e`, which gives headless Chromium the flags WebGPU needs on Linux ([M1.4 spike report](../architecture/technical-decisions.md#spike-report-m14-2026-12-15), finding 7). Firefox and Playwright's WebKit cannot render in a worker without a GPU, so in CI the rendering tests run in Chromium only and skip themselves elsewhere (finding 9).
- Tests select elements by role and accessible name, which doubles as an accessibility check.
- Flaky tests are quarantined within a day with a linked task and fixed or deleted within two weeks. Retrying until green is not a fix.

## Accessibility tests

Targets are in [non-functional-requirements.md](../product/non-functional-requirements.md#accessibility).

- **Automated:** axe-core runs on every screen and dialog state in component and end-to-end tests; violations fail CI.
- **Keyboard journeys:** each MVP journey has a keyboard-only end-to-end variant (no pointer events), including canvas work through commands and keyboard selection.
- **Announcements:** tests assert that live-region messages are emitted for selection changes, task progress and errors.
- **Manual checks per release:** one screen reader pass on the MVP journeys (NVDA with Firefox, VoiceOver with Safari), 200% zoom, forced-colors mode, reduced motion. Results are recorded in the release checklist.
- The canvas is a single focusable application region with engine-driven announcements; its limits are stated in [known-limitations.md](../tasks/known-limitations.md).

## Performance tests

Budgets and method are in [performance-guidelines.md](performance-guidelines.md). In short: Criterion micro-benchmarks for engine functions; a frame-time harness that replays input scripts against the reference document and reports percentiles; size checks for the WebAssembly binary and JavaScript bundles; startup timing in Playwright. Size checks gate every change; timing checks compare against a stored baseline with a noise margin and gate changes labeled `perf` and nightly runs.

Until the frame-time harness exists, the compositor's TR-2 budget is a GPU test that needs a hardware adapter and is run by hand: `cargo test -p chromavel-render --release --lib perf_ -- --ignored --nocapture` (SPEC-RND-001 T-12).

## Coverage

- Target: at least 80% line coverage in `chromavel-core` ([NFR-90](../product/non-functional-requirements.md#maintainability)), measured with `cargo llvm-cov`, reported in CI.
- Coverage is a signal for finding untested behavior, not a goal. A change that lowers core coverage needs a reason; a test written only to raise the number is rejected.
- Every `T-n` scenario in a specification maps to at least one test; the test name or a comment carries the specification ID.

## Test data

- Fixtures live under `tests/fixtures/` with a `README` stating origin and license for every file. Only files we created or that are clearly licensed for redistribution are committed.
- Images are small and synthetic where possible (gradients, charts, checkerboards); a few real photographs are kept for adjustment tests.
- Fonts in tests are the bundled open-licensed fonts.
- File-format fixtures for every released format version are kept forever.
- No fixture contains personal data.

## CI gates

A change cannot merge unless these pass. Gates apply from the milestone that introduces the thing they check.

| Gate | From |
| --- | --- |
| `cargo fmt --check`, Prettier check | M1.2 |
| Clippy with warnings denied; ESLint; TypeScript type check | M1.2 |
| Rust unit, property and integration tests | M1.2 |
| TypeScript unit and component tests | M1.2 |
| `cargo deny` (licenses, advisories, bans); `pnpm audit` | M1.2 |
| Crate dependency-direction check | M1.2 |
| Rust documentation builds without warnings | M1.2 |
| Markdown link and anchor check over `docs/` | M1.2 |
| WebAssembly build and WebAssembly tests | M1.3 |
| WebAssembly and bundle size budgets | M1.3 |
| Generated bridge types are up to date | M1.3 |
| Engine bridge in the browser: worker round trip and panic report on Chromium, Firefox and WebKit (SPEC-ENG-003 T-11, T-12) | M1.3 |
| Golden-image tests (software adapter) | M1.6 |
| Cross-backend golden subset (WebGPU and WebGL2) | M2.4 |
| Shader validation | M2.4 |
| File-format fixtures load; migration tests | M2.8 |
| End-to-end smoke journeys on three browser engines | M3.11 |
| Accessibility checks | M1.5 |
| Short fuzz run for changed parsers | M2.8 |
| Server tests against PostgreSQL | M6.1 |

A pull request that changes only Markdown files (specifications, plans, status documents) runs only the Markdown link check, the dependency policy and the sign-off check: the CI workflow's "Changed files" job finds no other file, and the Rust, WebAssembly, TypeScript, golden-image and browser jobs are skipped, which satisfies their required checks (maintainer, 2026-12-19). Pushes to `main` always run every job.

Nightly: extended property tests, full fuzzing, full cross-backend goldens, performance baselines. A nightly failure opens a task automatically and is treated as a broken build.

Total CI time for a typical change stays within 15 minutes ([NFR-92](../product/non-functional-requirements.md#maintainability)); when it does not, tests are moved to a slower tier deliberately rather than skipped.

## Writing good tests

- Test behavior stated in a specification, not implementation details.
- One reason to fail per test. Name the behavior.
- Prefer the lowest level that can observe the behavior: a formula is a unit test, not an end-to-end test.
- A bug fix starts with a failing test that reproduces the bug.
- Tests are deterministic: fixed seeds (logged), no real time, no network, no dependence on test order.
