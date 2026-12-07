# Phase 2.05.F.8.A — Multi-selection world Move engine

F.7.B.2 accepted 157/157 at 1df4af58c525; block F has 1258 accepted manual checks before F.8. Split F.8 into a conservative independent scene engine foundation and subsequent viewport integration.

The selected geometry forest uses deterministic ascending IDs and removes selected descendants of selected ancestors, including through unselected intermediary nodes. Every selected member must be eligible geometry; no partial success. Each independent root receives the same finite world translation converted through its effective parent inverse, including compensated child-link frames. Local rotations, scales, geometry offsets, child offsets, hierarchy, selection and selection lock are unchanged. Detached candidate validation includes inherited descendant geometry and child frames. No scene allocations or history changes during preview. One successful effective commit creates one existing Move history entry; empty/zero moves do not clear redo. Singular effective parents reject the entire operation. Caller must reject stale detached candidates; future viewport integration must enforce the existing scene revision contract.

Five integration tests cover different parent frames and pivot offsets, locked membership, selected ancestor/descendant through unselected links and reverse creation order, singular-parent atomic failure, empty/zero no-op and redo, and metadata rejection. Run:
`cargo test -p maxcraft-scene --locked --test selection_move`
and full workspace check/test/Clippy. No author-side Cargo execution claimed. No new dependencies, lockfile changes, Actions, or main changes.

No new UI behavior in A. Multi-selection gizmos, reference/center resolution, direct dragging, Rotate/Scale/Squash, preview presentation and manual gesture certification remain pending. Existing single-selection behavior is untouched. Next: F.8.B viewport Move integration after A validation.
