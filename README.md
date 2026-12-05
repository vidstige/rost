# rost

A minimal operating system for x86_64 PCs, written in Rust with no
dependencies outside the standard library. The kernel is a UEFI
application: it takes memory and the display from the firmware, then
runs one user process in ring 3, in its own address space, and serves it
files from an ext2 file system in the Linux partition of an NVMe drive,
or a SATA disk when there is no NVMe drive. Programs are ordinary Rust
programs using `std`, through a port of `std` to the kernel's system
calls. QEMU runs it with the same firmware interface and the same kind
of drive as a PC.

![rost booted in QEMU, running its shell](docs/screenshot.png)

## Layout

- `kernel/` is the kernel: UEFI boot, memory, processes, system calls
  and files. `kernel/src/arch/` holds what is specific to x86_64, kept
  apart so another architecture can join it, and `kernel/src/drivers/`
  the device drivers: PCI, NVMe, AHCI for SATA, xHCI USB and UEFI's
  GOP, which hands over the display as a framebuffer. The kernel
  console draws on it, in Terminus Font from `kernel/fonts/`, and writes
  on the serial port. It reads lines typed on USB keyboards, with a
  Swedish layout.
  `kernel/ext2/` and `kernel/freelist/` are `no_std` crates it builds
  on, free of hardware so they are tested on the host.
- `std/` is the port of `std` to `target_os = "rost"`, and the target
  spec programs are built for.
- `apps/` holds the programs. `init` is the first and only process, a
  small shell with `ls` and `cat`.
- `image/` builds the images rost boots from: the root disk, with the
  files in `image/rootfs/` besides the apps, and in `image/pc/` the USB
  stick that installs rost on a PC. `image/run.sh` boots the root disk
  in QEMU.

## Running

Needs `qemu-system-x86_64` with UEFI firmware (OVMF, or the edk2 files
Homebrew's QEMU ships; set `OVMF` to choose), and sfdisk and e2fsprogs to
build the root disk. KVM is used when available.

Build the `rost` toolchain once. It is a pinned nightly whose `std`
source carries the port, linked into rustup:

    ./std/toolchain.sh

Then build the apps, the root disk from `image/rootfs/` and the apps,
and boot:

    (cd apps && cargo build --release)
    ./image/mkdisk.sh
    cargo run

`image/run.sh` serves `target/esp` to the firmware as a FAT drive
holding the kernel as `EFI/BOOT/BOOTX64.EFI`, and attaches
`target/disk.img` as an NVMe drive, or as a SATA disk with `DRIVE=sata
cargo run`. The display opens in a window, and the serial port prints on
the terminal. Each boot bumps the count in `/boots` on the disk. Type in
the window; QEMU gives the guest a USB keyboard and mouse. When `init`
exits, or the kernel panics, the machine halts and leaves the screen to
be read.

## Running on a PC

A USB stick installs rost on a PC with UEFI firmware, such as an Intel
NUC, which then boots it from its NVMe drive or SATA SSD. Secure Boot
must be off, and SATA must be in AHCI mode, not RAID. After building the
apps and the root disk as above, build the stick's image on Linux, with
xorriso, mkfs.fat, mtools and curl:

    cargo build --release
    ./image/pc/mksetup.sh  # target/rost-setup.iso: Alpine, rost, setup.sh

Write it to a stick with balenaEtcher, or with `dd`; on macOS, after
`diskutil unmountDisk /dev/diskN`:

    sudo dd if=target/rost-setup.iso of=/dev/rdiskN bs=4m

Boot the PC from the stick (F10 on a NUC), log in as `root` and run
`sh /media/*/rost/setup.sh`. It finds the PC's drive, NVMe or SATA,
or asks for it to be named when there are several. Then it asks, erases
the drive and writes the root disk, and the kernel to an EFI system
partition, where the firmware looks for `EFI/BOOT/BOOTX64.EFI`. Remove
the stick and reboot into rost.

## Testing

    cargo test -p ext2 -p freelist --target host-tuple

The ext2 tests read `kernel/ext2/fixture.img`, which
`kernel/ext2/fixture.sh` rebuilds.
