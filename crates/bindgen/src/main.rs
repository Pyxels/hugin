//! Generates the Kotlin bindings of `hugin-bridge` (android/build-rust.sh). Not part of the app.

fn main() {
    uniffi::uniffi_bindgen_main()
}
