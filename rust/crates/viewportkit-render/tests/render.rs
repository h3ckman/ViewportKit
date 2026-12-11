// SPDX-License-Identifier: MPL-2.0
//! Scenes drawn offscreen and compared with snapshots, and picking. Needs a GPU: without one
//! the tests pass with a note, or fail with VKR_REQUIRE_GPU=1.
//!
//! Snapshots (`tests/snapshots/*.png`) are compared only on lavapipe (Linux CI, or with
//! VKR_SNAPSHOTS=1), since other GPUs rasterise a little differently. VKR_RECORD_SNAPSHOTS=1
//! writes them; a missing or different one is written to `target/snapshots/` and fails.

use std::path::PathBuf;

use glam::{Mat4, Vec3};
use viewportkit_render::{Context, FrameInput, HandleShape, Scene, Target, flags};

fn context() -> Option<Context> {
    match Context::new_blocking() {
        Ok(c) => Some(c),
        Err(e) if std::env::var("VKR_REQUIRE_GPU").is_err() => {
            eprintln!("no GPU, skipped: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

const SIZE: u32 = 256;

/// A 20 mm cube from the origin, as 8 shared vertices.
fn cube(size: f32) -> (Vec<f32>, Vec<u32>) {
    let mut positions = Vec::new();
    for k in 0..8 {
        positions.extend([
            (k & 1) as f32 * size,
            ((k >> 1) & 1) as f32 * size,
            ((k >> 2) & 1) as f32 * size,
        ]);
    }
    let indices = vec![
        0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6,
        1, 3, 5, 3, 7, 5,
    ];
    (positions, indices)
}

/// A UV sphere of `radius` with normals, centred on the origin.
fn sphere(radius: f32) -> (Vec<f32>, Vec<f32>, Vec<u32>) {
    let (rings, sides) = (24u32, 48u32);
    let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..=rings {
        let theta = i as f32 / rings as f32 * std::f32::consts::PI;
        for j in 0..=sides {
            let phi = j as f32 / sides as f32 * std::f32::consts::TAU;
            let n = Vec3::new(
                theta.sin() * phi.cos(),
                theta.sin() * phi.sin(),
                theta.cos(),
            );
            positions.extend((n * radius).to_array());
            normals.extend(n.to_array());
        }
    }
    for i in 0..rings {
        for j in 0..sides {
            let a = i * (sides + 1) + j;
            let b = a + sides + 1;
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    (positions, normals, indices)
}

fn frame() -> FrameInput {
    let view = Mat4::look_at_rh(
        Vec3::new(100.0, -80.0, 150.0),
        Vec3::new(100.0, 100.0, 10.0),
        Vec3::Z,
    );
    let projection = Mat4::perspective_rh(40f32.to_radians(), 1.0, 1.0, 2000.0);
    FrameInput {
        view: view.to_cols_array(),
        projection: projection.to_cols_array(),
        ..Default::default()
    }
}

/// A bed, a flat cube, a smooth selected sphere half off the plate, and move handles.
fn plate(context: &Context) -> (Scene, u32, u32) {
    let mut scene = Scene::new();
    scene.set_bed(context, [200.0, 200.0, 200.0], 10.0).unwrap();
    let (positions, indices) = cube(20.0);
    let cube = scene
        .meshes()
        .add(context, &positions, None, 3, &indices)
        .unwrap();
    let at = Mat4::from_translation(Vec3::new(70.0, 90.0, 0.0));
    scene
        .meshes()
        .set(cube, &at.to_cols_array(), [0.8, 0.5, 0.2, 1.0], 0)
        .unwrap();
    let (positions, normals, indices) = sphere(15.0);
    let ball = scene
        .meshes()
        .add(context, &positions, Some(&normals), 3, &indices)
        .unwrap();
    let at = Mat4::from_translation(Vec3::new(195.0, 120.0, 15.0));
    scene
        .meshes()
        .set(
            ball,
            &at.to_cols_array(),
            [0.55, 0.62, 0.72, 1.0],
            flags::SELECTED,
        )
        .unwrap();
    let arrow = |at: Vec3, turn: f32, color| {
        (
            HandleShape::Arrow,
            (Mat4::from_translation(at)
                * Mat4::from_rotation_z(turn)
                * Mat4::from_scale(Vec3::splat(30.0)))
            .to_cols_array(),
            color,
        )
    };
    scene.handles(context).set(&[
        arrow(Vec3::new(130.0, 90.0, 10.0), 0.0, [0.9, 0.15, 0.1, 1.0]),
        arrow(
            Vec3::new(80.0, 130.0, 10.0),
            std::f32::consts::FRAC_PI_2,
            [0.15, 0.75, 0.2, 1.0],
        ),
    ]);
    (scene, cube, ball)
}

fn snapshot(context: &Context, name: &str, pixels: &[u8]) {
    let lavapipe = context
        .adapter_description()
        .to_lowercase()
        .contains("llvmpipe");
    if !lavapipe && std::env::var("VKR_SNAPSHOTS").is_err() {
        eprintln!(
            "{name}: snapshots are compared on lavapipe only; skipped on {}",
            context.adapter_description()
        );
        return;
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let expected_path = manifest.join("tests/snapshots").join(format!("{name}.png"));
    if std::env::var("VKR_RECORD_SNAPSHOTS").is_ok() {
        write_png(&expected_path, pixels);
        return;
    }
    let actual_path = manifest
        .join("../../target/snapshots")
        .join(format!("{name}.png"));
    let Some(expected) = read_png(&expected_path) else {
        write_png(&actual_path, pixels);
        panic!(
            "{name}: no snapshot yet; this run's is in {}",
            actual_path.display()
        );
    };
    // A little room for rasteriser and driver versions: channels within 3 levels, and at
    // most 0.5 % of pixels further apart.
    let different = expected
        .chunks(4)
        .zip(pixels.chunks(4))
        .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 3))
        .count();
    if expected.len() != pixels.len() || different * 200 > (SIZE * SIZE) as usize {
        write_png(&actual_path, pixels);
        panic!(
            "{name}: {different} pixels differ from the snapshot; this run's is in {}",
            actual_path.display()
        );
    }
}

fn read_png(path: &std::path::Path) -> Option<Vec<u8>> {
    let decoder = png::Decoder::new(std::fs::File::open(path).ok()?);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(info.buffer_size());
    Some(pixels)
}

fn write_png(path: &std::path::Path, pixels: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut encoder = png::Encoder::new(std::fs::File::create(path).unwrap(), SIZE, SIZE);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(pixels)
        .unwrap();
}

#[test]
fn draws_a_plate() {
    let Some(context) = context() else { return };
    let (mut scene, _, _) = plate(&context);
    let mut target = Target::offscreen(&context, SIZE, SIZE).unwrap();
    target.draw(&context, &mut scene, &frame()).unwrap();
    let pixels = target.read_pixels(&context).unwrap();
    assert_ne!(
        pixels[0..3],
        pixels[((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize..][..3],
        "the bed shows in the middle"
    );
    snapshot(&context, "plate", &pixels);
}

#[test]
fn draws_an_empty_scene_as_background() {
    let Some(context) = context() else { return };
    let mut target = Target::offscreen(&context, SIZE, SIZE).unwrap();
    target.draw(&context, &mut Scene::new(), &frame()).unwrap();
    let pixels = target.read_pixels(&context).unwrap();
    assert!(pixels.chunks(4).all(|p| p == &pixels[0..4]));
}

#[test]
fn picks_objects_and_the_point_under_them() {
    let Some(context) = context() else { return };
    let (mut scene, cube, _) = plate(&context);
    let frame = frame();
    let mut target = Target::offscreen(&context, SIZE, SIZE).unwrap();
    // Where the cube's top centre lands on screen.
    let view_projection =
        Mat4::from_cols_array(&frame.projection) * Mat4::from_cols_array(&frame.view);
    let clip = view_projection.project_point3(Vec3::new(80.0, 100.0, 20.0));
    let (x, y) = (
        (clip.x + 1.0) / 2.0 * SIZE as f32,
        (1.0 - clip.y) / 2.0 * SIZE as f32,
    );
    let pick = target
        .pick(&context, &mut scene, &frame, x, y)
        .unwrap()
        .expect("the cube is there");
    assert_eq!(pick.layer, scene.meshes_id().unwrap());
    assert_eq!(pick.object, cube);
    let p = Vec3::from_array(pick.point);
    assert!((p - Vec3::new(80.0, 100.0, 20.0)).length() < 2.0, "{p}");
    assert!(
        target
            .pick(&context, &mut scene, &frame, 1.0, 1.0)
            .unwrap()
            .is_none(),
        "nothing in the corner"
    );
}

#[test]
fn reports_objects_outside_the_volume() {
    let Some(context) = context() else { return };
    let (scene, cube, ball) = plate(&context);
    assert!(!scene.is_outside_volume(cube));
    assert!(scene.is_outside_volume(ball));
}
