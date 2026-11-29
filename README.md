# MaxCraft

Independent cross-platform 3D creation application written in Rust, targeting workflow parity with Autodesk 3ds Max. Not affiliated with Autodesk.

## Status: 0.1.0 — initial UI scaffold

Dark workspace, hierarchical menu subset, toolbar, scene explorer, command panel, four drawn viewport previews, and timeline controls. No 3D engine or file operations yet. The grids are 2D previews. See [parity inventory](docs/parity.md).

## Architecture and languages

Cargo workspace with separate UI, theme and internationalization libraries. See [architecture](docs/architecture.md). English is the default; use Customize > Language to select the initial Spanish catalog. Locale persistence and further languages are pending. The palette and typography are provisional and require visual measurement.

## Local development

Install a supported Rust toolchain and platform graphics dependencies. The initial GUI uses eframe 0.31.1 with Glow (OpenGL/WebGL); this is not a validated minimum OS guarantee. On Linux install X11/Wayland and OpenGL development packages as required.

```sh
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run
```

Generate and review Cargo.lock on the first successful dependency resolution; commit it before using --locked for reproducible validation. GitHub Actions are prohibited; use local validation only.

## Web

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
cargo check --target wasm32-unknown-unknown
trunk serve
```

## macOS Universal (on macOS)

```sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
mkdir -p target/universal
lipo -create target/x86_64-apple-darwin/release/maxcraft target/aarch64-apple-darwin/release/maxcraft -output target/universal/maxcraft
lipo -info target/universal/maxcraft
```

This produces a universal executable, not a signed application bundle. Build/test Windows and Linux on their respective hosts. Monterey, GPU support, and all targets remain unverified.

Development branch: develop.
