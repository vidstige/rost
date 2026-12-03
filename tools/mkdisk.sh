#!/bin/sh
# Builds disk.img, the root disk: a GPT with one Linux partition holding
# an ext2 file system of rootfs/ plus the apps, built beforehand with
# cargo build --release in apps/. Needs sfdisk and e2fsprogs.
set -e
cd "$(dirname "$0")/.."
root=$(mktemp -d)
cp -R rootfs/. "$root"
mkdir "$root/bin"
cp apps/target/x86_64-unknown-rost/release/init "$root/bin"
rm -f disk.img
truncate -s 10M disk.img
sfdisk -q disk.img <<END
label: gpt
start=2048, size=8M, type=0fc63daf-8483-4772-8e79-3d69d8477de4
END
mke2fs -q -F -t ext2 -d "$root" -E offset=$((2048 * 512)) disk.img 8M
rm -r "$root"
