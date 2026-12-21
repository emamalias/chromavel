# Development Guidelines

How work is done in this repository: the workflow from idea to merged change, the commands, the definition of done, and the rules for dependencies and documentation. Code style lives in [coding-standards.md](coding-standards.md); testing in [testing-strategy.md](testing-strategy.md).

## Principles

1. **Documentation leads.** A feature is specified before it is built. Code that contradicts a specification is a bug in one of the two, and the pull request must fix whichever is wrong.
2. **One milestone at a time, in small pull requests.** A milestone is delivered as a sequence of changes that each keep `main` working.
3. **Only the engine changes the document**, and only through reversible ops ([ADR-007](../architecture/technical-decisions.md#adr-007-node-tree-with-stable-ids-mutated-only-by-reversible-ops)). No shortcut around this is acceptable, including in tests and prototypes that are merged.
4. **Extend through registries.** A new tool, adjustment, effect, importer or exporter is added by registering it, not by editing a central `match` ([rust-engine-architecture.md](../architecture/rust-engine-architecture.md#registries)).
5. **Measure before optimizing, and before claiming.** Performance work starts from a benchmark; a technology is not declared suitable until the spike named in the roadmap has passed.
6. **Leave no silent gaps.** If something is skipped, deferred or approximated, record it in [technical-debt.md](../tasks/technical-debt.md) or [known-limitations.md](../tasks/known-limitations.md) in the same change.

## Workflow for a feature

```mermaid
flowchart TD
    A[Pick the next milestone in milestones.md] --> B{Specification exists and is Approved?}
    B -- No --> C[Write or finish the specification from the template; resolve its open questions]
    C --> B
    B -- Yes --> D[Read: architecture docs it links, the milestone entry, the specification]
    D --> E[Break the implementation checklist into tasks in backlog.md]
    E --> F[Implement one checklist step: tests first where practical]
    F --> G[Run the local checks]
    G --> H[Pull request: links milestone and specification; definition of done]
    H --> I{More steps?}
    I -- Yes --> F
    I -- No --> J[Verify every acceptance criterion; tick the boxes]
    J --> K[Update statuses: specification, milestones.md, feature inventory, backlog]
```

1. **Choose work** from [milestones.md](../roadmap/milestones.md) in dependency order, or a task from [backlog.md](../tasks/backlog.md).
2. **Check the specification.** Its status must be `Approved` (see [specifications/README.md](../specifications/README.md#status-values)). If it is `Draft`, resolving its open questions and getting it approved is the first task. If it does not exist, write it from the [template](../specifications/_templates/feature-specification-template.md).
3. **Check decisions.** If the milestone depends on a `Proposed` ADR or an open question, the spike or decision comes first ([technical-decisions.md](../architecture/technical-decisions.md), [open-questions.md](../architecture/open-questions.md)).
4. **Implement** following the specification's implementation checklist, one step per pull request where possible. Implement only what the step needs. Do not add features, options or abstractions the specification does not ask for.
5. **Test** as the specification's testing scenarios require. Each scenario ID (`T-1`…) should be traceable to a test.
6. **Verify acceptance criteria** by running the thing, not by reading the code. Tick a criterion only when it has been observed to hold.
7. **Update documentation and status** (see [Keeping documentation current](#keeping-documentation-current)).

## Changing the architecture

Any change to crate boundaries, the document model, the op set, the file format, the bridge protocol, the rendering approach, or a technology choice needs a decision record **before** the code:

1. Add or amend an ADR in [technical-decisions.md](../architecture/technical-decisions.md) using the record format there (context, options with limitations, decision, consequences).
2. Update the affected architecture documents and specifications in the same pull request.
3. If the change resolves an open question, mark it resolved in [open-questions.md](../architecture/open-questions.md) with a link to the ADR.

An ADR is never edited to change its meaning after acceptance; it is superseded by a new one.

## Commands

The task runner is [`just`](https://just.systems/), so that local and CI invocations are identical. The recipes are in the root [`justfile`](../../justfile); `just` with no argument lists them.

**Prerequisites:** `rustup`, Node 26.15.0 (pinned in `.node-version` and `package.json`; pnpm refuses other versions), pnpm 12.29.0 (pinned in `package.json`), and `just` (`cargo install just --locked`). The Rust toolchain itself is pinned in `rust-toolchain.toml` and installed by `just setup`.

**A fresh clone:** `just setup`, then `just check`.

| Purpose | Command | What it runs | Available |
| --- | --- | --- | --- |
| Install toolchains and dependencies | `just setup` | `rustup toolchain install` (toolchain and targets from `rust-toolchain.toml`), `pnpm install --frozen-lockfile` (includes `binaryen` for `wasm-opt`), `cargo install cargo-deny`, `cargo install wasm-bindgen-cli` (the version pinned for the `wasm-bindgen` crate), `playwright install chromium firefox webkit` (the browsers only; their system libraries need `playwright install-deps` as root, or the Playwright container image) | Now |
| Run the web app in development | `just dev` | `build-wasm`, then `tools/src/wasm-watch.ts` (rebuilds the engine when Rust sources or Cargo manifests change) next to the Vite development server for `apps/web`; the page reloads once per rebuild, about 2.5 s after an edit on a development machine | Now |
| Build everything | `just build` | `build-web` (which runs `build-wasm`), then `cargo build --workspace` | Now |
| Web app | `just build-web` | `build-wasm`, then `vite build` of `apps/web` into `apps/web/dist/` | Now |
| Test-hooks builds | `just build-wasm-test-hooks`, `just build-web-test-hooks` | The engine with the `test-hooks` feature into `packages/engine-client/wasm-test-hooks/`, and `apps/web` against it (`vite build --mode test-hooks`) into `apps/web/dist-test-hooks/`; for browser tests only, never deployed ([SPEC-ENG-003](../specifications/engine/engine-bridge.md#m13-subset)) | Now |
| WebAssembly engine | `just build-wasm` | Release build of `chromavel-wasm` with the `wasm-release` profile, `wasm-bindgen` into `packages/engine-client/wasm/` (not committed), `wasm-opt -Oz`, then `tools/src/wasm-size.ts` prints the raw and Brotli size | Now |
| All checks, as CI runs them | `just check` | `fmt-check`, `build-wasm` (the type check needs the engine's bindings), `lint`, `test-rust`, `test-wasm`, `test-web`, `doc-rust`, `gen-types-check`, `deps-check`, `docs-check` (the dependency policy is separate: `just deny`) | Now |
| Format | `just fmt` | `cargo fmt --all`, `pnpm format` (Prettier; Markdown is excluded) | Now |
| Check formatting | `just fmt-check` | `fmt-check-rust` (`cargo fmt --all -- --check`) and `fmt-check-web` (`pnpm format:check`) | Now |
| Lint | `just lint` | `lint-rust` (`cargo clippy --workspace --all-targets -- -D warnings`, again with `--all-features`, and for `chromavel-wasm` and `chromavel-core` on `wasm32-unknown-unknown`) and `lint-web` (`pnpm -r lint`, `pnpm -r typecheck`; the type check needs `just build-wasm` first) | Now |
| Rust tests | `just test-rust` | `cargo test --workspace`, then again with `--all-features` (enables `test-hooks`), then `chromavel-core` in release with `--include-ignored` and `CHROMAVEL_PROPTEST_CASES=10000`: the performance tests, ignored in debug builds because their budgets apply to release builds, and the SPEC-ENG-002 property tests at 10,000 cases; then the SPEC-TYP-001 typesetter tests (`chromavel-text`, `typesetter::`) in release with `--include-ignored`, for the 5,000-character layout time (T-11), and their fuzz tests (T-12) at 20,000 cases; then the SPEC-AST-001 decoder fuzz test (`chromavel-imaging`, `--test fuzz`) in release at 20,000 cases; then the SPEC-EDT-008 paste fuzz test (`chromavel-engine`, `--test fuzz t9_`, T-9) in release at 20,000 cases, the SPEC-EDT-009 project jobs fuzz test (`--test fuzz t4_project`, T-4) in release at 20,000 cases; the SPEC-IMG-001 formula property test (`chromavel-render --lib adjust::basic_tests::t11`, T-11) in release at 10,000 cases; then the SPEC-ENG-004 loader fuzz test (`chromavel-io`, `--test fuzz`, T-10) at 20,000 cases and the save and load times (`--test perf`, T-12, ignored in debug builds) in release; then the SPEC-AST-001 import time and memory tests (`chromavel-engine`, `--test imports`, T-10 and T-11, ignored in debug builds) in release, one thread at a time because they count allocations; then the SPEC-EDT-003 input time per event (`--test input_perf`, T-10, ignored in debug builds) and the SPEC-EDT-002 marquee time (T-10) and drag time (T-28) and the SPEC-EDT-004 drawing time (T-10) and the SPEC-TYP-002 typing time (T-11) in release; then the SPEC-EDT-006 selection values for 1,000 shapes (`--lib`, `session::params::tests::t8`, T-8) and the SPEC-EDT-007 `Align` and `Distribute` times on 1,000 shapes (`input_perf`, T-13) and the SPEC-EDT-008 copy and paste times on 500 nodes (`input_perf`, T-11) in release, and the SPEC-EDT-009 `SerializeDocument` time on 500 nodes (`input_perf`, T-30) and the SPEC-EDT-011 snapping time on 1,000 visible nodes (`input_perf`, T-17) and the SPEC-EDT-012 reparenting and page switch times (`input_perf`, T-14) in release | Now |
| WebAssembly tests | `just test-wasm` | `cargo test -p chromavel-wasm --target wasm32-unknown-unknown`, without and with `--features test-hooks`: `wasm-bindgen-test` in Node (`.cargo/config.toml` sets the runner) | Now |
| WebAssembly tests in browsers | `just test-wasm-browsers` | The same with `test-hooks`, in headless Chrome and then Firefox (`WASM_BINDGEN_USE_BROWSER`); needs the browsers and `chromedriver` and `geckodriver` on `PATH` or in `CHROMEDRIVER` and `GECKODRIVER`; CI uses the ones in the runner image | Now |
| Size budgets | `just size-check` | `build-web`, then `tools/src/size-budget.ts`: Brotli sizes of the WebAssembly (NFR-10) and of the JavaScript and CSS (NFR-11) against the budgets read from [non-functional-requirements.md](../product/non-functional-requirements.md#loading-and-size); fails when over; writes `target/size-report/`; `SIZE_BASELINE=<report.json>` adds the change against main | Now |
| Rasterizer benchmark | `just raster-bench` | The OQ-02 benchmark of [ADR-024](../architecture/technical-decisions.md#adr-024-vello_cpu-as-the-vector-rasterizer) (`chromavel-render` with `raster-spike`): speed natively and in WebAssembly in Node (production profile, then with `simd128`), coverage quality against exact references, and each candidate's Brotli size over a baseline probe; prints Markdown tables | Now |
| Text-stack benchmark | `just text-bench` | The OQ-03 benchmark of [ADR-010](../architecture/technical-decisions.md#adr-010-text-stack) (`chromavel-text` with `text-spike`): layout time of Parley and `cosmic-text` natively and in WebAssembly in Node, corpus correctness, glyph-position hashes to compare between the builds, and each candidate's Brotli size over a baseline probe, on the bundled fonts in `assets/fonts/` | Now |
| TypeScript tests | `just test-web` | `pnpm -r test` (Vitest); the project store's import and pack test (SPEC-EDT-009 T-11) loads the WebAssembly build, so it needs `just build-wasm` first | Now |
| Rust documentation | `just doc-rust` | `cargo doc --workspace --no-deps` with warnings denied | Now |
| Crate dependency rules | `just deps-check` | `tools/src/crate-deps.ts` over `cargo metadata`: the [crate dependency rules](../architecture/system-overview.md#crate-dependency-rules) | Now |
| Golden-image tests | `just test-golden` | `cargo test -p chromavel-cli --features test-hooks --test golden -- --ignored` (with the selection picture of SPEC-EDT-008 T-13; the thumbnail, SPEC-EDT-009 T-5; the adjusted images of SPEC-IMG-001 T-7, T-10 and T-17, which need the test adjustment of `test-hooks`), then the renderer's GPU tests (`cargo test -p chromavel-render --lib gpu_tests image_tests vector_tests -- --ignored`, with the adjustment chains of SPEC-IMG-001 T-3 – T-6, T-18 and T-19 in `adjust::gpu_tests`, and `vector_tests::perf_` and `adjust::gpu_tests::perf_`, SPEC-IMG-001 T-12, in release), the CLI `render`, project-file and `export` tests (`cargo test -p chromavel-cli --test render --test project --test export -- --ignored`; `export` is SPEC-EXP-001 T-8's CLI part and T-18), the format fixtures against the golden images beside them in `tests/fixtures/format/v<N>/` (`--test format_fixtures`, SPEC-ENG-004 T-5; `CHROMAVEL_GOLDEN_UPDATE=<name>` rewrites one) and the session's renderer and export tests (`cargo test -p chromavel-engine --lib rendering_tests export_tests -- --ignored`, SPEC-EXP-001 T-1, T-2, T-5 – T-7, T-13, T-15 and T-17; the scenes exported through the export task are in `--test golden`), the export's memory in release (`cargo test -p chromavel-engine --release --test export_memory -- --ignored`, SPEC-EXP-001 T-16), and the 500-node export times in release (`cargo test -p chromavel-engine --release --test export_time -- --ignored --nocapture`, SPEC-EXP-001 T-11, printed for each adapter): renders the golden scenes on the software adapter (needs Lavapipe: `mesa-vulkan-drivers` or `vulkan-swrast`) and compares them with `tests/golden/`; on failure the expected, actual and difference images are in `target/golden/<name>/` ([golden image tests](testing-strategy.md#golden-image-tests)) | Now |
| Update golden images | `just golden-update <name>[,<name>…]` | The same with `CHROMAVEL_GOLDEN_UPDATE` set: rewrites only the named references; the pull request explains the change and the reviewer looks at the image diff | Now |
| End-to-end tests | `just test-e2e` | `build-web` and `build-web-test-hooks`, `cargo build -p chromavel-cli` (the browser goldens compare their frames with the references through `chromavel compare`), then Playwright in Chromium, Firefox and WebKit, each build served by `vite preview` (`apps/web/playwright.config.ts`), including SPEC-ENG-003 T-3 (the shared script through the worker) and T-4 and T-9 (bridge performance, printed for every browser), the compositor's golden scenes through the editor's session and a lost WebGL2 context (SPEC-RND-001 T-13, SPEC-AST-001 T-5, SPEC-TYP-001 T-6 – T-9, TD-42) the OPFS store and imports through the job worker (SPEC-AST-001), and the export dialog against the canvas, the golden references and `chromavel export`, by keyboard, with the 500-node times and axe (SPEC-EXP-001 T-1, T-8, T-10, T-11, T-21, `export.spec.ts`) against the test-hooks build, the test adjustment in the properties panel of the test-hooks build and an unknown adjustment in the production build (SPEC-IMG-001 T-21, `adjustments.spec.ts`, on both builds), and the `image-invert` scenes among the compositor's goldens (SPEC-IMG-001 T-10's M4.1 part), and SPEC-EDT-011's rulers, guides and grids (T-23, `rulers-guides.spec.ts`), snapping (T-24, `snapping.spec.ts`), the command palette (T-25, `command-palette.spec.ts`), the keyboard and axe checks (T-26, `rulers-guides-a11y.spec.ts` and `command-palette.spec.ts`), its pseudo-locale and shortcut parts (T-27, T-28), its overlay scenes among the compositor's goldens (T-15) and the snapping and palette times in Chromium (T-29, `snapping-performance.spec.ts`); with `CHROMAVEL_E2E_GPU=1`, Chromium also gets WebGPU (needs a GPU); with `CHROMAVEL_E2E_SNAPSHOTS=1`, the visual snapshots of SPEC-EDT-010 T-15 are compared, as CI does: they depend on the machine's fonts, so local runs skip them, and the manually run "Visual snapshot baselines" workflow (`.github/workflows/snapshots.yml`) produces the baselines to commit | Now |
| Benchmarks | `just bench` | Criterion benchmarks and the frame-time harness | With the first benchmark |
| Dependency policy | `just deny` | `cargo deny check` (`deny.toml`), `pnpm audit`, `tools/src/npm-licenses.ts` (npm licenses against the `deny.toml` allow-list); needs network | Now |
| Documentation checks | `just docs-check` | `tools/src/doc-links.ts`: relative links and heading anchors in `docs/`, `README.md`, `CLAUDE.md` resolve; external links are not checked | Now |
| DCO sign-off | `just sign-off-check <base>..<head>` | `tools/src/sign-off.ts`: every non-merge commit is signed off by its author | Now |
| Regenerate the file-format schema | `just gen-schema` | Runs the `chromavel-io` test that generates the JSON Schema of `document.json` from the core types (`schemars`, behind `chromavel-core`'s `schema` feature) with `CHROMAVEL_SCHEMA_UPDATE=1`, writing `docs/specifications/engine/project-file-format.schema.json`; without the variable the test fails while the file is stale | Now |
| Regenerate bridge types | `just gen-types` | Runs the ignored `chromavel-engine` test that writes `packages/engine-client/src/generated/protocol.ts` from the Rust protocol types (ts-rs, [ADR-022](../architecture/technical-decisions.md#adr-022-bridge-types-generated-with-ts-rs-sent-as-structured-clone-objects)), then formats it with Prettier | Now |
| Check bridge types | `just gen-types-check` | `gen-types`, then fails if git shows a difference or an untracked file in `packages/engine-client/src/generated/` | Now |
| Headless render | `cargo run -p chromavel-cli -- render <file> -o out.png` | | M1.6 |

A command is added to the `justfile` by the task that first needs it, and its row here is updated in the same change.

Running one test: `cargo test -p chromavel-core <name>`; `pnpm --filter web test <pattern>`.

## Definition of done

A change is done when all of the following hold. The pull request template repeats this list.

- [ ] It implements a named checklist step, task or fix, and nothing unrelated.
- [ ] The specification was read, and behavior matches it; or the specification was corrected in this change with a change-log entry.
- [ ] Tests cover the new behavior at the levels the specification names; they fail without the change.
- [ ] `just check` passes locally; CI is green.
- [ ] Rendering changes include golden tests; intentional golden changes are explained and the image diffs were reviewed.
- [ ] Performance-sensitive changes include a benchmark result compared with the budget in [performance-guidelines.md](performance-guidelines.md).
- [ ] Public Rust items are documented; user-visible strings are in message catalogs; new UI is keyboard-operable and labeled.
- [ ] New ops target by ID, are deterministic, serializable and fine-grained ([SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md)).
- [ ] File-format changes include a version decision, a migration and fixtures ([release-strategy.md](release-strategy.md#file-format-compatibility)).
- [ ] New dependencies follow [Adding a dependency](#adding-a-dependency).
- [ ] Shortcuts taken are recorded in [technical-debt.md](../tasks/technical-debt.md); user-visible gaps in [known-limitations.md](../tasks/known-limitations.md).
- [ ] Checklists and statuses are updated (below).
- [ ] Every commit is signed off ([ADR-021](../architecture/technical-decisions.md#adr-021-developer-certificate-of-origin-for-contributions)).

A **milestone** is done when every acceptance criterion in its roadmap entry and in its specifications has been verified and ticked, and its status is updated. A **feature** is never marked complete on the strength of merged code alone.

## Adding a dependency

Dependencies are long-term costs: binary size (the WebAssembly budget in [NFR](../product/non-functional-requirements.md#loading-and-size)), audit surface, and license obligations.

Before adding a crate or package:

1. **Need.** Could a small amount of our own code do this? Is it already available through an existing dependency?
2. **License.** The project is MIT-licensed ([ADR-019](../architecture/technical-decisions.md#adr-019-mit-license-for-the-whole-project)), so dependencies must not impose copyleft on it. Accept only permissive licenses (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode) and MPL-2.0 for unmodified use. No GPL, AGPL or LGPL code in the engine or web app; see [competitive-analysis.md](../product/competitive-analysis.md#licensing-restrictions) for why this also rules out copying from GIMP, Krita and Inkscape. `cargo deny` enforces the list.
3. **Health.** Maintained, used by others, reasonable `unsafe` usage, no unresolved advisories.
4. **Fit.** Compiles to `wasm32-unknown-unknown` if the crate that uses it does; works without threads there ([ADR-005](../architecture/technical-decisions.md#adr-005-engine-in-a-dedicated-worker-single-threaded)). Measure the WebAssembly size delta and state it in the pull request.
5. **Placement.** Add it to the lowest crate that needs it and respect the [crate dependency rules](../architecture/system-overview.md#crate-dependency-rules): `chromavel-core` takes no I/O, GPU or platform dependencies.
6. **Features.** Disable default features and enable only what is used.
7. **Record.** A dependency that embodies an architectural choice (a renderer, a text stack, a codec with patent or licensing implications) needs an ADR. Others need a sentence in the pull request.

Versions are pinned through lock files, which are committed. Updates are made in dedicated pull requests.

## Branches, commits and pull requests

- `main` is always releasable. Work happens on short-lived branches named `<type>/<short-description>`, for example `feat/m2.2-history` or `docs/spec-edt-003`.
- Commit messages follow Conventional Commits: `feat(core): add ReorderChildren op`. Types: `feat`, `fix`, `perf`, `refactor`, `test`, `docs`, `build`, `ci`, `chore`. The scope is a crate, package or `docs`.
- A pull request states the milestone (`M2.2`), the specification (`SPEC-ENG-002`) and the checklist step, and describes how it was verified.
- Squash merge. Keep pull requests under roughly 400 changed lines where the work allows.

Details for outside contributors are in [contribution-guide.md](contribution-guide.md).

## Keeping documentation current

Each fact has one home ([docs/README.md](../README.md)). When work changes a fact, update its home in the same pull request:

| When you… | Update |
| --- | --- |
| Start a milestone | Status in [milestones.md](../roadmap/milestones.md) to `In progress`; specification status to `In progress` |
| Finish a checklist step | The checkbox in the specification's implementation checklist |
| Verify an acceptance criterion | The checkbox in the specification and in the phase file |
| Finish a milestone | Status in milestones.md; specification status to `Implemented`; the "next" pointer in milestones.md |
| Ship or change a feature's scope | The feature's row in [feature-inventory.md](../product/feature-inventory.md) |
| Make or change a technical decision | [technical-decisions.md](../architecture/technical-decisions.md); [open-questions.md](../architecture/open-questions.md) if it resolves one |
| Change behavior a specification describes | The specification and its change log |
| Add or finish a task | [backlog.md](../tasks/backlog.md) |
| Take a shortcut | [technical-debt.md](../tasks/technical-debt.md) |
| Discover a user-visible limitation | [known-limitations.md](../tasks/known-limitations.md) |
| Add a term | [glossary.md](../glossary.md) |
| Change a command | The [Commands](#commands) table here and in `CLAUDE.md` |

Do not copy content between documents; link to its home. Do not create empty or placeholder documents: a planned specification is a row in the specification index until someone writes it.

## Working with AI coding assistants

The root `CLAUDE.md` gives assistants the same rules as this document in condensed form. When delegating a feature to an assistant, name the milestone or specification ID ("implement SPEC-ENG-002 step 3") so that the scope is unambiguous, and review its claims of completion against the acceptance criteria yourself or through CI.
