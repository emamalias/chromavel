# Implementation Task Template

A task is **one unit of implementation work**: small enough to finish and verify in a single focused session, and safe to merge on its own. Tasks are listed in the [backlog](../../tasks/backlog.md). Small tasks are written inline there using the short form; larger or riskier ones get the full form below, either inside the backlog entry or as a GitHub issue that the backlog links to.

A task is too big if it has more than about seven steps, touches more than two crates or packages in non-trivial ways, or cannot be described by a single verifiable outcome. Split it.

---

## Short form

Use for straightforward tasks. One line in the backlog table plus, if needed, a few bullets.

```markdown
| T-0000 | Short imperative title | M0.0 | SPEC-XXX-000 §13 step 3 | S | — | Not started |
```

## Full form

```markdown
### T-0000 — Short imperative title

| | |
| --- | --- |
| **Milestone** | M0.0 |
| **Specification** | SPEC-XXX-000, sections and requirement IDs covered |
| **Size** | S (under half a day) / M (about a day) / L (two to three days; consider splitting) |
| **Depends on** | T-0000, or "—" |
| **Status** | Not started / In progress / In review / Done / Blocked |

**Goal**
One or two sentences: the observable outcome when this task is done.

**Context to read first**
- Architecture: links to the specific sections.
- Specification: link and section numbers.
- Existing code: files or modules to study before changing anything.

**In scope**
- Bullet list of what this task changes.

**Out of scope**
- What is deliberately left for other tasks (name them).

**Steps**
1. Write or update tests that express the expected behavior.
2. …
3. …

**Files expected to change**
- `crates/…`
- `apps/web/src/…`

**Verification**
- [ ] Commands run and passing: list the exact commands.
- [ ] New tests: name them and what they prove.
- [ ] Manual check, if any: exact steps and expected result.
- [ ] Performance check, if the specification sets a budget.

**Done when**
- [ ] The acceptance criteria this task covers (list their text or IDs) are verified.
- [ ] No unrelated changes are included.
- [ ] Documentation updated: specification checklist item ticked; backlog status; milestone status if this completes it; limitations or debt registers if affected.

**Notes and risks**
Anything the implementer should watch for; questions to raise instead of guessing.
```

## Rules for tasks

1. **One outcome.** A task changes one behavior or adds one capability.
2. **Tests first or alongside.** A task is not done without tests at the level the specification names.
3. **Leaves the build green.** Every task ends with all checks passing.
4. **No silent scope growth.** If the work uncovers something larger, stop, record a new task, and finish the original scope.
5. **No architectural decisions inside a task.** If one is needed, pause and write the ADR first ([technical-decisions.md](../../architecture/technical-decisions.md)).
6. **Traceable.** Every task names its milestone and specification section; every commit names its task.

## Example

```markdown
### T-0031 — Implement `MoveNode` op with inverse

| | |
| --- | --- |
| **Milestone** | M2.2 |
| **Specification** | SPEC-ENG-002 §6, FR-3, FR-4 |
| **Size** | M |
| **Depends on** | T-0030 |
| **Status** | Not started |

**Goal**
`Document::apply(Op::MoveNode)` reparents or reorders a node, rejects invalid moves, and
returns an inverse op that restores the previous parent and index.

**Context to read first**
- rust-engine-architecture.md, "Commands, transactions, ops"
- SPEC-ENG-002 §6 "Data structures" and §9 "Edge cases"
- `crates/chromavel-core/src/op.rs` (existing `InsertNode`, `RemoveNode`)

**In scope**
- `MoveNode` apply and inverse; validation (cycle, missing node, index out of range).
- Change record of kind `Moved`.

**Out of scope**
- Command resolvers that use it (T-0044 reorder, T-0045 group).

**Steps**
1. Add property test: random valid moves, apply then inverse restores the document.
2. Add unit tests for each rejection case.
3. Implement validation, then mutation, then inverse construction.
4. Emit the change record; extend change tests.

**Files expected to change**
- `crates/chromavel-core/src/op.rs`
- `crates/chromavel-core/tests/op_properties.rs`

**Verification**
- [ ] `cargo test -p chromavel-core` passes.
- [ ] Property test `move_then_inverse_is_identity` runs 10,000 cases.

**Done when**
- [ ] Moving a node into its own descendant fails with `op.would_create_cycle` and no change.
- [ ] SPEC-ENG-002 §13 step 4 is ticked; backlog updated.
```
