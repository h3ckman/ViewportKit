// SPDX-License-Identifier: MPL-2.0
//! ViewportKit's renderer on wgpu: meshes on a plate with simple lighting, the bed and its
//! grid, handles, and picking by drawing object ids.
//!
//! - [`Context`]: the device and the pipelines, shared by every view.
//! - [`Scene`]: what's drawn: objects (a mesh, a transform, a colour, flags), the bed, the
//!   handles of the selected object.
//! - [`Target`]: where frames go: a `CAMetalLayer` (or another window surface) or an
//!   offscreen texture that can be read back.
//!
//! The camera isn't here: every frame takes the view and projection matrices of the
//! platform's camera (ViewportKit's `ViewportCamera` on Apple), so gestures stay native.
//! The C ABI (`include/viewportkit_render.h`) wraps these for Swift and Kotlin.

mod geometry;
mod gpu;

pub use gpu::{Context, Error, FrameInput, HandleShape, Pick, Scene, Target};

pub mod ffi;

/// The WGSL source of every pipeline.
pub const SHADER_SOURCE: &str = include_str!("../shaders/plate.wgsl");

/// Object flags (`Scene::set_object`).
pub mod flags {
    pub const SELECTED: u32 = 1;
    pub const HOVERED: u32 = 2;
    pub const HIDDEN: u32 = 4;
}
