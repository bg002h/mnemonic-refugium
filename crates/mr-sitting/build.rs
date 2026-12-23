//! Build the Linux camera adapter against the kernel headers of the target.
fn main() {
    println!("cargo:rerun-if-changed=src/camera.c");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        cc::Build::new()
            .file("src/camera.c")
            .compile("sitting_camera");
    }
}
