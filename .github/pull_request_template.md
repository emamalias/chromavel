<!--
Thank you for contributing. Guide: https://github.com/emamalias/chromavel/blob/main/docs/development/contribution-guide.md
Sign off every commit with `git commit -s` (Developer Certificate of Origin, ADR-021); CI checks it.
-->

## What and why

<!-- A few sentences. -->

## References

- Milestone: <!-- e.g. M2.2 -->
- Specification and checklist step: <!-- e.g. SPEC-ENG-002, step 3 -->
- Task or issue: <!-- e.g. T-0042, #12 -->

## How it was verified

<!-- Tests added, commands run (`just check`), and for visual changes a screenshot or the golden diffs. -->

## Performance and size

<!-- Benchmark numbers for hot-path changes; WebAssembly size delta when dependencies change. Delete if not applicable. -->

## AI assistance

<!-- Say whether an assistant was used. You are responsible for every line either way. -->

## Definition of done

From [development-guidelines.md](https://github.com/emamalias/chromavel/blob/main/docs/development/development-guidelines.md#definition-of-done). Tick what holds; strike through what does not apply.

- [ ] It implements a named checklist step, task or fix, and nothing unrelated.
- [ ] The specification was read, and behavior matches it; or the specification was corrected in this change with a change-log entry.
- [ ] Tests cover the new behavior at the levels the specification names; they fail without the change.
- [ ] `just check` passes locally; CI is green.
- [ ] Rendering changes include golden tests; intentional golden changes are explained and the image diffs were reviewed.
- [ ] Performance-sensitive changes include a benchmark result compared with the budget in performance-guidelines.md.
- [ ] Public Rust items are documented; user-visible strings are in message catalogs; new UI is keyboard-operable and labeled.
- [ ] New ops target by ID, are deterministic, serializable and fine-grained ([SPEC-COL-001](https://github.com/emamalias/chromavel/blob/main/docs/specifications/collaboration/collaboration-readiness.md)).
- [ ] File-format changes include a version decision, a migration and fixtures.
- [ ] New dependencies follow [Adding a dependency](https://github.com/emamalias/chromavel/blob/main/docs/development/development-guidelines.md#adding-a-dependency).
- [ ] Shortcuts taken are recorded in technical-debt.md; user-visible gaps in known-limitations.md.
- [ ] Checklists and statuses are updated.
- [ ] Every commit is signed off (`Signed-off-by:`).
