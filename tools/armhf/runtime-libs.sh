#!/usr/bin/env bash
# Stage the shared libraries the package ships and the firmware lacks: the
# toolchain's C++ runtime and the fontconfig chain.
#
#   runtime-libs.sh <lib-dir> [binary]
#
# Runs where the Miyoo toolchain is ($TOOLCHAIN): inside the build image, or on a
# host that unpacked it (CI). Needs a network.
#
# $HOST_UID/$HOST_GID, when set, hand <lib-dir> back to its owner.
set -euxo pipefail

out=${1:?usage: runtime-libs.sh <lib-dir> [binary]}
bin=${2:-}
toolchain=${TOOLCHAIN:-/opt/miyoomini-toolchain}
tc=$toolchain/arm-linux-gnueabihf
mkdir -p "$out"
# Absolute: the extraction below runs in a temp dir.
out=$(cd "$out" && pwd)

# libgcc_s always: the binary links it dynamically.
cp -a "$tc/libc/lib/libgcc_s.so.1" "$out/"

# libstdc++ unless a given binary proves it unneeded: a stray older copy turns a
# regression to dynamic linking into a runtime failure.
needs_stdcxx=yes
if [ -n "$bin" ] && command -v arm-linux-gnueabihf-readelf >/dev/null; then
  arm-linux-gnueabihf-readelf -d "$bin" | grep -q 'NEEDED.*libstdc++' || needs_stdcxx=no
fi
if [ "$needs_stdcxx" = yes ]; then
  # Ends on a digit: skips the `-gdb.py` beside it.
  stdcxx=$(ls "$tc/lib"/libstdc++.so.6.[0-9]*[0-9])
  cp -a "$stdcxx" "$out/"
  # Copied under the soname: FAT32 has no links.
  cp -a "$stdcxx" "$out/libstdc++.so.6"
fi

# Debian buster: its glibc is within the floor.
pool=http://archive.debian.org/debian/pool/main
work=$(mktemp -d)
cd "$work"
curl --retry 5 -fsSLO "$pool/f/fontconfig/libfontconfig1_2.13.1-2_armhf.deb"
curl --retry 5 -fsSLO "$pool/e/expat/libexpat1_2.2.6-2+deb10u4_armhf.deb"
curl --retry 5 -fsSLO "$pool/u/util-linux/libuuid1_2.33.1-0.1_armhf.deb"
for f in *.deb; do dpkg -x "$f" "$work/fc"; done
# By name: the packages also carry an unused wide-character expat.
for name in libfontconfig.so.1 libexpat.so.1 libuuid.so.1; do
  real=$(readlink -f "$(find "$work/fc" -name "$name" | head -1)")
  cp -a "$real" "$out/"
  cp -a "$real" "$out/$name"
done
rm -rf "$work"

# Strips the toolchain runtime's debug info; regular files only, as strip turns
# a symlink into a copy.
find "$out" -maxdepth 1 -type f -name '*.so*' \
  -exec "$toolchain/bin/arm-linux-gnueabihf-strip" {} +

[ -z "${HOST_UID:-}" ] || chown -R "$HOST_UID:${HOST_GID:-$HOST_UID}" "$out"
