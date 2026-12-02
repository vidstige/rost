#!/bin/sh
# Runs on Alpine Linux booted from rost-setup.iso: erases an NVMe drive,
# /dev/nvme0n1 unless another is named, and writes rost's root disk to it.
set -e
here=$(dirname "$0")
disk=${1:-/dev/nvme0n1}
name=${disk#/dev/}
if [ ! -b "$disk" ]; then
    echo "No drive $disk. Name the one to erase: sh $0 /dev/..."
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
sync
echo "Done. Boot rost-boot.img next."
