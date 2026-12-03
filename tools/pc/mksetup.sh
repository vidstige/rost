#!/bin/sh
# Builds target/rost-setup.iso, for a USB stick: Alpine Linux with
# disk.img and setup.sh added under /rost, to put rost's root disk on a
# PC's NVMe drive. Needs curl, xorriso and target/disk.img from
# mkdisk.sh.
set -e
cd "$(dirname "$0")/../.."
alpine=alpine-standard-3.24.4-x86_64.iso
sha256=92e3e4e4c6b8e265a889278de2a633c0f1456ca52820952666ecb395c3d23582
url=https://dl-cdn.alpinelinux.org/alpine/v3.24/releases/x86_64/$alpine
mkdir -p target
[ -f target/$alpine ] || curl -fsSo target/$alpine $url
echo "$sha256  target/$alpine" | sha256sum -c --quiet
rm -f target/rost-setup.iso
xorriso -indev target/$alpine -outdev target/rost-setup.iso \
    -map target/disk.img /rost/disk.img -map tools/pc/setup.sh /rost/setup.sh \
    -boot_image any replay 2>/dev/null
