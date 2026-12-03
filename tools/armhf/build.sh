#!/usr/bin/env bash
# Cross-build the Miyoo Mini binary as CI does and print its path.
#
#   tools/armhf/build.sh [cargo args...]
#
# Caches live outside the repo: container-root files stay out of host builds.
# RETSURF_ARM_LTO=thin links in less RAM for a slower binary; RETSURF_ARM_OPT
# sets the opt-level. Defaults match CI.
set -euo pipefail

target=armv7-unknown-linux-gnueabihf
libdir=arm-linux-gnueabihf

image=retsurf-armhf-cross
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
cache=${RETSURF_ARM_CACHE:-$HOME/.cache/retsurf-armhf}
# The glibc floor: the oldest targeted userland (OnionOS).
floor=$(cat "$here/glibc-floor")

mkdir -p "$cache/target" "$cache/cargo"
# --network host: the default bridge is not always routed out.
docker build -q -t "$image" --network host -f "$here/Dockerfile" "$here" >/dev/null

# A local Servo checkout for a device build of an unpushed fix, mounted at the
# path a Cargo.toml `[patch]` names.
servo_mount=()
if [ -n "${RETSURF_SERVO_SRC:-}" ]; then
  src=$(cd "$RETSURF_SERVO_SRC" && pwd)
  servo_mount=(-v "$src":"$src")
fi

