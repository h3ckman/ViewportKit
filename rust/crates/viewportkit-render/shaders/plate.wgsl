// SPDX-License-Identifier: MPL-2.0
// Meshes on a plate, the bed, and handles. Positions are millimetres with Z up; colours are
// linear and the targets sRGB, so the hardware encodes them.

struct Frame {
    view_projection: mat4x4<f32>,
    eye: vec4<f32>,
    // Towards the light, in the world.
    light: vec4<f32>,
    // The build volume; w > 0 tints what lies outside it.
    volume_min: vec4<f32>,
    volume_max: vec4<f32>,
}

struct Object {
    model: mat4x4<f32>,
    // The inverse transpose of the model matrix, for normals.
    normal: mat4x4<f32>,
    color: vec4<f32>,
    // 1 selected, 2 hovered.
    flags: u32,
    // What picking reports: the object's id, or 0 for nothing.
    id: u32,
    pad0: u32,
    pad1: u32,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> object: Object;

struct MeshOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
}

@vertex
fn flat_vertex(@location(0) position: vec3<f32>) -> MeshOut {
    let world = object.model * vec4<f32>(position, 1.0);
    return MeshOut(frame.view_projection * world, world.xyz, vec3<f32>(0.0, 0.0, 1.0));
}

@vertex
fn smooth_vertex(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>) -> MeshOut {
    let world = object.model * vec4<f32>(position, 1.0);
    return MeshOut(frame.view_projection * world, world.xyz, (object.normal * vec4<f32>(normal, 0.0)).xyz);
}

fn shade(world: vec3<f32>, surface_normal: vec3<f32>) -> vec4<f32> {
    let view = normalize(frame.eye.xyz - world);
    // Both sides of a surface are lit as if they faced the viewer: meshes from files are
    // often open or wound inconsistently.
    var n = surface_normal;
    if dot(n, view) < 0.0 {
        n = -n;
    }
    var base = object.color.rgb;
    let selected = (object.flags & 1u) != 0u;
    if selected {
        base = base * 0.6 + vec3<f32>(0.0, 0.35, 0.9) * 0.4;
    }
    if (object.flags & 2u) != 0u {
        base = base * 0.85 + vec3<f32>(0.15);
    }
    let light = frame.light.xyz;
    let diffuse = max(dot(n, light), 0.0);
    // Sky above, ground below: surfaces facing away from the light still read.
    let ambient = mix(0.22, 0.42, n.z * 0.5 + 0.5);
    let half_vector = normalize(light + view);
    let specular = pow(max(dot(n, half_vector), 0.0), 48.0) * 0.2;
    var color = base * (ambient + 0.68 * diffuse) + vec3<f32>(specular);
    if selected {
        let rim = pow(1.0 - max(dot(n, view), 0.0), 3.0);
        color += vec3<f32>(0.1, 0.45, 1.0) * rim * 0.5;
    }
    if frame.volume_min.w > 0.0 {
        let below = world < frame.volume_min.xyz - vec3<f32>(0.01);
        let above = world > frame.volume_max.xyz + vec3<f32>(0.01);
        if any(below) || any(above) {
            // Diagonal stripes, so the warning doesn't rely on colour alone.
            let stripe = fract((world.x + world.y + world.z) * 0.125) < 0.5;
            color = mix(color, select(vec3<f32>(0.75, 0.05, 0.05), vec3<f32>(1.0, 0.3, 0.25), stripe), 0.65);
        }
    }
    return vec4<f32>(color, 1.0);
}

@fragment
fn flat_fragment(in: MeshOut) -> @location(0) vec4<f32> {
    // The triangle's own normal from screen-space derivatives: flat shading without
    // splitting vertices.
    return shade(in.world, normalize(cross(dpdx(in.world), dpdy(in.world))));
}

@fragment
fn smooth_fragment(in: MeshOut) -> @location(0) vec4<f32> {
    return shade(in.world, normalize(in.normal));
}

struct ColorOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn colored_vertex(@location(0) position: vec3<f32>, @location(1) color: vec4<f32>) -> ColorOut {
    return ColorOut(frame.view_projection * vec4<f32>(position, 1.0), color);
}

@fragment
fn colored_fragment(in: ColorOut) -> @location(0) vec4<f32> {
    return in.color;
}

@fragment
fn handle_fragment(in: MeshOut) -> @location(0) vec4<f32> {
    let view = normalize(frame.eye.xyz - in.world);
    let facing = abs(dot(normalize(in.normal), view));
    return vec4<f32>(object.color.rgb * (0.7 + 0.3 * facing), 1.0);
}

struct PickOut {
    @location(0) id: u32,
    @location(1) point: vec4<f32>,
}

@fragment
fn pick_fragment(in: MeshOut) -> PickOut {
    return PickOut(object.id, vec4<f32>(in.world, 1.0));
}
