// SPDX-License-Identifier: MPL-2.0
//! ViewportKit's one native library (VK-14): links every crate that exports to Swift (and,
//! later, Kotlin) into one static library, `ViewportKitFFI.xcframework`, so an app carries
//! one copy of Rust's std and allocator however many of ViewportKit's parts it uses.
//!
//! Nothing is defined here. Each crate keeps its own exports: UniFFI's scaffolding (its
//! symbols are prefixed with the crate's namespace, so crates don't collide) or a C ABI with a
//! cbindgen header. The `pub use` lines keep each crate, and its `#[no_mangle]` exports, in the
//! library. A crate that adds exports adds a feature and a line here.

#[cfg(feature = "formats")]
pub use viewportkit_formats_ffi;
#[cfg(feature = "generators")]
pub use viewportkit_generators_ffi;
#[cfg(feature = "render")]
pub use viewportkit_render;
