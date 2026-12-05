# Phase 2.01.A — core foundation

The user accepted deferral of matched 3ds Max visual certification and unavailable physical-platform checks on 2026-12-05. They reported 1,647/1,647 manual UI checks. The final AL automatic validation was not explicitly reported; the UI is an approved integration prototype, not a fully certified clone.

## Scope

New library maxcraft-core is a workspace member, with no dependencies (including UI, egui, theme, localization, platform and filesystem). No engine is yet connected to the existing interface. The dependency-free local package is added to Cargo.lock without changing external resolutions; verify with --locked. No new external dependency or GitHub Actions.

### Identities

- SceneId, NodeId, LayerId, MeshId, MaterialId are distinct Id<Tag> types.
- Nonzero u64, stable raw representation; zero rejected. Numeric values are scoped to a document or owning registry, not global UUIDs. An ID is not proof of entity existence.
- IdAllocator<Tag> starts at 1, increments monotonically and never wraps or recycles during its lifetime. Reserve through imported IDs to advance the high-water mark; no rewind. The owner must enforce uniqueness and persist the high-water mark for document-lifetime non-reuse across restarts. No scene storage in A.
- No Clone/Copy on allocators. Separate allocators are independent and must not allocate in the same scope without coordination. A compile-fail doctest rejects mixing NodeId and LayerId.

### Numeric contract

Vec2/Vec3 store finite f64 components privately; constructors and array conversion validate inputs. Addition, subtraction, scalar multiplication/division, dot products, lengths, distances, normalization, 2D determinant and 3D right-handed cross product are implemented. No infallible arithmetic operators. Zero-length normalization, zero division, non-finite input and non-finite results return structured errors. Scale before normalization to handle large/subnormal magnitudes; hypot for lengths. Finite underflow/rounding follows IEEE 754. Dot/cross products are ordinary double precision, not robust exact geometric predicates; intermediate overflow may return an error even if an algebraically rearranged expression would be representable. Coordinates are unitless; scene units, transform conventions and tolerances will be defined in later increments.

### Errors

CoreError has five stable codes, independent of language. Display emits the machine code. A future UI adapter maps them to translation keys. No user-visible errors introduced here.

## Validation

15 unit tests and one compile-fail doctest. Test exact identity conversion, allocation, import high-water mark, exhaustion, distinct domains, error codes, finite constructors, arithmetic, orientation, normalization (including extreme values), invalid scalar handling, overflow and defaults. Use:

```sh
cargo test -p maxcraft-core --locked
cargo clippy -p maxcraft-core --locked --all-targets -- -D warnings
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
```

Cargo/rustc unavailable in the authoring environment; these commands have not been executed. The workspace lockfile addition is a reviewed local-package entry, not a Cargo-generated or runtime-verified result. Formatting of existing UI remains a separate diagnostic. Native and WASM builds and physical validation remain pending.

## Next increments

2.01.B: quaternion, matrix, transforms and bounds, with explicit coordinate and composition conventions. 2.01.C: typed command contracts and bounded transactional history with real headless tests. Only then integrate scene-domain behavior as needed. No claim that core, scene, geometry or renderer is complete.

## Acceptance

The user confirmed all 16 checks of 2.01.A (15 unit tests, one compile-fail doctest, core/workspace checks and Clippy, and eight UI regression checks). 1,663 cumulative checklist confirmations. Specific WASM verification was not explicitly confirmed. See [2.01.B](core-2.01-b.md).
