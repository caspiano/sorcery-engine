//! `strip = true` also drops the section that tells wasm-bindgen which WASM
//! features the build uses. Keep it, or wasm-bindgen emits fallback glue.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo::rustc-link-arg-cdylib=--keep-section=target_features");
    }
}
