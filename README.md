# Chromavel

Chromavel is an open-source visual design and photo editing platform: a design editor with real, non-destructive photo editing, built on a Rust engine that runs in the browser through WebAssembly and natively on the command line, and later on desktop and server.

## Status

**Every milestone of the first release, v0.1 (the MVP), is done; the release itself is not cut yet.** It waits for its [exit criteria](docs/product/mvp-definition.md#exit-criteria): the MVP journeys on three browser engines (T-0090), the times on the reference document (T-0091), and WebKit in CI (T-0215, CI is paused for now). The first milestone of v0.2, rulers, grid, guides, snapping and the command palette (M3.13), is done; next are multiple artboards and pages (M3.14), then crop, blend modes, filters, presets, adjustment layers and tone tools (M4.3 – M4.8). The live status is in [milestones.md](docs/roadmap/milestones.md).

What works today, in the browser:

- **Designs** stored in the browser with autosave, a home screen of designs, new designs from size presets or from an image, and `.chromavel` files to save and open.
- **The canvas**: zoom and pan by wheel, pinch, keys and touch; rectangles, ellipses, lines, polygons, stars, text and images placed by tools, by drop and by paste.
- **Editing**: selection with marquee, groups and select-behind; move, resize and rotate with handles and nudges; in-canvas text editing with IME support; alignment and distribution; cut, copy and paste between designs and other apps; undo and redo of everything.
- **Panels**: a virtualized layers panel with drag and drop, renaming, locking and hiding; a properties panel generated from the engine's parameter schemas, with expressions and scrubbing in number fields and a color picker.
- **Photo adjustments**: exposure, temperature and tint, contrast, brightness, saturation and hue, non-destructive, on the GPU, with resets and hold to compare.
- **Layout aids**: rulers in five units, a layout grid and a pixel grid, guides dragged from the rulers and saved with the design, and snapping to guides, the grid, artboards and other layers with smart guides.
- **A command palette** on `Ctrl/Cmd`+`K` that finds and runs every command.
- **Export** to PNG and JPEG at any scale, with progress and cancellation.
- Keyboard access, screen-reader announcements and localizable text throughout.

The `chromavel` command-line tool renders, exports, validates and converts project files without a browser, with the same engine.

## Quick start

Prerequisites: [`rustup`](https://rustup.rs/), Node 26.15.0 (pinned in `.node-version`), pnpm 12.29.0 (pinned in `package.json`), and [`just`](https://just.systems/) (`cargo install just --locked`). The Rust toolchain is pinned in `rust-toolchain.toml` and installed by `just setup`. Golden-image tests also need a Vulkan software driver (Lavapipe: `mesa-vulkan-drivers` or `vulkan-swrast`).

```sh
just setup   # toolchains, dependencies, wasm-bindgen, Playwright's browsers
just dev     # builds the engine and starts the editor, rebuilding when Rust sources change
just check   # every check that CI runs; run it before opening a pull request
```

`just dev` prints the address of the editor. The command-line tool:

```sh
cargo run -p chromavel-cli -- export design.chromavel -o design.png --scale 2
cargo run -p chromavel-cli -- validate design.chromavel
cargo run -p chromavel-cli -- --help
```

`just` with no argument lists every recipe; the full table, with what each runs, is in [development-guidelines.md](docs/development/development-guidelines.md#commands).

## How it is built

A **Rust engine** owns the document, the editing logic, the tools, rendering and image processing. In the browser it runs in a dedicated worker and draws to an `OffscreenCanvas` through `wgpu` (WebGPU, or WebGL2 as the baseline). The **React** interface renders the panels and menus around it and talks to the engine only through a typed message protocol, the bridge. The MVP has no server: designs live in browser storage and in files. Details are in [system-overview.md](docs/architecture/system-overview.md).

A few rules hold everywhere, and pull requests are reviewed against them:

- Only the engine changes the document, and only through reversible ops in transactions. The interface renders view models and sends commands.
- Every piece of editing logic exists once, in Rust; every image adjustment exists once, as a GPU shader used for both the screen and export.
- Tools, adjustments, exporters and commands are added by registering them, not by editing a central `match`.
- Untrusted input (files, images, fonts, messages) returns errors and never panics. Old files always open.
- Every control is accessible and every visible string is in the message catalog.

| Path | Contents |
| --- | --- |
| `crates/chromavel-core` | Document model, ops, transactions, history, geometry, hit testing, the `document.json` encoding; no I/O, GPU or platform access |
| `crates/chromavel-text` | Font registry, bundled fonts, text layout and the typesetter |
| `crates/chromavel-imaging` | Image probing, decoding and the PNG and JPEG encoders |
| `crates/chromavel-io` | The `.chromavel` container, migrations and the clipboard envelope |
| `crates/chromavel-render` | The `wgpu` compositor, content producers, the vector rasterizer adapter and the adjustment passes |
| `crates/chromavel-engine` | The session: commands, tools, selection, viewport, view models, registries, export, the bridge protocol |
| `crates/chromavel-wasm` | WebAssembly bindings for the browser |
| `crates/chromavel-cli` | The `chromavel` tool and the golden-image harness |
| `packages/engine-client` | The engine's worker, generated bridge types, view-model stores, the job worker and the project store |
| `packages/ui` | Design tokens and base components on React Aria Components |
| `apps/web` | The editor: screens, canvas host, panels, menus, shortcuts; Playwright tests in `apps/web/e2e/` |
| `tests/` | Golden references, scene scripts and file-format fixtures |
| `tools/` | Repository checks: links, crate dependency rules, licenses, sign-off, size budgets |
| `docs/` | Product, architecture, roadmap, specifications, tasks |

## Contributing

Contributions are welcome. The short version of the [contribution guide](docs/development/contribution-guide.md):

1. **Find work.** Open tasks are in the [backlog](docs/tasks/backlog.md), and the next milestones in [milestones.md](docs/roadmap/milestones.md). Say in an issue what you are taking before you start anything larger than a small fix.
2. **Read the specification first.** Every feature has one in [docs/specifications/](docs/specifications/README.md). If it has none, or it is still `Draft`, the specification is the first contribution, from the [template](docs/specifications/_templates/feature-specification-template.md).
3. **Change the architecture only through a decision record** in [technical-decisions.md](docs/architecture/technical-decisions.md), in the same pull request as the code.
4. **Test what you build.** Each testing scenario of a specification (`T-1`, `T-2`…) maps to a test. Follow the [coding standards](docs/development/coding-standards.md) and the [testing strategy](docs/development/testing-strategy.md); run `just check`, and `just test-golden` or `just test-e2e` when you touch rendering or the editor.
5. **Record gaps.** Shortcuts go in [technical-debt.md](docs/tasks/technical-debt.md), user-visible gaps in [known-limitations.md](docs/tasks/known-limitations.md).
6. **Open a small pull request** from a `<type>/<short-description>` branch, with [Conventional Commits](https://www.conventionalcommits.org/) and every commit signed off (`git commit -s`, the [Developer Certificate of Origin](https://developercertificate.org/)).

Other useful contributions: bug reports with steps and the browser and GPU used, reviews of specifications and pull requests, and evidence for an [open question](docs/architecture/open-questions.md). Security problems are reported privately, as [SECURITY.md](SECURITY.md) describes. Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Documentation

| You want to… | Read |
| --- | --- |
| Understand the product | [vision.md](docs/product/vision.md), [mvp-definition.md](docs/product/mvp-definition.md) |
| See every planned feature | [feature-inventory.md](docs/product/feature-inventory.md) |
| Understand the architecture | [system-overview.md](docs/architecture/system-overview.md), [technical-decisions.md](docs/architecture/technical-decisions.md) |
| See the plan and its status | [roadmap overview](docs/roadmap/overview.md), [milestones.md](docs/roadmap/milestones.md) |
| Look up a term | [glossary.md](docs/glossary.md) |
| Work on this repository with Claude Code | [CLAUDE.md](CLAUDE.md) |

The complete map of the documentation is [docs/README.md](docs/README.md).

## License

[MIT](LICENSE). The decision is recorded as [ADR-019](docs/architecture/technical-decisions.md#adr-019-mit-license-for-the-whole-project).

This software is based in part on the work of the Independent JPEG Group: the JPEG export uses the `jpeg-encoder` crate, whose forward DCT derives from it.
