# Contribution Guide

How to contribute to Chromavel. This is the detailed guide; the root [`CONTRIBUTING.md`](../../CONTRIBUTING.md) is a short pointer to it.

## Current state of the project

Every milestone of the first release, v0.1, is done: the browser editor with stored designs and files, shapes, text, images, the layers and properties panels, clipboard, the six photo adjustments and PNG and JPEG export, and the `chromavel` command-line tool ([milestones.md](../roadmap/milestones.md)). The release waits for its [exit criteria](../product/mvp-definition.md#exit-criteria), and work continues with the milestones of v0.2. The most useful contributions right now are:

- Tasks in the [backlog](../tasks/backlog.md), and the specifications of the next milestones: the planned ones are listed in the [specification index](../specifications/README.md).
- Bug reports from using the editor, with the browser and GPU, and a file when one reproduces it.
- Evidence or experience that helps resolve an [open question](../architecture/open-questions.md), and reviews of decisions marked `Proposed` in [technical-decisions.md](../architecture/technical-decisions.md).
- Reviews of pull requests and of specifications in `Draft` status.

The project is licensed under MIT ([ADR-019](../architecture/technical-decisions.md#adr-019-mit-license-for-the-whole-project)), and contributions are accepted under the same license with a Developer Certificate of Origin sign-off ([ADR-021](../architecture/technical-decisions.md#adr-021-developer-certificate-of-origin-for-contributions)): add a `Signed-off-by:` line to each commit with `git commit -s`. By signing off you certify the [Developer Certificate of Origin 1.1](https://developercertificate.org/): that you wrote the change or otherwise have the right to submit it under the project license. There is no contributor license agreement and you keep your copyright.

The CI gates ([M1.2](../roadmap/phase-01-foundation.md#m12--continuous-integration-and-quality-gates)) run on every pull request, including a check that every commit is signed off; while CI is paused (until T-0215), run `just check` locally and say so in the pull request. Code contributions are welcome for tasks whose specification is approved.

## Ways to contribute

| Contribution | Where to start |
| --- | --- |
| Report a bug | An issue with steps, expected and actual behavior, browser and GPU, and a file if one reproduces it |
| Propose a feature | Check [feature-inventory.md](../product/feature-inventory.md) first; if it is there, comment on its milestone; if not, open an issue describing the user need |
| Improve documentation | A pull request; follow the conventions in [docs/README.md](../README.md) |
| Implement something | Pick a task from [backlog.md](../tasks/backlog.md) or the next milestone in [milestones.md](../roadmap/milestones.md); say so in an issue before starting |
| Write a specification | Use the [template](../specifications/_templates/feature-specification-template.md); see the [rules](../specifications/README.md) |
| Review | Pull requests and draft specifications benefit from review by anyone who reads carefully |
| Report a security problem | Privately, as [`SECURITY.md`](../../SECURITY.md) describes; never in a public issue. See [security.md](../architecture/security.md#vulnerability-handling) |

## Before writing code

1. **Read** the root `CLAUDE.md` or `README.md`, then [system-overview.md](../architecture/system-overview.md), then the architecture document for the area you will touch.
2. **Find the specification** for the feature. If there is none, or it is still `Draft`, the first contribution is the specification, not the code. This is how the project avoids rework.
3. **Agree on scope** in an issue for anything larger than a small fix. Mention the milestone and specification IDs.
4. **Set up** with the [commands](development-guidelines.md#commands).

Changes to architecture (crate boundaries, document model, file format, bridge protocol, technology choices) need a decision record first: see [Changing the architecture](development-guidelines.md#changing-the-architecture).

## Making a change

1. Branch from `main`: `<type>/<short-description>`.
2. Follow [coding-standards.md](coding-standards.md) and [testing-strategy.md](testing-strategy.md).
3. Keep the change focused: one checklist step, one fix, or one document. Unrelated cleanups go in separate pull requests.
4. Run `just check` before pushing.
5. Update the documents your change affects ([Keeping documentation current](development-guidelines.md#keeping-documentation-current)).
6. Write commits in Conventional Commits form.

## Pull requests

A pull request description contains:

- **What and why**, in a few sentences.
- **References:** milestone (`M3.3`), specification (`SPEC-EDT-002`), checklist step, issue.
- **How it was verified:** tests added, commands run, and for visual changes a screenshot or the golden diffs.
- **Performance:** benchmark numbers when the change is on a hot path, and the WebAssembly size delta when dependencies change.
- **The definition-of-done checklist** from [development-guidelines.md](development-guidelines.md#definition-of-done).

What to expect:

- CI must be green ([gates](testing-strategy.md#ci-gates)).
- At least one maintainer review. Changes to `chromavel-core`, the file format, the bridge protocol or security-relevant code need a review from a maintainer responsible for that area.
- Review comments are about correctness, the specification, tests, boundaries, accessibility and simplicity. Formatting is the tools' job.
- Squash merge by a maintainer.

## Rules that surprise newcomers

- **The UI does not edit the document.** If your change makes a React component compute or store document state, it will be asked to move into the engine.
- **No second implementation.** Do not reimplement a piece of engine logic in TypeScript "just for the preview", or a filter on the CPU "just for export" ([ADR-001](../architecture/technical-decisions.md#adr-001-rust-engine-as-the-single-implementation-of-editing-logic), [ADR-014](../architecture/technical-decisions.md#adr-014-one-gpu-implementation-of-image-adjustments)).
- **Rendering changes need golden tests**, and changed reference images need an explanation.
- **Strings are localized and controls are accessible from the first commit**, not in a later pass.
- **File-format changes are a big deal:** version decision, migration, fixtures ([release-strategy.md](release-strategy.md#file-format-compatibility)).

## Licensing and provenance of contributions

- Contribute only work you have the right to contribute.
- **Do not copy code from GPL, AGPL or LGPL projects** (including GIMP, Krita and Inkscape) or from proprietary products, and do not translate their code line by line into Rust. Learning from published algorithms, papers and format specifications is fine; cite them in a comment. Background: [competitive-analysis.md](../product/competitive-analysis.md#licensing-restrictions).
- Do not reverse-engineer proprietary applications' code or network protocols. File formats are implemented from public documentation and from files we create ourselves.
- New dependencies follow [Adding a dependency](development-guidelines.md#adding-a-dependency).
- Assets added to the repository (fonts, images, icons, templates) need a license that permits redistribution, recorded next to the asset. Do not add assets taken from other products or stock libraries.
- **AI-assisted contributions** are welcome under the same rules: you are responsible for the change, you have read and understood all of it, it follows the specification, and it contains no copied third-party code. Say in the pull request that an assistant was used.

## Conduct

Everyone taking part follows the [Code of Conduct](../../CODE_OF_CONDUCT.md) (Contributor Covenant 3.0), which also says how to report a problem. In practice: be respectful, assume good intent, criticize ideas and code rather than people, and keep discussion on the technical merits.

## Maintainers' recommendations for repository settings

Applied on 2026-12-15 with M1.2:

- Protect `main`: require pull requests and passing checks; disallow force pushes. While the project has one maintainer no approving review is required, because GitHub does not let authors approve their own pull requests; require one approving review once there is a second maintainer. The required checks are the jobs of `.github/workflows/ci.yml`: `Rust`, `TypeScript`, `Docs and crate rules`, `Dependency policy`, `DCO sign-off` and, since 2026-12-15 (M1.3), `WebAssembly` and `Browser tests`, and since 2026-12-15 (M1.6), `Golden images`.
- Require linear history (squash merge). Only squash merge is enabled; the squash commit takes the pull request title and description. Head branches are deleted automatically after merge (enabled 2026-12-15).
- Enable private vulnerability reporting (enabled 2026-12-15; [`SECURITY.md`](../../SECURITY.md) relies on it) and dependency alerts (enabled 2026-12-15).
- Workflows run with least-privilege tokens (`contents: read`) and actions pinned to full commit SHAs; workflows from forks do not receive secrets.
- [`.github/CODEOWNERS`](../../.github/CODEOWNERS) maps `crates/chromavel-core`, the file-format code, the bridge, `docs/architecture` and the CI and dependency policy to their reviewers.

## Getting help

Open a discussion or an issue. Questions that reveal a gap in the documentation are valuable: the fix is usually a documentation change, and a pull request for it is welcome.
