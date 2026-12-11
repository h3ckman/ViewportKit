// SPDX-License-Identifier: MPL-2.0
//! Generates the Swift (and later Kotlin) bindings: `scripts/build-formats.sh` runs it.
fn main() {
    uniffi::uniffi_bindgen_main()
}
