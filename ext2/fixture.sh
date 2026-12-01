#!/bin/sh
# Rebuilds fixture.img, the ext2 image the tests read. Needs e2fsprogs.
set -e
cd "$(dirname "$0")"
root=$(mktemp -d)
printf 'hello from ext2\n' > "$root/hello.txt"
mkdir "$root/docs"
# 300 KiB of i % 251, large enough to need double indirect blocks.
python3 -c 'import sys; sys.stdout.buffer.write(bytes(i % 251 for i in range(300 * 1024)))' \
    > "$root/docs/big.bin"
mke2fs -q -F -t ext2 -b 1024 -d "$root" fixture.img 1M
rm -r "$root"
