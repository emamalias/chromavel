# Phase 1 — Foundation

**Goal:** a repository that builds, tests and deploys an empty editor shell, plus proof that the chosen rendering approach works in every target browser.

**Release:** v0.1 (MVP) · **Status:** see [milestones.md](milestones.md#phase-1--foundation)

**Why first:** the riskiest assumptions in the architecture are in [ADR-003](../architecture/technical-decisions.md#adr-003-wgpu-as-the-rendering-backend) and [ADR-005](../architecture/technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded). They must be confirmed or replaced before the engine is built on them.

**Phase exit:** a pull request that changes Rust and TypeScript runs through CI, produces a deployable static site in which a worker-hosted WebAssembly module draws GPU-rendered test content, and a CLI renders the same content to a PNG that a golden test compares.

```mermaid
flowchart LR
    M11["M1.1 Scaffold"] --> M12["M1.2 CI"]
    M11 --> M13["M1.3 WASM pipeline"]
    M11 --> M15["M1.5 App shell"]
    M13 --> M14["M1.4 Rendering spike"]
    M14 --> M16["M1.6 CLI + golden harness"]
```

---

## M1.1 — Repository and workspace scaffold

- **Objective:** an organized, licensed repository with pinned toolchains where every later milestone has an obvious place to put code.
- **Scope:** Cargo workspace and pnpm workspace per [system-overview.md](../architecture/system-overview.md#repository-layout); only the crates and packages needed by Phase 1 are created (`chromavel-core` as an empty library with one test, `apps/web`, `packages/engine-client`, `packages/ui`); `chromavel-wasm` is created by M1.3, which first gives it content. Out of scope: any feature code.
- **Features:** none directly; enables all.
- **Technical considerations:** pin the Rust toolchain with `rust-toolchain.toml` (stable, with the `wasm32-unknown-unknown` target) and Node and pnpm versions; shared lint configuration at the workspace root (`[workspace.lints]`, `rustfmt.toml`, ESLint, Prettier, TypeScript project references); `.editorconfig`; a task runner (`just` or package scripts) exposing the same commands locally and in CI. The license is MIT ([ADR-019](../architecture/technical-decisions.md#adr-019-mit-license-for-the-whole-project)) and `LICENSE` already exists; contributions use a Developer Certificate of Origin sign-off ([ADR-021](../architecture/technical-decisions.md#adr-021-developer-certificate-of-origin-for-contributions)).
- **Dependencies:** none.
- **Deliverables:** workspace manifests; `LICENSE`; `SECURITY.md`; `CODE_OF_CONDUCT.md`; root `CONTRIBUTING.md` pointing to [contribution-guide.md](../development/contribution-guide.md); documented commands in [development-guidelines.md](../development/development-guidelines.md#commands) and `CLAUDE.md`.
- **Testing:** one trivial Rust test and one trivial TypeScript test run through the documented commands.
- **Performance:** clean build of the scaffold in under two minutes on the reference laptop.
- **Acceptance criteria:**
  - [x] A fresh clone builds and tests with one documented command per toolchain.
  - [x] Formatting and lint commands pass and are documented.
  - [x] License and contribution agreement decisions are recorded as ADRs.
  - [x] The commands section of `CLAUDE.md` lists the real commands.
- **Complexity:** Small

## M1.2 — Continuous integration and quality gates

- **Objective:** every change is checked automatically for the properties this project depends on.
- **Scope:** GitHub Actions workflows for Rust (format, Clippy, tests, documentation build), TypeScript (type check, lint, tests), dependency policy, and a static-site build artifact. Out of scope: deployment to production hosting, release automation (later in [release-strategy.md](../development/release-strategy.md)).
- **Features:** supports NFR-82, NFR-91, NFR-92.
- **Technical considerations:** caching for Cargo and pnpm; `cargo deny` for licenses, advisories and banned crates; a crate-dependency-direction check implementing [the dependency rules](../architecture/system-overview.md#crate-dependency-rules); a Markdown link checker for `docs/`; least-privilege workflow permissions and pinned action versions ([security.md](../architecture/security.md#supply-chain-and-build-integrity)).
- **Dependencies:** M1.1.
- **Deliverables:** workflow files; `deny.toml`; branch protection recommendations in the contribution guide; a pull request template containing the definition-of-done checklist.
- **Testing:** a deliberately failing change in each category is shown to fail CI (verified once, then reverted).
- **Performance:** CI for a typical change completes within 15 minutes ([NFR-92](../product/non-functional-requirements.md#maintainability)).
- **Acceptance criteria:**
  - [x] All gates listed in [testing-strategy.md](../development/testing-strategy.md#ci-gates) that apply to existing code are enforced.
  - [x] A dependency with a disallowed license fails the build.
  - [x] A broken relative link in `docs/` fails the build.
- **Complexity:** Small

## M1.3 — WebAssembly pipeline and worker bootstrap

- **Objective:** Rust code runs inside a dedicated worker in the web app and exchanges typed messages with the main thread.
- **Scope:** build `chromavel-wasm` with `wasm-bindgen`; load it in a module worker through Vite; `EngineClient` with request and response correlation; one round-trip command (`GetEngineInfo` returning version and build information); panic capture; generated TypeScript types for the message envelope. Out of scope: rendering, document logic.
- **Features:** foundation for the bridge ([SPEC-ENG-003](../specifications/engine/engine-bridge.md), sections "Envelope" and "Lifecycle").
- **Technical considerations:** resolve [OQ-07](../architecture/open-questions.md#oq-07-type-generation-for-the-bridge); size-optimized release profile and `wasm-opt`; streaming instantiation; development builds must rebuild quickly (measure the edit-to-reload loop); error and panic paths cross the boundary as structured values.
- **Dependencies:** M1.1.
- **Deliverables:** build scripts; worker entry; `EngineClient` skeleton; generated types committed or generated in the build with a CI check for staleness; an ADR resolving OQ-07.
- **Testing:** Rust unit test for the message codec; browser test that sends a command and receives a typed result; test that a deliberate panic produces a fatal event rather than a silent hang.
- **Performance:** record the compressed binary size as the baseline for [NFR-10](../product/non-functional-requirements.md#loading-and-size); worker ready within 500 ms on the reference laptop with a warm cache.
- **Acceptance criteria:**
  - [x] The web app displays the engine version obtained from the worker.
  - [x] Message types are generated from Rust; hand-written duplicates do not exist.
  - [x] An engine panic is reported to the UI with a message.
  - [ ] Works in Chrome, Firefox and Safari. Verified in Chrome and Firefox, and in WebKit through Playwright; the manual Safari check is T-0096.
- **Complexity:** Medium

## M1.4 — Rendering spike

- **Objective:** confirm or reject ADR-003 and ADR-005 with evidence.
- **Scope:** `chromavel-render` initializes `wgpu` on an `OffscreenCanvas` inside the worker; draws a test scene (several textured, transformed, semi-transparent quads; one pass through an intermediate float target; one custom fragment shader); handles resize and device-pixel ratio; selects WebGPU or WebGL2 at runtime with a way to force each. The spike code is kept only if it meets the coding standards; otherwise it is rewritten in M2.4. Out of scope: any document concept.
- **Features:** validates the basis for all rendering.
- **Technical considerations:** investigate [OQ-05](../architecture/open-questions.md#oq-05-webassembly-binary-size) and [OQ-06](../architecture/open-questions.md#oq-06-float-render-targets-on-webgl2); canvas transfer and presentation timing from a worker; device loss handling; behavior when no adapter is available.
- **Dependencies:** M1.3.
- **Deliverables:** working spike in the web app behind a development route; a written report appended to the ADRs with: browser and backend matrix, frame times, binary size, float-target availability, issues found; ADR-003 and ADR-005 updated to `Accepted` or replaced.
- **Testing:** manual matrix across Chrome, Edge, Firefox and Safari on at least two operating systems, both backends where available; automated smoke test that the canvas is non-blank in a headless browser.
- **Performance:** the test scene renders at 60 fps on the reference laptop on both backends; record first-frame time.
- **Acceptance criteria:**
  - [ ] The confirmation criteria in ADR-003 are met, or a replacement ADR is accepted. Met in Chromium and Firefox on Linux, both backends ([spike report](../architecture/technical-decisions.md#spike-report-m14-2026-12-15)); Safari and a second operating system remain (T-0107). Not met in full: the maintainer accepted ADR-003 on this evidence and closed M1.4 (2026-12-15).
  - [x] Forcing WebGL2 produces visually equivalent output to WebGPU. Identical readbacks on hardware in Chromium and Firefox; checked by `render-spike.spec.ts` where WebGPU is available.
  - [x] Losing the device and restoring it re-renders without reloading the page. Both backends in Chromium and Firefox; `render-spike.spec.ts` in CI.
  - [x] With GPU access disabled, the app shows the unsupported-device screen. The spike route shows it on `gpu.unavailable` (Chromium with GPU and WebGL disabled, `render-spike.spec.ts`); the shell's screen of M1.5 uses the same result.
  - [x] OQ-05 and OQ-06 have recorded measurements and decisions. Devices beyond the development machine are added by T-0107.
- **Complexity:** Medium

## M1.5 — Application shell and design system base

- **Objective:** the editor's frame exists with accessible, themed, localized chrome and no editing features.
- **Scope:** routes (`/` and `/edit/:projectId`); editor layout regions per [frontend-architecture.md](../architecture/frontend-architecture.md#editor-screen-layout); design tokens with light and dark themes; base components needed by the MVP (button, toggle, menu, tooltip, dialog, popover, tabs, slider, number field, select, toast); command registry skeleton with menu generation; message catalog mechanism; error boundaries; unsupported-device screen. Out of scope: panels' real content, canvas interaction.
- **Features:** PL-16; groundwork for ED-12, ED-13.
- **Technical considerations:** React Aria Components wrapped in `packages/ui`; CSS Modules with cascade layers and custom properties; container queries for panel collapse; focus management and region navigation shortcut; lint rule against hard-coded strings.
- **Dependencies:** M1.1.
- **Deliverables:** `packages/ui` with documented components (a simple component gallery route in development builds); application shell; the specification [SPEC-EDT-010](../specifications/editor/application-shell.md) written before implementation.
- **Testing:** component tests for keyboard behavior; automated accessibility checks on the shell and each component; visual snapshots in light and dark themes.
- **Performance:** editor route JavaScript and CSS within [NFR-11](../product/non-functional-requirements.md#loading-and-size); no layout shift after first paint.
- **Acceptance criteria:**
  - [x] All shell regions are reachable and operable by keyboard with visible focus.
  - [x] Automated accessibility checks report no violations. In Firefox, the editor and recovery dialog are checked in Chromium and WebKit only ([TD-28](../tasks/technical-debt.md)).
  - [x] Theme follows the system preference and can be overridden.
  - [x] No user-visible string is hard-coded outside the catalog.
  - [x] The layout remains usable at 1024 × 768 and at 200% zoom.
- **Complexity:** Medium

## M1.6 — Headless CLI and golden-image harness

- **Objective:** rendering can be run and verified without a browser, giving every later rendering milestone an automated test path.
- **Scope:** `chromavel-cli` with a `render` subcommand that draws a built-in test scene (later: a document) to PNG using native `wgpu`; a golden-image comparison library with per-pixel tolerance and a differing-pixel budget; a test helper that renders, compares, and writes actual and difference images on failure; CI configured with a software GPU adapter. Out of scope: document loading (arrives in M2.4 and M2.8).
- **Features:** PL-15 (first step); supports PR-06, NFR-22, NFR-23.
- **Technical considerations:** choose and document the software adapter for CI; define tolerances in [testing-strategy.md](../development/testing-strategy.md#golden-image-tests); golden images stored in the repository under `tests/golden/` with an update command that requires an explicit flag; texture read-back with row padding handled correctly.
- **Dependencies:** M1.4.
- **Deliverables:** CLI binary; comparison library; first golden test of the spike scene; documentation of how to add and update golden images.
- **Testing:** the harness itself is tested with images that should pass, should fail, and differ only within tolerance.
- **Performance:** a golden test renders and compares a 1024 × 1024 image in under one second on CI after adapter initialization.
- **Acceptance criteria:**
  - [x] `chromavel render` produces a PNG identical within tolerance to the browser's output for the test scene. Verified 2026-12-15 by `render-spike.spec.ts` against `tests/golden/spike-scene.png` (cross-backend class): Chromium's WebGL2 on SwiftShader, as in CI, 24 of 65,536 pixels differ; Firefox's WebGL2 on an AMD GPU, 1. WebKit could not launch on the maintainer's machine.
  - [x] Golden tests run in CI on a machine without a GPU. Verified 2026-12-15: the "Golden images" job on `ubuntu-24.04` (no GPU) installed `mesa-vulkan-drivers` `24.0.5-1ubuntu1` and passed `just test-golden` (2 tests) with the driver pin enforced ([#27](https://github.com/emamalias/chromavel/pull/27)).
  - [x] A deliberate one-shade color change in the scene fails the test and produces a difference image. Verified 2026-12-15: lowering one quad's green by 1/255 in `scene.rs` failed `spike_scene` on the pinned Lavapipe (1,355 pixels differ) and wrote `target/golden/spike-scene/difference.png`, which marks that quad.
- **Complexity:** Medium
