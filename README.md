# rost

A minimal operating system for the QEMU `virt` machine on aarch64,
written in Rust with no dependencies outside the standard library. The
kernel runs one user process at EL0, in its own address space, and
serves it files from an ext2 root disk over virtio-blk. Programs are
ordinary Rust programs using `std`, through a port of `std` to the
kernel's system calls.

- `src/` is the kernel: boot, MMU, exceptions, the virtio-blk driver,
  processes and system calls.
- `ext2/` and `freelist/` are `no_std` crates the kernel builds on, free
  of hardware so they are tested on the host.
- `std/` is the port of `std` to `target_os = "rost"`, and the target
  spec programs are built for.
- `apps/` holds the programs. `init` is the first and only process.

## Running

Needs `qemu-system-aarch64`, and e2fsprogs to build the root disk.

Build the `rost` toolchain once. It is a pinned nightly whose `std`
source carries the port, linked into rustup:

    ./std/toolchain.sh

Then build the apps, the root disk from `rootfs/` and the apps, and boot:

    (cd apps && cargo build --release)
    ./mkdisk.sh
    cargo run

Output appears on the terminal and QEMU exits when `init` does. Each
boot bumps the count in `/boots` on the disk. Quit a hung kernel with
`Ctrl-A X`.

## Testing

    cargo test -p ext2 -p freelist --target host-tuple

The ext2 tests read `ext2/fixture.img`, which `ext2/fixture.sh`
rebuilds.
