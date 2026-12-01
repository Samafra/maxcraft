# Phase 1.14.D — Viewport Configuration

UI-only implementation, no rendering or camera engine. The [+] Configure Viewports command and Views > Viewport Configuration entries open a transactional dialog. Layout thumbnails reuse original viewport geometry. Per-view settings cover view type, home, grid, axes; cube visibility is workspace-wide. Visual Style and Display Performance edit the existing preview labels only. OK commits, Cancel/Escape/close discard. Geometry lock protects arrangement, not display preferences.

Layout storage v5 adds current and saved viewport preferences, defaults for v1–v4, stable numeric identifiers independent of language. Each workspace profile retains its own settings. Profile switches and session/default restores discard uncommitted drafts. No scene file writes. Existing v1 profile container retained; older application versions cannot read v5 records.

Validation pending: cargo check/test/clippy, native visual verification, layout/lock/transaction/profile/restart tests, exact reference comparison and other platform builds.
