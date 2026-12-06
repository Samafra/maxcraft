# Phase 2.05.D.2 — CPU rasterization and depth visibility

2.05.D.1 accepted 58/58. Engine only; no UI, scene library, GPU, external dependencies, lockfile changes or Actions.

## Contracts

RasterSize validates nonzero integer dimensions, each <=8192 and total <=4194304 pixels. A logical ViewportSize from projection is separate from integer raster size, allowing explicit resolution scaling. All input RasterTriangle values must originate from the same logical viewport and depth mapping. Coordinates outside the supplied viewport are rejected, but the engine cannot prove camera identity or detect all mismatched logical sizes. Each input pairs a projected SurfaceTriangle with a typed NodeId. SurfaceId includes node, face and face-local source triangle; IDs are caller-scoped and not resolved against the scene.

rasterize returns a complete read-only RasterFrame, never a partial frame on failure. Prepared triangles snap XY to 1/256 output pixel, discard zero-area triangles, normalize winding and canonicalize vertex rotation. Integer edge predicates on pixel centers use the top-left rule (Y-down). Identical snapped shared endpoints give complementary coverage with no edge epsilon; arbitrary T-junctions and independently computed almost-coincident geometry have no global watertightness guarantee. Both sides are rasterized. No multisampling or antialiasing. Bounding rectangles include only possible pixel centers, with exclusive upper loop bounds. All arithmetic edge products fit i64 including wasm32.

Depth is post-division Z mapped to [0,1], linearly interpolated in snapped screen-space barycentrics. No second perspective correction of depth. Difference form preserves constant depth. Minor arithmetic residues clamped to range. Quantization also affects interpolation accuracy; no exact continuous-coordinate guarantee. Smaller depth wins; background has no owner (far depth 1 remains valid). Exact computed depth ties choose lexicographically lowest (NodeId, FaceIndex, source_triangle); near-equal values compare normally, no arbitrary epsilon. Canonical winding and rotation stabilize identical geometry. Distinct triangulations/coplanar surfaces may have roundoff differences, so no claim of universal coplanar tie detection. Sample returns depth and provenance; None for background or out of bounds. Row-major samples iterator reads completed buffer without allocating. No color or material interpolation, barycentric attribute output, transparency, culling or shading. Picking not yet integrated.

Limits: 262144 submitted triangles, 64000000 candidate pixel-center examinations (sum of conservative bounds), 4194304 output pixels. Preflight prepare and work count before pixel allocation. Fallible reservations for prepared data, sources and pixels. A compact 1-based u32 provenance index and f64 depth per pixel (typically 16 bytes including padding, up to 64 MiB pixel buffer; additional prepared/source tables). No process-wide RAM guarantee; limits are provisional policies not Autodesk limits. No tiled/parallel rasterization or frame-time certification. Reuse real triangle projection and 2D screen mapping without changing prior code. UI remains Wireframe.

## Validation

28 integration tests in tests/raster.rs and one internal work budget test (29 total). Prior 99 viewport tests retained. Independent JavaScript numerical comparison: 2,000 triangles, 528,756 coverage comparisons and 39,224 interpolated depths against a separate barycentric linear-system solution; 2,000 reversed-winding comparisons; 1,000 triangulated rectangles, 256,000 pixel comparisons against direct half-open rectangle membership. No coverage mismatches; maximum absolute depth discrepancy 3.34e-16. This is not Rust execution. Author has not executed Cargo/Clippy/rustfmt or platform builds. Run cargo test -p maxcraft-viewport --locked --test raster; cargo test -p maxcraft-viewport --locked; cargo check --workspace --locked; cargo test --workspace --locked; cargo clippy --workspace --locked --all-targets -- -D warnings; cargo run --locked. Manual regressions only, no new display mode. Exact visual and unavailable platform certification deferred.

Next 2.05.D.3: normals, original flat lighting and shaded color output, then UI display integration with bounded resolution. No promise of reference-identical lighting.

## Acceptance update

User confirmed 52/52 checks at d79568e26501. Cumulative accepted checklist: 3,443 (1,647 phase 1; 1,796 phase 2). Proceed to 2.05.D.3 flat shaded preview.
