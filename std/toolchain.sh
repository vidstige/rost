#!/bin/sh
# Builds the rustup toolchain "rost": a pinned nightly whose std source
# knows target_os = "rost". Apps build std from it with -Zbuild-std.
set -e
cd "$(dirname "$0")"
nightly=nightly-2026-12-01
rustup toolchain install $nightly --profile minimal --component rust-src
dst=$(pwd)/../target/rost-toolchain
rm -rf "$dst"
# Clone, not symlink: rustc finds its sysroot, and so std's source,
# relative to its own files.
cp -Rc "$(rustc +$nightly --print sysroot)" "$dst"
library="$dst/lib/rustlib/src/rust/library"
cp -R sys/. "$library/std/src/sys/"
patch -s -d "$library" -p1 < dispatch.patch
rustup toolchain link rost "$dst"
