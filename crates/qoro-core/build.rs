fn main() {
    // Ensure Android cdylib exports a proper DT_SONAME ("libqoro_core.so") so
    // dependent native libraries (libqoro_oboe.so) never embed an absolute host path.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libqoro_core.so");
    }
}
