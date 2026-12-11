// SPDX-License-Identifier: MPL-2.0
//! Every layer's WGSL, composed as the layer composes it, parses and validates with naga, so
//! shader mistakes fail without a GPU.

const FRAME: &str = include_str!("../shaders/frame.wgsl");
const OBJECTS: &str = include_str!("../shaders/objects.wgsl");

fn validate(name: &str, parts: &[&str]) {
    let source = parts.join("\n");
    let module = naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{name}: {e:?}"));
}

#[test]
fn layer_shaders_validate() {
    assert_eq!(FRAME, viewportkit_render::FRAME_WGSL);
    validate(
        "meshes",
        &[FRAME, OBJECTS, include_str!("../shaders/meshes.wgsl")],
    );
    validate(
        "handles",
        &[FRAME, OBJECTS, include_str!("../shaders/handles.wgsl")],
    );
    validate("bed", &[FRAME, include_str!("../shaders/bed.wgsl")]);
}
