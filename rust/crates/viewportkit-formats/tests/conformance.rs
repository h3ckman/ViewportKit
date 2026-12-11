// SPDX-License-Identifier: MPL-2.0
//! Runs `spec/formats/expected.json`, the conformance suite every ViewportKit reader passes
//! (Swift's ViewportKitFormatsTests runs the same file).
use std::path::{Path, PathBuf};

use serde_json::Value;
use viewportkit_formats::{Format, FormatError, Mesh, ReadOptions, Resources, Unit, UpAxis, read};

fn spec() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../spec/formats")
}

struct Folder(PathBuf);

impl Resources for Folder {
    fn load(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(name)).ok()
    }
}

fn unit_name(unit: Unit) -> &'static str {
    match unit {
        Unit::Micrometers => "micrometers",
        Unit::Millimeters => "millimeters",
        Unit::Centimeters => "centimeters",
        Unit::Meters => "meters",
        Unit::Inches => "inches",
        Unit::Feet => "feet",
    }
}

fn volume(mesh: &Mesh) -> f64 {
    let mut total = 0.0f64;
    for part in &mesh.parts {
        for t in part.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| part.positions[i as usize].map(f64::from));
            total += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0;
        }
    }
    total
}

fn floats(value: &Value) -> Vec<f32> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() as f32)
        .collect()
}

fn near(a: &[f32], b: &[f32], tolerance: f32) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tolerance)
}

#[test]
fn conformance_suite() {
    let suite: Value =
        serde_json::from_slice(&std::fs::read(spec().join("expected.json")).unwrap()).unwrap();
    let mut failures = Vec::new();
    for case in suite["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let (mut data, format) = match case["file"].as_str() {
            Some(file) => (
                std::fs::read(spec().join("fixtures").join(file)).unwrap(),
                Format::from_extension(Path::new(file).extension().unwrap().to_str().unwrap())
                    .unwrap(),
            ),
            None => (
                case["bytes"].as_str().unwrap().as_bytes().to_vec(),
                Format::from_extension(case["format"].as_str().unwrap()).unwrap(),
            ),
        };
        if let Some(cut) = case["truncate"].as_u64() {
            data.truncate(data.len() - cut as usize);
        }
        let mut options = ReadOptions::default();
        if let Some(o) = case.get("options") {
            options.unit = o["unit"].as_str().map(|u| match u {
                "inches" => Unit::Inches,
                "meters" => Unit::Meters,
                "centimeters" => Unit::Centimeters,
                _ => Unit::Millimeters,
            });
            options.up_axis = o["upAxis"]
                .as_str()
                .map(|a| if a == "y" { UpAxis::Y } else { UpAxis::Z });
            if let Some(max) = o["maximumTriangles"].as_u64() {
                options.maximum_triangles = max;
            }
        }
        let resources = Folder(spec().join("fixtures"));
        let none = viewportkit_formats::NoResources;
        let result = read(
            &data,
            format,
            &options,
            if case["noResources"].as_bool() == Some(true) {
                &none
            } else {
                &resources
            },
        );
        let mut check = |ok: bool, what: &str| {
            if !ok {
                failures.push(format!("{name}: {what}"));
            }
        };
        if let Some(error) = case["error"].as_str() {
            let matches = matches!(
                (&result, error),
                (Err(FormatError::TooLarge(_)), "tooLarge")
                    | (Err(FormatError::Malformed(_)), "malformed")
                    | (Err(FormatError::Empty), "empty")
            );
            check(matches, &format!("expected {error}, got {result:?}"));
            continue;
        }
        let mesh = match result {
            Ok(mesh) => mesh,
            Err(e) => {
                check(false, &format!("failed: {e}"));
                continue;
            }
        };
        let expect = &case["expect"];
        if let Some(unit) = expect["unit"].as_str() {
            check(unit_name(mesh.source_unit) == unit, "unit");
        }
        if let Some(n) = expect["triangles"].as_u64() {
            check(
                mesh.triangle_count() as u64 == n,
                &format!("triangles {}", mesh.triangle_count()),
            );
        }
        if let Some(n) = expect["parts"].as_u64() {
            check(mesh.parts.len() as u64 == n, "parts");
        }
        if let Some(n) = expect["vertices"].as_u64() {
            check(mesh.parts[0].positions.len() as u64 == n, "vertices");
        }
        if let Some(names) = expect["names"].as_array() {
            let got: Vec<Option<&str>> = mesh.parts.iter().map(|p| p.name.as_deref()).collect();
            let want: Vec<Option<&str>> = names.iter().map(Value::as_str).collect();
            check(got == want, &format!("names {got:?}"));
        }
        let (lo, hi) = mesh.bounds().unwrap();
        if let Some(min) = expect.get("min") {
            check(near(&lo, &floats(min), 0.01), &format!("min {lo:?}"));
        }
        if let Some(max) = expect.get("max") {
            check(near(&hi, &floats(max), 0.01), &format!("max {hi:?}"));
        }
        if let Some(v) = expect["volume"].as_f64() {
            let got = volume(&mesh);
            check((got - v).abs() <= v * 0.001, &format!("volume {got}"));
        }
        if let Some(n) = expect.get("firstNormal") {
            let normal = mesh.parts[0]
                .normals
                .as_ref()
                .map(|n| n[0])
                .unwrap_or_default();
            check(near(&normal, &floats(n), 0.001), "first normal");
        }
        if let Some(c) = expect.get("firstVertexColor") {
            let color = mesh.parts[0]
                .colors
                .as_ref()
                .map(|c| c[0])
                .unwrap_or_default();
            check(
                near(&color, &floats(c), 0.001),
                &format!("first vertex colour {color:?}"),
            );
        }
        if let Some(colors) = expect["partColors"].as_array() {
            for (part, want) in mesh.parts.iter().zip(colors) {
                let ok = match (part.color, want.is_null()) {
                    (None, true) => true,
                    (Some(c), false) => near(&c, &floats(want), 0.001),
                    _ => false,
                };
                check(ok, &format!("part colour {:?}", part.color));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
