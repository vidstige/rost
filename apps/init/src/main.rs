//! The first process: shows the root directory and a greeting, and counts
//! boots in /boots.

use std::fs;
use std::io;

const BOOTS: &str = "/boots";

/// Bumps the boot count kept on disk and returns it.
fn count_boot() -> io::Result<u32> {
    let previous = fs::read_to_string(BOOTS).ok();
    let boots = previous.and_then(|s| s.trim().parse().ok()).unwrap_or(0) + 1;
    fs::write(BOOTS, format!("{boots}\n"))?;
    Ok(boots)
}

fn main() -> io::Result<()> {
    for entry in fs::read_dir("/")? {
        println!("  {}", entry?.file_name().display());
    }
    print!("{}", fs::read_to_string("/hello.txt")?);
    println!("boot number {}", count_boot()?);
    Ok(())
}
