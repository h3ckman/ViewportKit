// SPDX-License-Identifier: MPL-2.0
// Handles: flat colours, a little darker where they turn away from the viewer.

@fragment
fn handle_fragment(in: MeshOut) -> @location(0) vec4<f32> {
    let view = normalize(frame.eye.xyz - in.world);
    let facing = abs(dot(normalize(in.normal), view));
    return vec4<f32>(object.color.rgb * (0.7 + 0.3 * facing), 1.0);
}
