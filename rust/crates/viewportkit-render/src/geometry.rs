// SPDX-License-Identifier: MPL-2.0
//! The geometry the renderer makes itself: the bed and the handles' shapes.

use glam::Vec3;
use std::f32::consts::TAU;

/// A vertex with a colour (the bed's plate and lines).
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct ColoredVertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
}

/// A vertex with a normal (the handles).
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct LitVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

pub(crate) struct Bed {
    pub plate: Vec<ColoredVertex>,
    pub lines: Vec<ColoredVertex>,
}

/// The plate as two triangles just under z = 0, grid lines every `step` mm (heavier every
/// five), and the build volume's edges.
pub(crate) fn bed(size: Vec3, step: f32, plate: [f32; 4], grid: [f32; 4], edges: [f32; 4]) -> Bed {
    let (x, y, z) = (size.x.max(1.0), size.y.max(1.0), size.z.max(0.0));
    let under = -0.2;
    let corner = |px, py| ColoredVertex {
        position: [px, py, under],
        color: plate,
    };
    let plate = vec![
        corner(0.0, 0.0),
        corner(x, 0.0),
        corner(x, y),
        corner(0.0, 0.0),
        corner(x, y),
        corner(0.0, y),
    ];

    let mut lines = Vec::new();
    let mut line = |a: [f32; 3], b: [f32; 3], color: [f32; 4]| {
        lines.push(ColoredVertex { position: a, color });
        lines.push(ColoredVertex { position: b, color });
    };
    let strong = [grid[0] * 1.6, grid[1] * 1.6, grid[2] * 1.6, grid[3]];
    if step > 0.0 {
        let mut i = 0;
        loop {
            let at = i as f32 * step;
            if at > x + 1e-3 {
                break;
            }
            line(
                [at, 0.0, 0.0],
                [at, y, 0.0],
                if i % 5 == 0 { strong } else { grid },
            );
            i += 1;
        }
        let mut j = 0;
        loop {
            let at = j as f32 * step;
            if at > y + 1e-3 {
                break;
            }
            line(
                [0.0, at, 0.0],
                [x, at, 0.0],
                if j % 5 == 0 { strong } else { grid },
            );
            j += 1;
        }
    }
    if z > 0.0 {
        let c = [[0.0, 0.0], [x, 0.0], [x, y], [0.0, y]];
        for k in 0..4 {
            let (a, b) = (c[k], c[(k + 1) % 4]);
            line([a[0], a[1], z], [b[0], b[1], z], edges);
            line([a[0], a[1], 0.0], [a[0], a[1], z], edges);
        }
    }
    Bed { plate, lines }
}

/// A unit arrow along +X centred on the origin (as ViewportKitRealityKit draws its move
/// handles): a square shaft and a cone head, 1 long.
pub(crate) fn arrow() -> Vec<LitVertex> {
    let mut out = Vec::new();
    // Shaft: a box from x = -0.5 to 0.3, 0.04 thick.
    let (x0, x1, h) = (-0.5f32, 0.3f32, 0.02f32);
    let faces: [([f32; 3], [[f32; 3]; 4]); 4] = [
        (
            [0.0, 0.0, 1.0],
            [[x0, -h, h], [x1, -h, h], [x1, h, h], [x0, h, h]],
        ),
        (
            [0.0, 0.0, -1.0],
            [[x0, h, -h], [x1, h, -h], [x1, -h, -h], [x0, -h, -h]],
        ),
        (
            [0.0, 1.0, 0.0],
            [[x0, h, h], [x1, h, h], [x1, h, -h], [x0, h, -h]],
        ),
        (
            [0.0, -1.0, 0.0],
            [[x0, -h, -h], [x1, -h, -h], [x1, -h, h], [x0, -h, h]],
        ),
    ];
    for (normal, q) in faces {
        for i in [0, 1, 2, 0, 2, 3] {
            out.push(LitVertex {
                position: q[i],
                normal,
            });
        }
    }
    // Head: a cone from x = 0.3 (radius 0.07) to the tip at 0.5.
    let sides = 16;
    let (base, tip, r) = (0.3f32, 0.5f32, 0.07f32);
    for s in 0..sides {
        let a0 = s as f32 / sides as f32 * TAU;
        let a1 = (s + 1) as f32 / sides as f32 * TAU;
        let p0 = [base, r * a0.cos(), r * a0.sin()];
        let p1 = [base, r * a1.cos(), r * a1.sin()];
        let slope = r / (tip - base);
        let n = |a: f32| Vec3::new(slope, a.cos(), a.sin()).normalize().to_array();
        let mid = (a0 + a1) / 2.0;
        out.push(LitVertex {
            position: [tip, 0.0, 0.0],
            normal: n(mid),
        });
        out.push(LitVertex {
            position: p0,
            normal: n(a0),
        });
        out.push(LitVertex {
            position: p1,
            normal: n(a1),
        });
        let back = [-1.0, 0.0, 0.0];
        out.push(LitVertex {
            position: [base, 0.0, 0.0],
            normal: back,
        });
        out.push(LitVertex {
            position: p1,
            normal: back,
        });
        out.push(LitVertex {
            position: p0,
            normal: back,
        });
    }
    out
}

/// A flat unit ring in the XY plane, 0.03 wide.
pub(crate) fn ring() -> Vec<LitVertex> {
    let sides = 96;
    let up = [0.0, 0.0, 1.0];
    let mut out = Vec::new();
    for k in 0..sides {
        let a0 = k as f32 / sides as f32 * TAU;
        let a1 = (k + 1) as f32 / sides as f32 * TAU;
        let p = |a: f32, r: f32| [a.cos() * r, a.sin() * r, 0.0];
        let quad = [p(a0, 0.985), p(a0, 1.015), p(a1, 1.015), p(a1, 0.985)];
        for i in [0, 1, 2, 0, 2, 3] {
            out.push(LitVertex {
                position: quad[i],
                normal: up,
            });
        }
    }
    out
}

/// A sphere of radius 0.5.
pub(crate) fn sphere() -> Vec<LitVertex> {
    let (rings, sides) = (12, 24);
    let point = |i: usize, j: usize| {
        let theta = i as f32 / rings as f32 * std::f32::consts::PI;
        let phi = j as f32 / sides as f32 * TAU;
        Vec3::new(
            theta.sin() * phi.cos(),
            theta.sin() * phi.sin(),
            theta.cos(),
        )
    };
    let mut out = Vec::new();
    for i in 0..rings {
        for j in 0..sides {
            let q = [
                point(i, j),
                point(i + 1, j),
                point(i + 1, j + 1),
                point(i, j + 1),
            ];
            for k in [0, 1, 2, 0, 2, 3] {
                out.push(LitVertex {
                    position: (q[k] * 0.5).to_array(),
                    normal: q[k].to_array(),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bed_has_a_plate_grid_and_edges() {
        let bed = bed(
            Vec3::new(235.0, 235.0, 250.0),
            10.0,
            [0.5; 4],
            [0.3; 4],
            [0.4; 4],
        );
        assert_eq!(bed.plate.len(), 6);
        // 24 lines each way (0…230 in tens; 235 isn't a multiple) plus 8 edges.
        assert_eq!(bed.lines.len(), (24 + 24 + 8) * 2);
    }

    #[test]
    fn handle_shapes_are_triangle_lists_of_unit_size() {
        for shape in [arrow(), ring(), sphere()] {
            assert_eq!(shape.len() % 3, 0);
            assert!(
                shape
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.abs() <= 1.02))
            );
        }
    }
}
