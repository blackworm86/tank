# Bevy — Version Reference

Rustline Commander's engine since ADR-0001 (`docs/architecture/adr-0001-engine-rust-bevy.md`). Bevy is not a row of
the studio's engine table: `project.yaml` names its folders and commands itself.

| Field | Value |
|-------|-------|
| **Engine** | Bevy, with a custom voxel ray marcher on wgpu |
| **`engine.version`** | 0.20.1 |
| **Project Pinned** | 2026-12-01 (versions checked on crates.io and static.rust-lang.org that day) |
| **Last Docs Verified** | 2026-12-01 |
| **LLM Knowledge Cutoff** | June 2026; Bevy 0.20 may postdate what the model remembers |

## Pinned versions

`Cargo.toml` pins each with `=`, and `Cargo.lock` is committed. They change only with a new ADR.

| Crate | Pinned | Note |
|-------|--------|------|
| Rust toolchain | 1.100.1 stable (MSVC) | Bevy 0.20's MSRV is 1.97.1 |
| `bevy` | 0.20.1 | brings wgpu 30 |
| `bevy_rapier3d` | 0.37.0 | rapier3d 0.36.1; added with destruction in P3 |

## How to check an API

There is no copied documentation here. The source of truth is the pinned crate itself:

- the sources in `~/.cargo/registry/src/index.crates.io-*/bevy_*-0.20.1/` (grep them before using an API you do
  not see already used in `src/`);
- `cargo doc --open -p bevy` for the rendered docs of exactly this version;
- the voxel spike (`prototypes/rustline-voxel-spike-2026-11-27/`), which used and verified many 0.20 APIs:
  screenshots (`Screenshot::primary_window().observe(save_to_disk(..))`), app exit (`MessageWriter<AppExit>`),
  text (`Text`, `TextFont { font_size: FontSize::Px(..) }`), render-graph nodes and storage textures.

## Differences that already caught us

- Events that the app sends between systems are **messages**: `MessageWriter` / `MessageReader`, not `EventWriter`.
- `TextFont::font_size` is a `FontSize` enum (`Px`, `Vw`, `Vh`, ...), not an `f32`.
- System tuples have a size limit: nest tuples, or group parameters into tuples, when a system or a chain grows.
