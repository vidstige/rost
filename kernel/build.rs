//! Stamps the kernel with the commit it is built from, so a PC's screen
//! shows which kernel booted.

use std::process::Command;

fn main() {
    let describe = Command::new("git").args(["describe", "--always", "--dirty"]).output();
    let commit = describe.ok().filter(|o| o.status.success()).map(|o| o.stdout);
    let commit = commit.map(|c| String::from_utf8_lossy(&c).trim().to_string());
    println!("cargo:rustc-env=ROST_COMMIT={}", commit.as_deref().unwrap_or("unknown"));
    for path in ["../.git/HEAD", "../.git/index", "src"] {
        println!("cargo:rerun-if-changed={path}");
    }
}
