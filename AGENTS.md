# MaxCraft development rules

- Work exclusively on develop. Do not push to main or force-push.
- Inspect the current tree and preserve existing changes before editing.
- Target macOS Intel/Apple Silicon (universal package), Windows, Linux, and wasm32.
- Preserve macOS Monterey compatibility as a goal; verify on physical hardware.
- Use Rust and original implementation/assets. Do not copy proprietary binaries, source, artwork, or branding.
- Reference: 3ds Max 2027 default English workspace (provisional, user has not specified a release).
- Phase 1 is UI only. Do not claim that a placeholder implements its underlying operation.
- Track each UI and functional item separately; do not claim full parity until verified against the reference.
- Keep scene/model logic independent of UI and platform services when implementing it.
- Do not add or run GitHub Actions. Validate locally: formatting, compilation, tests, clippy, target builds, visual review. Report unrun checks explicitly.
- No destructive Git commands. Changes should be additive, reviewable, and committed atomically.
