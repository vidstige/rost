#!/bin/sh
# Builds target/disk.img, the root disk: a GPT with one Linux partition
# holding an ext2 file system of image/rootfs/ plus the apps, built
# beforehand with cargo build --release in apps/. Needs sfdisk and
# e2fsprogs.
set -e
cd "$(dirname "$0")/.."
root=$(mktemp -d)
cp -R image/rootfs/. "$root"
mkdir "$root/bin"
cp apps/target/x86_64-unknown-rost/release/init "$root/bin"
disk=target/disk.img
mkdir -p target
rm -f $disk
truncate -s 10M $disk
sfdisk -q $disk <<END
label: gpt
start=2048, size=8M, type=0fc63daf-8483-4772-8e79-3d69d8477de4
END
mke2fs -q -F -t ext2 -d "$root" -E offset=$((2048 * 512)) $disk 8M
rm -r "$root"
