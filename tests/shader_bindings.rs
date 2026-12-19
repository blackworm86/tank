//! Every material's shader asks for exactly the bindings its Rust struct gives (the fault of 17 December 2026: a start
//! closed by wgpu, `opaque_mesh_pipeline`, "Shader global ResourceBinding { group: 3, binding: 7 } is not available in
//! the pipeline layout"). The pipeline's layout comes from the struct's `#[texture(n)]`, `#[uniform(n)]`,
//! `#[sampler(n)]` attributes, compiled into the game; the shader's `@group(3) @binding(n)` are read from
//! assets/shaders. A binding in one and not in the other stops the game at its first frame, so both are read here, as
//! text, for each material.

use std::collections::BTreeSet;
use std::path::Path;

/// The file at `rel` under the crate's root, as text.
fn read(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The binding numbers of struct `name` in the Rust source `src`: its fields' `#[texture(n)]`, `#[uniform(n)]`,
/// `#[sampler(n)]`, `#[storage(n)]`, `#[storage_texture(n)]`.
fn rust_bindings(src: &str, name: &str) -> BTreeSet<u32> {
    let start = src
        .find(&format!("pub struct {name} {{"))
        .unwrap_or_else(|| panic!("no struct {name}"));
    let body = &src[start..];
    let end = body.find("\n}").expect("the struct's end");
    let mut out = BTreeSet::new();
    for line in body[..end].lines() {
        let l = line.trim();
        for attr in [
            "#[texture(",
            "#[uniform(",
            "#[sampler(",
            "#[storage(",
            "#[storage_texture(",
        ] {
            if let Some(rest) = l.strip_prefix(attr) {
                let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                out.insert(
                    n.parse()
                        .unwrap_or_else(|_| panic!("{name}: a binding without a number: {l}")),
                );
            }
        }
    }
    out
}

/// The binding numbers a shader asks for in the material's group (`@group(3)` or `#{MATERIAL_BIND_GROUP}`); a line
/// put out of use (after `//`) is not counted.
fn shader_bindings(src: &str) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    for line in src.lines() {
        let code = line.split("//").next().unwrap_or("");
        for marker in [
            "@group(3) @binding(",
            "@group(#{MATERIAL_BIND_GROUP}) @binding(",
        ] {
            let mut rest = code;
            while let Some(i) = rest.find(marker) {
                rest = &rest[i + marker.len()..];
                let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                out.insert(n.parse().expect("a binding number"));
            }
        }
    }
    out
}

#[test]
fn every_materials_shader_asks_for_the_bindings_its_struct_gives() {
    // (Rust source, struct, shader): the materials drawn in the scene's passes (the post passes bind their own group 0)
    let pairs = [
        (
            "src/presentation/voxel_render.rs",
            "VoxelMaterial",
            "assets/shaders/voxel_env_world.wesl",
        ),
        (
            "src/presentation/aids.rs",
            "XrayMaterial",
            "assets/shaders/spatial_unit_xray.wesl",
        ),
        (
            "src/presentation/aids.rs",
            "SmokeXrayMaterial",
            "assets/shaders/spatial_unit_smoke_xray.wesl",
        ),
        (
            "src/presentation/fx_view.rs",
            "SpriteMaterial",
            "assets/shaders/spatial_fx_sprite.wesl",
        ),
        (
            "src/presentation/fog_view.rs",
            "FogExt",
            "assets/shaders/spatial_map_fog.wesl",
        ),
    ];
    for (rs, name, wesl) in pairs {
        let (r, s) = (rust_bindings(&read(rs), name), shader_bindings(&read(wesl)));
        assert!(!r.is_empty(), "{name}: no bindings read from {rs}");
        assert_eq!(
            r, s,
            "{name} ({rs}) gives bindings {r:?}, {wesl} asks for {s:?}: the game would stop at its first frame"
        );
    }
}

#[test]
fn a_binding_put_out_of_use_in_the_shader_is_not_counted() {
    let s = "@group(3) @binding(0) var a: texture_2d<f32>;\n// @group(3) @binding(1) var b: texture_2d<f32>;\n";
    assert_eq!(shader_bindings(s), BTreeSet::from([0]));
    let r =
        "pub struct M {\n    #[texture(0)]\n    pub a: u8,\n    #[sampler(2)]\n    pub b: u8,\n}\n";
    assert_eq!(rust_bindings(r, "M"), BTreeSet::from([0, 2]));
}

#[test]
fn every_shader_file_is_built_into_the_program() {
    // Arrange: the shader files on disk and the ones the program carries
    let built: BTreeSet<String> =
        rustline::presentation::shaders::SHADERS.iter().map(|(name, _)| name.to_string()).collect();
    let on_disk: BTreeSet<String> = std::fs::read_dir("assets/shaders")
        .expect("assets/shaders")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".wesl"))
        .collect();

    // Act / Assert: a file left out would be read from the folder at start, and could disagree with the program
    assert_eq!(built, on_disk, "presentation/shaders.rs SHADERS must list every file in assets/shaders");
}

#[test]
fn the_game_loads_its_shaders_from_the_built_in_copies() {
    // Arrange: every quoted shader path in the presentation sources
    let prefix = rustline::presentation::shaders::PREFIX;
    let built: BTreeSet<&str> = rustline::presentation::shaders::SHADERS.iter().map(|(name, _)| *name).collect();
    let mut loose = Vec::new();
    for entry in std::fs::read_dir("src/presentation").expect("src/presentation") {
        let path = entry.expect("entry").path();
        if path.extension().is_none_or(|e| e != "rs") || path.ends_with("shaders.rs") {
            continue;
        }
        let src = std::fs::read_to_string(&path).expect("source");
        // Act: each "...wesl" string literal
        for piece in src.split('"').skip(1).step_by(2).filter(|p| p.ends_with(".wesl")) {
            let ok = piece.strip_prefix(prefix).is_some_and(|name| built.contains(name));
            if !ok {
                loose.push(format!("{}: {piece}", path.display()));
            }
        }
    }

    // Assert: none is read from the folder at start
    assert!(loose.is_empty(), "shaders loaded from disk instead of the program: {loose:?}");
}
