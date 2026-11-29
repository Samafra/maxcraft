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

## Visual fidelity (mandatory)

- Aim for 100% parity in palette, typography, size, geometry, spacing, layout, menus, dialogs, icons, focus/hover/disabled states, docking and DPI scaling.
- Measure against legally obtained reference captures of the chosen version at matching resolution, DPI, theme and language. Record reference version, sample, expected token, actual value, tolerance and verification status.
- Centralize visual tokens and font configuration in maxcraft-theme. Do not introduce scattered style constants. Do not change approved visual behavior without an explicit request.
- Use properly licensed fonts, original icons and artwork; document substitutions and licensing. Never describe provisional tokens as exact or copy proprietary resources without permission.
- No visual parity claim without side-by-side evidence and acceptance.

## Internationalization

- Route all user-visible strings through maxcraft-i18n, including dialogs, tooltips, errors, viewport labels and accessibility names. Keep action identifiers separate from translated labels; no string-based dispatch on translated text.
- English is the initial reference locale; Spanish is the first added locale. Catalogs are UTF-8; missing translations fall back to English and must be tracked. Extend to further languages without modifying engine code.
- Support runtime language changes and eventually persist the locale. Test overflow, pluralization, numeric formatting, keyboard shortcuts and non-Latin/RTL layouts as applicable.
- Existing canonical English source keys are compatibility keys; migrate to namespaced stable IDs as commands are formalized.

## Modular architecture and validation

- Use a Cargo workspace. Keep platform entry points, UI, theme, and i18n separate.
- Introduce each engine as an independent library with headless tests and documented interfaces: core, scene, geometry, modifiers, viewport, materials, render, animation, simulation, interchange, scripting, platform and automation. No engine depends on UI or translated strings.
- Do not add empty engine APIs or dummy implementations presented as functional. Add engine crates as their implementation begins; phase 1 remains UI-only.
- No GitHub Actions under any circumstances. No workflow files, triggers or remote CI usage. Use local cargo fmt/check/test/clippy and target builds; validate macOS universal and web separately. Never claim unrun checks passed.
