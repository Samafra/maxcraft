# Phase 1.14.C — Viewport layouts

UI only; no scene or camera engine. Eight provisional arrangements, stable viewport indices, independent per-workspace splitter positions and lock support. Layout v4 stores current and saved viewport geometry; v1–v3 migrate to equal quad views. Existing profile container remains v1. Visual comparison against 3ds Max 2027 and native target validation remain outstanding.

Validation: run cargo check --locked, cargo test --locked and cargo clippy --locked --all-targets -- -D warnings locally. Verify pointer hover, drag, minimum sizes, all arrangements, active view, maximize/restore, lock, profile switching, session save/restore, restart and Spanish labels. No GitHub Actions.
