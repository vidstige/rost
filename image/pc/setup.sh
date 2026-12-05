#!/bin/sh
# Runs on Alpine Linux booted from rost-setup.iso: erases a drive, NVMe
# or SATA, and installs rost on it: the root disk, then an EFI system
# partition after it, where the firmware finds the kernel as
# EFI/BOOT/BOOTX64.EFI. The drive is the one named, else the only one
# besides the stick this runs from.
set -e
here=$(dirname "$0")
stick=$(df -P "$here" | awk 'NR == 2 { sub("/dev/", "", $1); print $1 }')
if [ -e /sys/class/block/$stick/partition ]; then
    stick=$(basename "$(readlink -f /sys/class/block/$stick/..)")
fi
drives=$(cd /sys/block && ls -d nvme*n* sd* 2>/dev/null | grep -vx "$stick" || true)
disk=${1:-/dev/$drives}
name=${disk#/dev/}
if [ ! -b "$disk" ]; then
    echo "Drives found:" $drives
    echo "Name the one to erase: sh $0 /dev/..."
    exit 1
fi
sector=$(cat /sys/block/$name/queue/logical_block_size)
if [ "$sector" != 512 ]; then
    echo "$disk has $sector-byte sectors, and rost reads only 512-byte ones."
    exit 1
fi
read -r model < /sys/block/$name/device/model
gib=$(($(cat /sys/block/$name/size) / 2048 / 1024))
echo "This erases everything on $disk, $model, $gib GiB."
printf "Type yes to go on: "
read -r answer
[ "$answer" = yes ] || exit 1
apk add --quiet sfdisk
dd if="$here/disk.img" of="$disk" bs=1M conv=fsync 2>/dev/null
# The image ends before the drive does, and so does its backup table,
# which sfdisk warns of while moving it.
sfdisk --quiet --relocate gpt-bak-std "$disk" 2>/dev/null
echo "size=62M, type=c12a7328-f81f-11d2-ba4b-00a0c93ec93b" |
    sfdisk --quiet --append "$disk"
case $name in *[0-9]) esp=${disk}p2 ;; *) esp=${disk}2 ;; esac
mdev -s
dd if="$here/esp.img" of="$esp" bs=1M conv=fsync 2>/dev/null
sync
echo "Done. Remove the stick and reboot into rost."
