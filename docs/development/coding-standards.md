# Coding Standards

Conventions for Rust, TypeScript, shaders and CSS. Tools enforce what they can (`rustfmt`, Clippy, ESLint, Prettier, the TypeScript compiler); this document covers what they cannot. Workflow is in [development-guidelines.md](development-guidelines.md).

## All languages

- **Clarity over cleverness.** Code is read far more often than it is written; optimize for the reader who does not have your context.
- **Comments explain why**, not what. A comment that restates the code is removed. Link to the specification section or ADR when the reason lives there.
- **No dead code, no commented-out code, no speculative abstraction.** Add a trait or a generic parameter when there is a second implementation, not before, except for the extension points the architecture names.
- **Names:** full words; domain terms exactly as in the [glossary](../glossary.md) (a "node" is never a "layer object" in one file and an "element" in another).
- **No magic numbers:** tolerances, sizes and limits are named constants with their unit in the name or the type (`HANDLE_SIZE_CSS_PX`).
- **TODO comments** carry a debt or task ID: `// TODO(TD-05): replace linear scan with spatial index`. A bare `TODO` fails lint.
- **Identifiers in English; user-visible text never in code** ([NFR-94](../product/non-functional-requirements.md#maintainability)).

## Rust

### Toolchain and lints

- Stable Rust pinned in `rust-toolchain.toml`; edition 2024.
- `cargo fmt` with the repository `rustfmt.toml`; no manual formatting exceptions.
- `cargo clippy --all-targets -- -D warnings` with workspace lints: `clippy::all`, selected `clippy::pedantic` lints, plus `unwrap_used`, `expect_used`, `panic`, `todo`, `dbg_macro`, `print_stdout` denied in library crates (allowed in tests and in the CLI's output layer).
- `#![forbid(unsafe_code)]` in `chromavel-core` and `chromavel-engine`. Elsewhere `unsafe` needs a `// SAFETY:` comment explaining the invariant and a reviewer who checks it.
- `#![warn(missing_docs)]` on crates with a public API ([NFR-93](../product/non-functional-requirements.md#maintainability)).

### Crate boundaries

The dependency direction in [system-overview.md](../architecture/system-overview.md#crate-dependency-rules) is checked in CI. In practice:

| Crate | May not |
| --- | --- |
| `chromavel-core` | Do I/O, read clocks or randomness directly, depend on `wgpu`, `web-sys`, `tokio`, or any platform crate |
| `chromavel-render` | Mutate the document; know about tools or commands |
| `chromavel-engine` | Call browser or OS APIs except through the `Host` trait |
| `chromavel-wasm` | Contain logic beyond marshalling between the bridge and the engine |
| `chromavel-server` | Reimplement any document logic; it links the engine |

### Errors

- Library crates return `Result<T, E>` with error enums defined with `thiserror`. No `anyhow` in libraries; it is acceptable in `chromavel-cli` and in server `main`.
- Errors that can reach the user carry a **stable code** (`export.too_large`) and structured parameters, never a pre-formatted English sentence. Codes are listed in the specification that introduces them.
- **No panics on untrusted input.** File parsers, bridge message decoding and anything fed by the network return errors. Indexing with `[]` on data derived from input is replaced by `get`.
- A panic means a bug. `debug_assert!` documents internal invariants; `unreachable!` needs a comment saying why.
- At the WebAssembly boundary a panic hook reports the failure to the UI, which offers recovery ([engine bridge specification](../specifications/engine/engine-bridge.md)).

### Document model and ops

- Document state is changed only by applying an `Op` inside a `Transaction`. No `&mut Document` escapes `chromavel-core`'s apply function to tools, commands or the renderer.
- Every op has an exact inverse, is deterministic, is serializable, targets by ID, and is fine-grained ([SPEC-ENG-002](../specifications/engine/operations-and-history.md), [SPEC-COL-001](../specifications/collaboration/collaboration-readiness.md)). **Review checklist item:** "New ops target by ID, are deterministic, serializable and fine-grained."
- Commands validate, then resolve to ops. A command that fails validation changes nothing.
- No iteration over `HashMap` or `HashSet` where order can affect output; use `BTreeMap`, `IndexMap` or sort first.
- Geometry in document space uses `f64`; conversion to `f32` happens at the GPU boundary.

### Types and APIs

- Newtypes for identifiers and units (`NodeId`, `AssetHash`, `Degrees`); no bare `u128` or `f64` in public signatures where a unit applies.
- Prefer enums over booleans for parameters with meaning (`SelectMode::Toggle`, not `true`).
- Make invalid states unrepresentable where it is cheap; otherwise validate in constructors and keep fields private.
- Derive `Debug` on all types; `Clone`, `PartialEq` where meaningful; `serde` traits only on types that cross a boundary or are persisted.
- Types persisted in the file format or sent over the bridge are changed only with the compatibility rules in [release-strategy.md](release-strategy.md#file-format-compatibility) in mind; use `#[serde(default)]` for additive fields and never rename without a migration.
- Public functions document panics (ideally none), errors and units.

### Performance-sensitive code

- No allocation per node per frame in the render path; reuse buffers held by the renderer.
- No `clone` of large structures to satisfy the borrow checker without a comment on why it is acceptable.
- No `async` in `chromavel-core` or in the engine's synchronous command path. Long work is a task advanced in slices or a job in a worker ([rust-engine-architecture.md](../architecture/rust-engine-architecture.md)).
- See [performance-guidelines.md](performance-guidelines.md) for budgets.

### Tests

- Unit tests live next to the code in `#[cfg(test)] mod tests`; integration tests in `tests/`; shared builders in a `test-support` module or crate, never duplicated.
- Test names state behavior: `resize_from_corner_keeps_opposite_corner_fixed`.
- Tests construct documents through builders and commands, not by poking fields.

## TypeScript and React

### Language

- `strict` mode with `noUncheckedIndexedAccess` and `exactOptionalPropertyTypes`. No `any`; `unknown` plus narrowing at boundaries. No non-null `!` without a comment.
- ESLint (typescript-eslint strict, react-hooks, jsx-a11y) and Prettier. Import order is enforced.
- Named exports only; no default exports except where a tool requires them.
- Types that mirror the engine are **generated** ([ADR-006](../architecture/technical-decisions.md#adr-006-typed-message-bridge-between-ui-and-engine)); never hand-written or edited.

### Architecture rules

The structure in [frontend-architecture.md](../architecture/frontend-architecture.md) is binding:

- **The UI never holds document state.** It renders view models pushed by the engine and sends commands. No component computes geometry, hit tests, or derives document facts the engine can provide.
- All engine access goes through `packages/engine-client`. Components do not post messages to the worker directly.
- Zustand stores hold UI state only (panel layout, dialogs, preferences) and mirrors of view models. One store per concern; selectors are narrow so that components re-render only for what they use.
- Server state (from Phase 6) goes through TanStack Query; it is not copied into Zustand.
- Feature folders (`features/layers`, `features/export`) own their components, hooks and styles; they depend on `packages/ui` and `engine-client`, not on each other.
- No pointer handling for canvas interaction in React: pointer and key events on the canvas are forwarded to the engine ([ADR-017](../architecture/technical-decisions.md#adr-017-tools-and-interaction-logic-live-in-the-engine)).

### Components

- Function components and hooks. Components are small; logic that is not rendering moves to hooks or plain functions with tests.
- Interactive controls are built on React Aria Components so that keyboard and screen-reader behavior is correct by construction ([ADR-011](../architecture/technical-decisions.md#adr-011-frontend-stack)). A hand-rolled `div` with `onClick` is not accepted.
- Every control has an accessible name; icon-only buttons have labels and tooltips; focus is visible; nothing depends on color alone.
- High-frequency values (pointer position, zoom during a gesture) do not pass through React state; they are written to the DOM or canvas directly by a subscription.
- `useEffect` is for synchronizing with external systems, not for deriving state.
- All user-visible strings come from the message catalog through the i18n helper, including `aria-label` text.

### Styling

- CSS Modules; class names in `camelCase`; no global selectors outside the reset and token files.
- Colors, spacing, radii, type sizes and durations come from design tokens (CSS custom properties). No raw hex values or pixel spacing in component styles.
- Light and dark themes are token sets; components do not branch on theme.
- Respect `prefers-reduced-motion` and `forced-colors`.
- Logical properties (`margin-inline-start`) so that right-to-left layouts work later.

## Shaders (WGSL)

- One file per pass or function group, under the crate that owns it; shared functions (color conversion, blend modes) in common modules included at build time.
- Must run on the WebGL2 baseline: fragment and vertex stages only, no compute, no features outside the [backend baseline](../architecture/rendering-engine.md#backend-baseline) unless behind a capability check with a baseline path.
- Color-space handling is explicit: each function states in a comment whether inputs are linear or encoded, premultiplied or straight ([ADR-009](../architecture/technical-decisions.md#adr-009-color-pipeline)).
- Guard divisions and `pow` of non-positive values; no NaN may reach a render target.
- Every shader is validated by `naga` in CI and covered by at least one golden test.

## SQL and server code (from Phase 6)

- SQLx with compile-time checked queries; migrations are forward-only files, never edited after merge.
- Every query on tenant data filters by workspace in the query itself, not in application code afterwards ([security.md](../architecture/security.md#authorization)).
- Handlers are thin: parse, authorize, call a service, map the result. No business logic in handlers.
- Endpoints follow [api-design.md](../architecture/api-design.md) and are described through `utoipa` so that the OpenAPI document is generated.

## Logging and diagnostics

- Rust uses `tracing` with structured fields. No `println!` in libraries.
- Never log document content, asset bytes, credentials or personal data. Log IDs and sizes.
- The browser build logs to the console only at `warn` and above by default; verbose engine tracing is enabled by a development flag.

## Review

Reviewers check, in this order: does it match the specification; is the document only changed through ops; are tests meaningful; are boundaries respected; is it accessible and localized; is it as simple as it can be. Style that tools accept is not debated in review.
