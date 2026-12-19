// SPDX-License-Identifier: MPL-2.0
//! The generators the core ships, and the font table the text generators read.
//!
//! - [`registry`] holds every shipped generator: `text-keychain` (Name Keychain) and
//!   `name-plate` (Name Plate). Their manifests are committed in `manifests/<id>.json`, and a
//!   test fails when the code and the files drift apart.
//! - [`fonts`] and [`register_font`] are the process-wide font table: the bundled fonts, plus any
//!   the host adds (the device's own fonts). A text generator's `font` setting names an id in it.
//!
//! ```
//! use viewportkit_catalog::registry;
//! use viewportkit_generators::Context;
//!
//! let built = registry()
//!     .build("text-keychain", &serde_json::json!({"text": "Mia"}), &Context::default())
//!     .unwrap();
//! let stats = built.parts.stats();
//! assert!(stats.watertight);
//! assert_eq!(stats.pieces, 1);
//! ```
#![forbid(unsafe_code)]

mod font_table;
mod keychain;
mod name_plate;
mod text;

pub use font_table::{fonts, register_font, with_fonts};
pub use keychain::{Keychain, RingSide};
pub use name_plate::{NamePlate, PlateShape, TextStyle};
pub use text::{min_stroke, plate_outline};
pub use viewportkit_text::{FontInfo, TextError};

use viewportkit_generators::Registry;

/// Every shipped generator, in shelf order.
pub fn registry() -> Registry {
    let mut registry = Registry::new();
    // Distinct ids in a fresh registry: these can't collide.
    let _ = registry.register::<Keychain>();
    let _ = registry.register::<NamePlate>();
    registry
}
