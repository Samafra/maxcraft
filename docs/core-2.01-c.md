# Phase 2.01.C — typed commands and transactional history

2.01.B acceptance: the user confirmed 20/20 checks. Total previous checklist confirmations: 1,683 (including 1,647 manual UI checks). Exact reference certification and unavailable physical-platform checks remain deferred. No UI, external dependency, workspace manifest, Cargo.lock or workspace storage changes in this increment.

## Contract

- CommandKey is a validated static namespaced key; no translated labels. Each segment starts with a lowercase ASCII letter and continues with lowercase letters, digits or underscores. At least two segments. Command definitions own key uniqueness. Existing UI registry remains separate until integration.
- Command<S> defines key and apply on a mutable candidate state, with associated domain error type. It supports mixed command types in a group when they use the same state and error type. Validation can depend on previous commands in the same group.
- History<S> owns the current state and exposes read-only access. Execute clones the state, applies all commands to that candidate, then commits only on success. A returned error preserves state, undo and redo. Empty groups rejected. Error preserves the failing key, zero-based position and original typed source. Two stable history error codes are separate from the nine CoreError codes.
- Undo/redo transfer previously stored snapshots between stacks; they do not re-execute commands. A successful edit after Undo clears the redo branch. Grouped commands form one undo entry. Successful no-ops are recorded; domains should avoid submitting unwanted no-ops.
- Capacity limits the total number of retained snapshots across both stacks, not their size in bytes. Zero capacity permits edits without retaining history. When shrinking, drop oldest undo entries first, then furthest redo entries. A new successful edit evicts oldest undo if full. Clear preserves the live state; replace_state discards both stacks and returns the previous state.
- S::clone must be logically independent for all mutable data (deep copies or correct copy-on-write). Shared mutable aliases, panics, allocation failure, external effects and file/network I/O are not transactionally recovered. A command must only edit the candidate, with no external effects. Monotonic IDs must be reserved outside rollbackable state and never reused after Undo or rejected edits. Scene ownership, ID high-water persistence and document validation are domain responsibilities.
- Snapshot implementation favors correctness and exact restoration (including floating-point values) over memory efficiency. Large scenes may require copy-on-write or delta-based history after profiling. No byte budget, on-disk undo journal, nested live transaction, concurrency or UI integration yet.

## Validation

Public API integration tests use simple typed states, checked vectors and commands (not a scene engine). They cover keys, typed errors, transaction commit/rollback, mixed command groups, undo/redo sequence, redo invalidation only on success, empty/no-op behavior, capacities and resizing, state replacement and non-reexecution. Core remains dependency-free and headless.

Run core and workspace checks, tests and Clippy with --locked. Formatting diagnostics are read-only and separate; no GitHub Actions. Cargo/rustc unavailable in the authoring environment; no local test result is claimed.

## Next

After user acceptance, the initial core foundation A/B/C is complete for starting 2.02.A maxcraft-scene. Further engine requirements may extend core. Real scene, geometry and rendering, and wiring Undo/Redo to actual domain operations, remain pending.

## Acceptance

The user confirmed 18/18 checks for 2.01.C, including all 58 core tests, workspace checks, Clippy and UI regression checks. Initial core plan A/B/C accepted; 1,701 cumulative checklist confirmations (1,647 phase 1 and 54 phase 2). Specific WebAssembly, visual certification and unavailable physical-platform checks remain pending. See [2.02.A](scene-2.02-a.md).