# --network host: the default bridge is not always routed out.
# Script via a quoted heredoc on stdin: an apostrophe in it cannot end it early.
docker run --rm -i --network host \
  -v "$repo":/repo \
  "${servo_mount[@]}" \
  -v "$cache/target":/target \
  -v "$cache/cargo":/cargo \
  -e CARGO_TARGET_DIR=/target -e CARGO_HOME=/cargo -e RUSTUP_HOME=/cargo \
  -e "TARGET=$target" -e "LIBDIR=$libdir" -e "FLOOR=$floor" \
  -e "LTO=${RETSURF_ARM_LTO:-fat}" -e "OPT=${RETSURF_ARM_OPT:-s}" \
  -e "HOST_UID=$(id -u)" -e "HOST_GID=$(id -g)" \
  -e "CARGO_ARGS=$*" \
  "$image" bash -euxs <<'CONTAINER'
    # /opt/cc-shims first: same-named compiler wrappers that add the A7's FPU.
    # The Miyoo toolchain's bin dir stays off PATH: its older binutils would
    # shadow the cross ones.
    export PATH="/cargo/bin:/opt/cc-shims:$PATH"
    command -v cargo >/dev/null || curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --no-modify-path --default-toolchain none
    # build.rs reads git for the About screen; the mounted repo has another owner.
    git config --global --add safe.directory /repo
    cd /repo
    rustup target add "$TARGET"

    tc=/opt/miyoomini-toolchain
    sys=$tc/arm-linux-gnueabihf/libc
    export CC_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-gcc-10
    export CXX_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-g++-10
    export AR_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-ar
    export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER=arm-linux-gnueabihf-gcc-10

    # Per flag:
    #   +neon: the target spec disables NEON, and target-cpu does not re-enable it.
    #   --allow-shlib-undefined: SDL2's X11/wayland/alsa/gbm deps are never called.
    #   --gc-sections, relocation-model=static: text is demand-paged off the card.
    #   -B$sys/usr/lib: --sysroot leaves the crt files on the host glibc's, which
    #     skip every C++ global constructor on the device.
    #   -L$sys/usr/lib, never $sys/lib: that one holds an older libstdc++.
    #   -L/opt/cxx-static: makes cc-rs's own -lstdc++ static too.
    #   static libstdc++/libgcc: no packaged C++ runtime fits GCC 10 and the floor;
    #     libgcc_s stays dynamic, its ABI frozen.
    #   -lpthread: the compiler omits it, and <thread> needs it on the floor's glibc.
    export RUSTFLAGS="-L /opt/sysroot/usr/lib/$LIBDIR \
      -C link-arg=--sysroot=$sys \
      -C link-arg=-L/opt/cxx-static \
      -C link-arg=-L$sys/usr/lib \
      -C link-arg=-static-libstdc++ -C link-arg=-static-libgcc \
      -C link-arg=-lpthread \
      -C link-arg=-Wl,--allow-shlib-undefined \
      -C link-arg=-Wl,--gc-sections \
      -C relocation-model=static -C link-arg=-no-pie \
      -C link-arg=-B$sys/usr/lib \
      -C target-cpu=cortex-a7 -C target-feature=+neon"
    # Per flag:
    #   --sysroot: compiles against the device's glibc headers.
    #   -mtune, never -mcpu: -mcpu warns against cc-rs's -march, and cc-rs then
    #     drops every flag_if_supported flag, mozjs_sys's -fno-rtti among them.
    #   no -mfpu: the driver shim appends it last, over cc-rs's.
    #   -ffunction-sections -fdata-sections: for --gc-sections.
    #   -I: the Debian sysroot headers.
    export CFLAGS_armv7_unknown_linux_gnueabihf="--sysroot=$sys \
      -mtune=cortex-a7 \
      -ffunction-sections -fdata-sections \
      -I/opt/sysroot/usr/include"
    # libstdc++ 10 calls glibc-2.30 pthread clock functions the 2.28 sysroot lacks.
    clock_shim="-include /repo/tools/armhf/pthread-clock-decls.h"
    export CXXFLAGS_armv7_unknown_linux_gnueabihf="$CFLAGS_armv7_unknown_linux_gnueabihf $clock_shim"

    # libclang 19 from LLVM's apt: mozjs_sys and SpiderMonkey require it.
    export LIBCLANG_PATH=/usr/lib/llvm-19/lib
    export CLANG_PATH=/usr/bin/clang-19
    # SpiderMonkey's configure requires llvm-objdump and finds none beside GCC.
    export LLVM_OBJDUMP=/usr/lib/llvm-19/bin/llvm-objdump
    # bindgen's host libclang inherits nothing from the cross gcc: target, both
    # sysroots and the cross compiler's C++ headers are given by hand.
    export BINDGEN_EXTRA_CLANG_ARGS_armv7_unknown_linux_gnueabihf="\
      --target=$TARGET --sysroot=$sys \
      -isystem /usr/arm-linux-gnueabihf/include/c++/10 \
      -isystem /usr/arm-linux-gnueabihf/include/c++/10/arm-linux-gnueabihf \
      -isystem /usr/lib/gcc-cross/arm-linux-gnueabihf/10/include \
      -isystem $tc/arm-linux-gnueabihf/include \
      -isystem /opt/sysroot/usr/include \
      $clock_shim"

    # SpiderMonkey's build-machine tools; unset, its configure takes the target
    # compiler. GCC: jammy's clang is below SpiderMonkey's minimum.
    export HOST_CC=gcc
    export HOST_CXX=g++
    # Only fontconfig is probed; the rest of the graph builds from source.
    export PKG_CONFIG_ALLOW_CROSS=1
    export PKG_CONFIG_SYSROOT_DIR=/opt/sysroot
    export PKG_CONFIG_LIBDIR="/opt/sysroot/usr/lib/$LIBDIR/pkgconfig"
    export CARGO_PROFILE_RELEASE_LTO="$LTO"
    export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
    # No unwind tables; RETSURF_PANIC_FILE still logs a panic.
    export CARGO_PROFILE_RELEASE_PANIC=abort
    # Size by default: most engine code is cold; Cargo.toml overrides the rasterizers.
    export CARGO_PROFILE_RELEASE_OPT_LEVEL="$OPT"

    cargo build --release --no-default-features --features software,webgl --target "$TARGET" $CARGO_ARGS
    out="/target/$TARGET/release/retsurf"
    file "$out"
    arm-linux-gnueabihf-readelf -d "$out" | grep NEEDED
    arm-linux-gnueabihf-readelf -V "$out" | grep -o "GLIBC_2\.[0-9]*" | sort -uV | tr "\n" " "
    echo
    # The device loader refuses symbols above the floor.
    newer=$(arm-linux-gnueabihf-readelf -V "$out" | grep -o "GLIBC_2\.[0-9]*" | sort -uV \
      | awk -F. -v f="${FLOOR#2.}" "\$2 > f" | tr "\n" " ")
    [ -z "$newer" ] || { echo "binary requires $newer; the floor is GLIBC_$FLOOR" >&2; exit 1; }
    chown -R "$HOST_UID:$HOST_GID" /target /cargo
CONTAINER

echo "$cache/target/$target/release/retsurf"
