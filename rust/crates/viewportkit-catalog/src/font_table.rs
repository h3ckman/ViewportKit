// SPDX-License-Identifier: MPL-2.0
//! The process-wide font table: the bundled fonts and any the host registers.

use std::sync::{OnceLock, RwLock};

use viewportkit_text::{FontInfo, FontTable, TextError};

fn table() -> &'static RwLock<FontTable> {
    static TABLE: OnceLock<RwLock<FontTable>> = OnceLock::new();
    TABLE.get_or_init(|| RwLock::new(FontTable::new()))
}

/// Runs `f` with the font table, read-locked. A panic in another holder doesn't poison it: the
/// table only ever gains whole fonts.
pub fn with_fonts<T>(f: impl FnOnce(&FontTable) -> T) -> T {
    let guard = table().read().unwrap_or_else(|e| e.into_inner());
    f(&guard)
}

/// Every font: the bundled ones in picker order, then the registered ones in the order they came.
pub fn fonts() -> Vec<FontInfo> {
    with_fonts(FontTable::list)
}

/// Adds a font file (TrueType or OpenType) under `id`, such as one of the device's own fonts, so
/// a text generator's `font` setting can name it. The id must be new and not empty, and the font
/// must have outlines and a character map.
pub fn register_font(id: &str, bytes: Vec<u8>) -> Result<FontInfo, TextError> {
    let mut guard = table().write().unwrap_or_else(|e| e.into_inner());
    guard.register(id, bytes)
}
