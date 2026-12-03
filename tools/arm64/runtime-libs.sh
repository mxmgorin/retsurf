#!/usr/bin/env bash
# Stage the fontconfig chain for firmware that ships none.
#
#   runtime-libs.sh <lib-dir>
#
# The launcher adds <lib-dir> to the search path only when the loader reports a
# missing library. Debian buster: its glibc is within the floor, its libraries
# stripped.
set -euxo pipefail

out=${1:?usage: runtime-libs.sh <lib-dir>}
mkdir -p "$out"
# Absolute: the extraction below runs in a temp dir.
out=$(cd "$out" && pwd)

pool=http://archive.debian.org/debian/pool/main
work=$(mktemp -d)
cd "$work"
curl --retry 5 -fsSLO "$pool/f/fontconfig/libfontconfig1_2.13.1-2_arm64.deb"
curl --retry 5 -fsSLO "$pool/e/expat/libexpat1_2.2.6-2+deb10u4_arm64.deb"
curl --retry 5 -fsSLO "$pool/u/util-linux/libuuid1_2.33.1-0.1_arm64.deb"
# `ar`: packaging also runs on non-Debian hosts.
mkdir -p "$work/x"
for f in *.deb; do
  ar x "$f"
  tar -xf data.tar.* -C "$work/x"
  rm -f data.tar.* control.tar.* debian-binary
done

# By name: the packages also carry an unused wide-character expat.
for name in libfontconfig.so.1 libexpat.so.1 libuuid.so.1; do
  real=$(readlink -f "$(find "$work/x" -name "$name" | head -1)")
  cp -a "$real" "$out/"
  # Copied under the soname: FAT32 has no links.
  cp -a "$real" "$out/$name"
done
cd /
rm -rf "$work"

ls -la "$out"
