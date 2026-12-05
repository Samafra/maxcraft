# Phase 2.03.D — parametric Cylinder and Cone

## Scope and contracts

2.03.C accepted 55/55. CylinderParams and ConeParams generate independent closed Mesh values. Cylinder delegates to equal-radius Cone. Defaults: radius 1, height 1, 18 sides, 1 height segment, 1 cap segment; Cone top radius defaults to zero. Cylinder radius is positive, Cone radii are nonnegative (not both zero); all dimensions finite; height strictly positive, at least 3 sides and positive height/cap segments. Bottom Z=0, top Z=height, centered in XY, angular seam at +X. Either end can be a single pole, not a collapsed ring. Radii vary linearly with height.

Each circular level has exactly s vertices and wraps modulo s. Adjacent nonzero rings form quads; a pole forms a triangle fan. Each nonzero cap reuses the side boundary and has c-1 inner rings plus one center, with radial quads and a triangle fan. Bottom cap normals point -Z, top +Z. All side faces face outward. No distance welding or duplicate seam vertex.

Let s=sides, h=height_segments, c=cap_segments, k=number of nonzero ends (1 or 2), p=2-k. F=s(h+kc), V=s(h+1-p+k(c-1))+p+k, triangle count T=2s, E=(4F-T)/2. Closed connected shells satisfy V-E+F=2. Counts include caps. Bounding boxes describe sampled vertices, not analytic circle extrema for arbitrary side counts. For regular polygons, cap area A(r)=s*r^2*sin(2*pi/s)/2; lateral area=s*(r0+r1)*sin(pi/s)*hypot(height,(r0-r1)*cos(pi/s)). This is faceted area, not analytic curved area.

Checked arithmetic before allocating grids; same 65,536-face cap as phase C. Explicit vector reservation, monotonic Z checks, positive ring radius, checked finite positions and existing mesh/area validation. Highly anisotropic, collapsed or unrepresentable faces may fail. Workload cap is not a guarantee of available RAM, especially for subsequent topology/evaluation allocations. No automatic repair. Conventions/defaults are provisional, not verified 3ds Max parity. No partial angular slices, open caps, smoothing groups, UVs, materials, parameter persistence, scene attachment or rendering.

## Validation

40 new tests plus 91 retained geometry tests. Source review only: compiler, tests, Clippy, rustfmt and platform builds not executed by author. No dependency, Cargo.lock, UI or locale changes. No Actions.

```sh
cargo test -p maxcraft-geometry --locked
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo run --locked
```

Check startup, four stable viewports, scene/layer explorer, real transforms/history, day/night, locale and explicit sample separation. Exact reference and unavailable-platform checks remain deferred.

## Next gate

Add spherical primitives (Sphere and initial GeoSphere) with pole/seam and subdivision contracts, before connecting geometry to scene and rendering.

## Acceptance update

User confirmed 60/60 checks. Cumulative accepted checklist: 2,520 (1,647 phase 1; 873 phase 2). Proceed to 2.03.E.
