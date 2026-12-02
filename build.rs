fn main() {
    if std::env::var("CARGO_CFG_TARGET_ARCH").unwrap() != "aarch64" {
        return;
    }
    let dir = env!("CARGO_MANIFEST_DIR");
    println!("cargo:rustc-link-arg=-T{dir}/kernel.ld");
    println!("cargo:rerun-if-changed=kernel.ld");
}
