#!/bin/sh
# Boots a kernel .efi in QEMU under UEFI firmware, from a directory served
# as a FAT drive, with target/disk.img as an NVMe drive, or a SATA disk
# with DRIVE=sata, and a USB keyboard and mouse. Cargo's runner; further
# arguments go to QEMU. Set OVMF to pick the firmware.
set -e
cd "$(dirname "$0")/.."
efi=$1
shift
esp=target/esp
mkdir -p $esp/EFI/BOOT
cp "$efi" $esp/EFI/BOOT/BOOTX64.EFI
for firmware in "$OVMF" /usr/share/ovmf/OVMF.fd \
    /opt/homebrew/share/qemu/edk2-x86_64-code.fd \
    /usr/local/share/qemu/edk2-x86_64-code.fd; do
    [ -f "$firmware" ] && break
done
# The FAT drive is a SATA disk too, after the root disk so that rost
# finds the root disk first.
case $DRIVE in
sata) drive="-device ide-hd,drive=disk,bus=ide.0" ;;
*) drive="-device nvme,serial=rost,drive=disk" ;;
esac
if [ -w /dev/kvm ]; then accel="-accel kvm -cpu host"; else accel="-cpu max"; fi
exec qemu-system-x86_64 -machine q35 -m 512M $accel \
    -drive if=pflash,format=raw,readonly=on,file="$firmware" \
    -drive format=raw,file=fat:rw:$esp,if=none,id=esp -device ide-hd,drive=esp,bus=ide.2 \
    -drive file=target/disk.img,if=none,id=disk,format=raw \
    $drive \
    -device qemu-xhci,id=usb -device usb-kbd,bus=usb.0 -device usb-mouse,bus=usb.0 \
    -serial stdio "$@"
