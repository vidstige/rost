# rost

A minimal operating system kernel in Rust for the QEMU `virt` machine on
aarch64. Built with stable Rust and no dependencies: a small assembly entry
sets up the stack and jumps into the kernel, which talks to the PL011
serial port and powers off through PSCI.

## Running

Needs `qemu-system-aarch64` on the path. The toolchain and target are
installed automatically from `rust-toolchain.toml`.

    cargo run

Output appears on the terminal and QEMU exits when the kernel powers off.
Quit a hung kernel with `Ctrl-A X`.
