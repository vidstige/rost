//! The first process: greets, counts boots in /boots, and runs a small
//! shell on the keyboard until input ends or `exit`.

use std::fs;
use std::io::{self, Write};

const BOOTS: &str = "/boots";
const HELP: &str = "ls [dir], cat file, help, exit";

/// Bumps the boot count kept on disk and returns it.
fn count_boot() -> io::Result<u32> {
    let previous = fs::read_to_string(BOOTS).ok();
    let boots = previous.and_then(|s| s.trim().parse().ok()).unwrap_or(0) + 1;
    fs::write(BOOTS, format!("{boots}\n"))?;
    Ok(boots)
}

fn run(line: &str) -> io::Result<()> {
    let mut words = line.split_whitespace();
    match (words.next(), words.next()) {
        (Some("ls"), dir) => {
            for entry in fs::read_dir(dir.unwrap_or("/"))? {
                println!("{}", entry?.file_name().display());
            }
        }
        (Some("cat"), Some(path)) => print!("{}", fs::read_to_string(path)?),
        (Some("help"), _) => println!("{HELP}"),
        (Some(command), _) => println!("{command}: unknown, try {HELP}"),
        (None, _) => {}
    }
    Ok(())
}

fn main() -> io::Result<()> {
    print!("{}", fs::read_to_string("/hello.txt")?);
    println!("boot number {}", count_boot()?);
    let mut lines = io::stdin().lines();
    loop {
        print!("> ");
        io::stdout().flush()?;
        let Some(line) = lines.next() else { break };
        let line = line?;
        if line.trim() == "exit" {
            break;
        }
        if let Err(e) = run(&line) {
            println!("{e}");
        }
    }
    Ok(())
}
