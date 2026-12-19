# Chromavel

Chromavel is an open-source visual design and photo editing platform: a Canva-style editor with real, non-destructive photo editing, built on a Rust engine that runs in the browser through WebAssembly and natively on desktop and server.

## Status

**Early implementation.** The architecture, roadmap and specifications are written, and the repository scaffold and CI ([M1.1](docs/roadmap/phase-01-foundation.md#m11--repository-and-workspace-scaffold), [M1.2](docs/roadmap/phase-01-foundation.md#m12--continuous-integration-and-quality-gates)) are in place; no feature code exists yet. To build and test: `just setup`, then `just check` ([prerequisites](docs/development/development-guidelines.md#commands)).

## Where to start

| You want to… | Read |
| --- | --- |
| Understand the product | [docs/product/vision.md](docs/product/vision.md) |
| See what the first release contains | [docs/product/mvp-definition.md](docs/product/mvp-definition.md) |
| Understand the architecture | [docs/architecture/system-overview.md](docs/architecture/system-overview.md) |
| See the plan and its status | [docs/roadmap/overview.md](docs/roadmap/overview.md), [docs/roadmap/milestones.md](docs/roadmap/milestones.md) |
| Find the next task | [docs/tasks/backlog.md](docs/tasks/backlog.md) |
| Contribute | [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) |
| Work on this repository with Claude Code | [CLAUDE.md](CLAUDE.md) |

The complete index is [docs/README.md](docs/README.md).

## License

[MIT](LICENSE). The decision is recorded as [ADR-019](docs/architecture/technical-decisions.md#adr-019-mit-license-for-the-whole-project).

This software is based in part on the work of the Independent JPEG Group: the JPEG export uses the `jpeg-encoder` crate, whose forward DCT derives from it.
