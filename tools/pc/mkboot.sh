#!/bin/sh
# Builds target/rost-boot.img, for a USB stick: a GPT with an EFI system
# partition holding the kernel, which the firmware boots. Takes the
# kernel built with cargo build --release unless given another. Needs
# sfdisk, mkfs.fat and mtools.
set -e
cd "$(dirname "$0")/../.."
efi=${1:-target/x86_64-unknown-uefi/release/rost.efi}
image=target/rost-boot.img
part=target/esp.img
rm -f $image $part
mkfs.fat -F 32 -n ROST -C $part $((62 * 1024)) >/dev/null
mmd -i $part ::/EFI ::/EFI/BOOT
mcopy -i $part "$efi" ::/EFI/BOOT/BOOTX64.EFI
truncate -s 64M $image
sfdisk -q $image <<END
label: gpt
start=1M, size=62M, type=c12a7328-f81f-11d2-ba4b-00a0c93ec93b
END
dd if=$part of=$image bs=1M seek=1 conv=notrunc status=none
rm $part
