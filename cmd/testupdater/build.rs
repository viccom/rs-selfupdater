fn main() {
    // Allow version override at build time via SELFUPDATER_VERSION env var.
    // Falls back to CARGO_PKG_VERSION.
    println!("cargo:rerun-if-env-changed=SELFUPDATER_VERSION");
}
