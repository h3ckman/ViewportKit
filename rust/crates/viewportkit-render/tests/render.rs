// SPDX-License-Identifier: MPL-2.0
//! Draws a cube on a bed offscreen and picks it. Needs a GPU; without one it passes with a
//! note (set VKR_REQUIRE_GPU=1 to make that a failure).

use glam::{Mat4, Vec3};
use viewportkit_render::{Context, FrameInput, Scene, Target};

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

#[test]
fn draws_and_picks_a_cube_on_the_bed() {
    let Some(context) = context() else { return };
    let mut scene = Scene::new();
    scene.set_bed(&context, [200.0, 200.0, 200.0], 10.0);
    let (positions, indices) = cube(20.0);
    let id = scene
        .add_mesh(&context, &positions, None, 3, &indices)
        .unwrap();
    let placed = Mat4::from_translation(Vec3::new(90.0, 90.0, 0.0));
    scene
        .set_object(
            id,
            &placed.to_cols_array(),
            [0.8, 0.5, 0.2, 1.0],
            viewportkit_render::flags::SELECTED,
        )
        .unwrap();

    let (width, height) = (256u32, 256u32);
    let eye = Vec3::new(100.0, -60.0, 140.0);
    let view = Mat4::look_at_rh(eye, Vec3::new(100.0, 100.0, 10.0), Vec3::Z);
    let projection = Mat4::perspective_rh(40f32.to_radians(), 1.0, 1.0, 2000.0);
    let frame = FrameInput {
        view: view.to_cols_array(),
        projection: projection.to_cols_array(),
        ..Default::default()
    };

    let mut target = Target::offscreen(&context, width, height).unwrap();
    target.draw(&context, &scene, &frame).unwrap();
    let pixels = target.read_pixels(&context).unwrap();
    let centre = ((height / 2 * width + width / 2) * 4) as usize;
    let corner = 0;
    assert_ne!(
        pixels[centre..centre + 3],
        pixels[corner..corner + 3],
        "the cube shows in the middle"
    );

    let pick = target
        .pick(
            &context,
            &scene,
            &frame,
            width as f32 / 2.0,
            height as f32 / 2.0,
        )
        .unwrap()
        .expect("the cube is under the centre");
    assert_eq!(pick.object, id);
    let p = Vec3::from_array(pick.point);
    assert!(
        p.x >= 89.9 && p.x <= 110.1 && p.y >= 89.9 && p.y <= 110.1 && p.z >= -0.1 && p.z <= 20.1,
        "{p}"
    );
    assert!(
        target
            .pick(&context, &scene, &frame, 2.0, 2.0)
            .unwrap()
            .is_none(),
        "nothing in the corner"
    );

    // Moved off the bed, it's reported outside the volume.
    assert!(!scene.is_outside_volume(id));
    let off = Mat4::from_translation(Vec3::new(195.0, 90.0, 0.0));
    scene
        .set_object(id, &off.to_cols_array(), [0.8, 0.5, 0.2, 1.0], 0)
        .unwrap();
    assert!(scene.is_outside_volume(id));
}
