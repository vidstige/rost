#!/bin/sh
# Builds target/rost-setup.iso, for a USB stick: Alpine Linux with
# setup.sh, the root disk and an EFI system partition holding the kernel
# added under /rost, to install rost on a PC's NVMe drive. Takes the
# kernel built with cargo build --release unless given another. Needs
# curl, xorriso, mkfs.fat, mtools and target/disk.img from mkdisk.sh.
set -e
cd "$(dirname "$0")/../.."
efi=${1:-target/x86_64-unknown-uefi/release/rost.efi}
alpine=alpine-standard-3.24.4-x86_64.iso
sha256=92e3e4e4c6b8e265a889278de2a633c0f1456ca52820952666ecb395c3d23582
url=https://dl-cdn.alpinelinux.org/alpine/v3.24/releases/x86_64/$alpine
mkdir -p target
[ -f target/$alpine ] || curl -fsSo target/$alpine $url
echo "$sha256  target/$alpine" | sha256sum -c --quiet
esp=target/esp.img
rm -f $esp target/rost-setup.iso
# Alpine's ISO has no tools to make a FAT file system, so it is made here.
mkfs.fat -F 32 -n ROST -C $esp $((62 * 1024)) >/dev/null
mmd -i $esp ::/EFI ::/EFI/BOOT
mcopy -i $esp "$efi" ::/EFI/BOOT/BOOTX64.EFI
xorriso -indev target/$alpine -outdev target/rost-setup.iso \
    -map target/disk.img /rost/disk.img -map $esp /rost/esp.img \
    -map image/pc/setup.sh /rost/setup.sh \
    -boot_image any replay 2>/dev/null
rm $esp
