# rost

A minimal operating system kernel in Rust for the QEMU `virt` machine on
aarch64. Built with stable Rust and no dependencies: a small assembly entry
sets up the stack and jumps into the kernel, which talks to the PL011
serial port, reads and writes an ext2 root disk over virtio-blk and powers
off through PSCI.

The ext2 code is its own `no_std` crate in `ext2/`, free of hardware, so
it is tested on the host.

## Running

Needs `qemu-system-aarch64`, and e2fsprogs to build the root disk from
`rootfs/`. The toolchain and target are installed automatically from
`rust-toolchain.toml`.

    ./mkdisk.sh
    cargo run

Output appears on the terminal and QEMU exits when the kernel powers off.
Each boot bumps the count in `/boots` on the disk. Quit a hung kernel with
`Ctrl-A X`.

## Testing

    cargo test -p ext2 --target host-tuple

The tests read `ext2/fixture.img`, which `ext2/fixture.sh` rebuilds.
