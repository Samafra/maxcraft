# Phase 2.01.B — spatial mathematics

2.01.A: user confirmed 16/16 checks, 1,663 cumulative checklist confirmations. Phase 1 visual certification and unavailable platform checks remain deferred by explicit user agreement. This increment does not change UI, dependencies, Cargo.lock, or workspace storage.

## Coordinate and numerical contracts

- Right-handed Cartesian coordinates; scene units, world up-axis, camera conventions and display conversion are deferred to the appropriate domain engines. Angles are radians. All computations use finite f64 values.
- Quaternion stores [x,y,z,w] with unit norm within rounding. Finite nonzero inputs are normalized, zero input/axis rejected. Hamilton multiplication applies the right operand first. Inverse is conjugate. q and -q represent the same orientation but component equality is not rotational equality. Slerp uses shortest arc with normalized linear interpolation for near-parallel cases; t must be in [0,1].
- Matrix4 stores rows; multiplication uses column vectors. Translation occupies the last column. A * B applies B before A. Affine matrices have the exact bottom row [0,0,0,1]. Points use homogeneous w=1 and perspective division; w=0 fails. Directions use w=0 and require affine matrices. Normal transformation (inverse transpose) is not implemented here.
- Inversion uses Gauss-Jordan elimination with partial pivoting. Exactly zero computed pivot means singular; non-finite intermediate results are errors. No arbitrary absolute epsilon or condition-number estimate. Ill-conditioned matrices can be inaccurate; numerical rank and robust predicates are not certified.
- Transform is translation, unit rotation and scale: T * R * S. Zero scale is allowed forward but singular in inverse; negative scale permits reflection. Composition and inversion return matrices rather than lossy TRS decompositions, because nonuniform scale and rotation can produce shear. No Euler order or arbitrary matrix-to-TRS decomposition.
- Bounds is a finite nonempty 3D axis-aligned box, min <= max per axis. Empty collections return None; degenerate point/line/plane bounds are valid. Union, inclusive intersection/containment, midpoint and dimensions are implemented. Affine transforms recompute bounds from all eight corners. Projective box transforms are rejected, not approximated across w=0. Bounds use ordinary f64 arithmetic, not outward-rounded interval arithmetic.
- Ordinary double-precision rounding and underflow remain possible. Overflow is rejected rather than leaking NaN or infinity. Four additional structured errors: SingularMatrix, NonAffineMatrix, InvalidBounds, InvalidInterpolation. Core has nine stable error codes; localization belongs at the UI boundary.

## Validation

15 existing unit tests (the error-code test now covers nine variants), 21 new public API integration tests and one existing compile-fail doctest. Tests cover quaternion identity/orientation/normalization/composition/inverse/interpolation, matrix layout/point versus direction/multiplication/inverse/pivoting/singularity/projective/overflow, transform TRS order/shear/reflection/zero scale, and bounds construction/union/intersection/center/extreme values/corner transforms.

```sh
cargo check -p maxcraft-core --locked
cargo test -p maxcraft-core --locked
cargo clippy -p maxcraft-core --locked --all-targets -- -D warnings
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo fmt -p maxcraft-core -- --check
```

Cargo and rustc are not available in the authoring environment. No claim these checks ran here. Formatting remains a separate read-only diagnostic. Target-specific builds, exact reference and UI regressions require local verification. Next 2.01.C: typed commands and bounded transactional history.

## Acceptance

The user confirmed all 20 checks of 2.01.B, including 37 core tests (15 unit, 21 integration and one compile-fail doctest), workspace checks, Clippy and UI regression checks. Cumulative checklist confirmations: 1,683. Specific WASM and unavailable-platform checks remain pending. See [2.01.C](core-2.01-c.md).
