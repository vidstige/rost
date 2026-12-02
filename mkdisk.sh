#!/bin/sh
# Builds disk.img, the ext2 root disk: rootfs/ plus the apps, built
# beforehand with cargo build --release in apps/. Needs e2fsprogs.
set -e
cd "$(dirname "$0")"
root=$(mktemp -d)
cp -R rootfs/. "$root"
mkdir "$root/bin"
cp apps/target/aarch64-unknown-rost/release/init "$root/bin"
mke2fs -q -F -t ext2 -d "$root" disk.img 8M
rm -r "$root"
