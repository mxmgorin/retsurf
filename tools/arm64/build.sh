#!/usr/bin/env bash
# Cross-build the aarch64 handheld binaries as the Linux ARM workflow does, into
# dist/arm64/.
#
#   tools/arm64/build.sh [variant...]    # default: aarch64, the handheld binary
#   tools/arm64/build.sh universal       # the generic non-PortMaster binary
#
# Caches live outside the repo: container-root files stay out of host builds.
# RETSURF_ARM64_LTO=thin links in less RAM for a slower binary; RETSURF_ARM64_OPT
# sets the opt-level. Defaults match CI.
set -euo pipefail

target=aarch64-unknown-linux-gnu
libdir=aarch64-linux-gnu

image=retsurf-arm64-cross
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
cache=${RETSURF_ARM64_CACHE:-$HOME/.cache/retsurf-arm64}
floor=$(cat "$here/glibc-floor")

variants=("$@")
[ ${#variants[@]} -eq 0 ] && variants=(aarch64)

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

# The same for a local surfman checkout.
surfman_mount=()
if [ -n "${RETSURF_SURFMAN_SRC:-}" ]; then
  src=$(cd "$RETSURF_SURFMAN_SRC" && pwd)
  surfman_mount=(-v "$src":"$src")
fi

# --network host: the default bridge is not always routed out.
docker run --rm -i --network host \
  -v "$repo":/repo \
  "${servo_mount[@]}" \
  "${surfman_mount[@]}" \
  -v "$cache/target":/target \
  -v "$cache/cargo":/cargo \
  -e CARGO_TARGET_DIR=/target -e CARGO_HOME=/cargo -e RUSTUP_HOME=/cargo \
  -e "TARGET=$target" -e "LIBDIR=$libdir" -e "FLOOR=$floor" \
  -e "LTO=${RETSURF_ARM64_LTO:-fat}" -e "OPT=${RETSURF_ARM64_OPT:-3}" \
  -e "HOST_UID=$(id -u)" -e "HOST_GID=$(id -g)" \
  -e "VARIANTS=${variants[*]}" \
  "$image" bash -euxs <<'CONTAINER'
    export PATH="/cargo/bin:$PATH"
    command -v cargo >/dev/null || curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --no-modify-path --default-toolchain none
    # build.rs reads git for the About screen; the mounted repo has another owner.
    git config --global --add safe.directory /repo
    cd /repo
    rustup target add "$TARGET"

    # GCC 10: SpiderMonkey's minimum, and newer libstdc++ needs glibc above the floor.
    export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc-10
    export CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-g++-10
    export AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar
    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc-10

    # bindgen's host libclang inherits nothing from the cross gcc: target, multiarch
    # includes and the cross compiler's C++ headers are given by hand.
    export BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="\
      --target=$TARGET -I/usr/include/$LIBDIR \
      -isystem /usr/$LIBDIR/include/c++/10 \
      -isystem /usr/$LIBDIR/include/c++/10/$LIBDIR \
      -isystem /usr/lib/gcc-cross/$LIBDIR/10/include"
    # libclang 19 from LLVM's apt: mozjs_sys and SpiderMonkey require it.
    export LIBCLANG_PATH=/usr/lib/llvm-19/lib
    export CLANG_PATH=/usr/bin/clang-19
    # SpiderMonkey's configure requires llvm-objdump and finds none beside GCC.
    export LLVM_OBJDUMP=/usr/lib/llvm-19/bin/llvm-objdump

    # SpiderMonkey's build-machine tools; unset, its configure takes the target
    # compiler. GCC 10 for SpiderMonkey's minimum.
    export HOST_CC=gcc-10
    export HOST_CXX=g++-10

    # The prebuilt SpiderMonkey links above the glibc floor.
    export MOZJS_FROM_SOURCE=1

    # Multiarch: the sysroot is `/`, so PKG_CONFIG_SYSROOT_DIR stays unset.
    export PKG_CONFIG_ALLOW_CROSS=1
    export PKG_CONFIG_LIBDIR="/usr/lib/$LIBDIR/pkgconfig:/usr/share/pkgconfig"

    # CI's release settings, outside Cargo.toml to keep local release builds fast.
    export CARGO_PROFILE_RELEASE_LTO="$LTO"
    export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1

    mkdir -p /repo/dist/arm64
    # Neither sets -C target-cpu: both run on any ARMv8.0+ core.
    for variant in $VARIANTS; do
      case "$variant" in
        universal) atomics="" ; features="" ; panic=unwind ;;
        # LL/SC atomics even on LSE cores: LSE is slow on Cortex-A55.
        aarch64) atomics="-C target-feature=-outline-atomics" ; features="--features llsc-atomics" ; panic=abort ;;
        *) echo "unknown variant: $variant" >&2; exit 2 ;;
      esac

      # Unwinding in `universal` serves Servo's worker panics; retsurf catches none.
      export CARGO_PROFILE_RELEASE_PANIC="$panic"

      # Text is demand-paged off the card the device swaps to: --gc-sections drops
      # unreferenced C/C++ code, relocation-model=static skips launch relocations.
      # Static libstdc++: devices at the floor carry an older C++ runtime;
      # /opt/cxx-static makes cc-rs's own -lstdc++ static too.
      export RUSTFLAGS="$atomics \
        -C link-arg=-L/opt/cxx-static -C link-arg=-static-libstdc++ \
        -C link-arg=-Wl,--gc-sections \
        -C relocation-model=static -C link-arg=-no-pie"
      # Per-function and per-datum sections for --gc-sections.
      export CFLAGS_aarch64_unknown_linux_gnu="-ffunction-sections -fdata-sections"
      export CXXFLAGS_aarch64_unknown_linux_gnu="$CFLAGS_aarch64_unknown_linux_gnu"
      export CARGO_PROFILE_RELEASE_OPT_LEVEL="$OPT"

      cargo build --release --target "$TARGET" $features
      out="/target/$TARGET/release/retsurf"
      aarch64-linux-gnu-strip -o "/repo/dist/arm64/retsurf.$variant" "$out"

      file "/repo/dist/arm64/retsurf.$variant"
      aarch64-linux-gnu-readelf -d "/repo/dist/arm64/retsurf.$variant" | grep NEEDED
      # The device loader refuses symbols above the floor.
      newer=$(aarch64-linux-gnu-readelf -V "/repo/dist/arm64/retsurf.$variant" \
        | grep -o "GLIBC_2\.[0-9]*" | sort -uV \
        | awk -F. -v f="${FLOOR#2.}" "\$2 > f" | tr "\n" " ")
      [ -z "$newer" ] || { echo "retsurf.$variant requires $newer; the floor is GLIBC_$FLOOR" >&2; exit 1; }
      # The C++ runtime carries no GLIBC_ version for the check above to catch.
      if aarch64-linux-gnu-readelf -d "/repo/dist/arm64/retsurf.$variant" | grep -q "NEEDED.*libstdc++"; then
        echo "retsurf.$variant links libstdc++ dynamically; it has to be static here" >&2
        exit 1
      fi

      # Variants differ only in codegen flags; cargo would reuse the last binary.
      cargo clean --release --target "$TARGET" -p retsurf
    done

    # The caches too: the host cannot delete container-root build state.
    chown -R "$HOST_UID:$HOST_GID" /repo/dist/arm64 /target /cargo
CONTAINER

ls -la "$repo/dist/arm64"
