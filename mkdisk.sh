#!/bin/sh
# Builds disk.img, the ext2 root disk, from rootfs/. Needs e2fsprogs.
set -e
cd "$(dirname "$0")"
mke2fs -q -F -t ext2 -d rootfs disk.img 4M
