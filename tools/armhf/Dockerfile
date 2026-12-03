# Cross-build environment for the Miyoo Mini (SSD202D, armv7, OnionOS), matching
# the Linux ARMhf workflow.
#
# The sysroot comes from the Miyoo Mini community toolchain: glibc at the OnionOS
# floor. The compiler is Ubuntu's GCC 10 cross: SpiderMonkey's minimum, and newer
# libstdc++ needs glibc above the floor. `build.sh` takes libc from the sysroot and
# links the compiler's libstdc++ statically, so no C++ runtime ships.
#
# Ubuntu also carries the host side: SpiderMonkey's configure and bindgen need a
# newer python3 and libclang than the toolchain's buster image.
FROM ubuntu:22.04

ARG TOOLCHAIN_VERSION=v0.0.3
# Debian bookworm: the software renderer draws through SDL_RenderGeometry.
ARG SDL_VERSION=2.26.5+dfsg-1
ARG FONTCONFIG_VERSION=2.14.1-4
ARG FREETYPE_VERSION=2.12.1+dfsg-5+deb12u4
ARG EXPAT_VERSION=2.5.0-1+deb12u2
ARG ZLIB_VERSION=1.2.13.dfsg-1
ARG LIBPNG_VERSION=1.6.39-2+deb12u5
ARG BROTLI_VERSION=1.0.9-2+b6

# Host build tools, and the GCC 10 cross compiler with its binutils.
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      build-essential cmake gperf pkg-config \
      gcc-10-arm-linux-gnueabihf g++-10-arm-linux-gnueabihf \
      python3 python3-pip python3-setuptools \
      ca-certificates curl git gnupg xz-utils binutils file \
 && rm -rf /var/lib/apt/lists/* \
 && arm-linux-gnueabihf-g++-10 --version | head -1

# libclang 19 for bindgen from LLVM's apt: mozjs_sys and SpiderMonkey require it.
RUN curl -fsSL https://apt.llvm.org/llvm-snapshot.gpg.key \
      | gpg --dearmor > /usr/share/keyrings/llvm.gpg \
 && echo "deb [signed-by=/usr/share/keyrings/llvm.gpg] http://apt.llvm.org/jammy/ llvm-toolchain-jammy-19 main" \
      > /etc/apt/sources.list.d/llvm19.list \
 && apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      clang-19 libclang-19-dev llvm-19 \
 && rm -rf /var/lib/apt/lists/* \
 && ls /usr/lib/llvm-19/lib/libclang.so /usr/lib/llvm-19/bin/llvm-objdump

# Archive-only directory: cc-rs's own `-lstdc++` resolves statically.
RUN mkdir -p /opt/cxx-static \
 && ln -s /usr/lib/gcc-cross/arm-linux-gnueabihf/10/libstdc++.a /opt/cxx-static/libstdc++.a \
 && ls -l /opt/cxx-static/libstdc++.a

# Wrappers append the A7's FPU: this GCC has none by default, and SpiderMonkey's
# configure probe takes no CFLAGS.
RUN mkdir -p /opt/cc-shims \
 && for tool in gcc-10 g++-10; do \
      printf '%s\n' \
        '#!/bin/sh' \
        '# The A7 has NEON-VFPv4 and this GCC assumes none; see the Dockerfile.' \
        "exec /usr/bin/arm-linux-gnueabihf-$tool \"\$@\" -mfpu=neon-vfpv4" \
      > "/opt/cc-shims/arm-linux-gnueabihf-$tool" \
      && chmod 755 "/opt/cc-shims/arm-linux-gnueabihf-$tool"; \
    done

RUN curl --retry 5 -fsSL \
      "https://github.com/shauninman/miyoomini-toolchain-buildroot/releases/download/${TOOLCHAIN_VERSION}/miyoomini-toolchain.tar.xz" \
    | tar -xJ -C /opt \
 && /opt/miyoomini-toolchain/bin/arm-linux-gnueabihf-gcc --version | head -1 \
 && /opt/miyoomini-toolchain/bin/arm-linux-gnueabihf-gcc -print-sysroot

# Debian libraries for the link step:
#   SDL2, fontconfig: absent from the toolchain sysroot;
#   zlib: its header too, which freetype-sys's libpng build includes;
#   libpng, brotli: freetype2.pc's Requires.private, for pkg-config to resolve.
# The final probe fails early, at image build.
RUN pool=http://deb.debian.org/debian/pool/main \
 && cd /tmp \
 && mkdir -p /opt/sysroot \
 && for deb in \
      "libs/libsdl2/libsdl2-2.0-0_${SDL_VERSION}_armhf.deb" \
      "libs/libsdl2/libsdl2-dev_${SDL_VERSION}_armhf.deb" \
      "f/fontconfig/libfontconfig1_${FONTCONFIG_VERSION}_armhf.deb" \
      "f/fontconfig/libfontconfig-dev_${FONTCONFIG_VERSION}_armhf.deb" \
      "f/freetype/libfreetype6_${FREETYPE_VERSION}_armhf.deb" \
      "f/freetype/libfreetype-dev_${FREETYPE_VERSION}_armhf.deb" \
      "e/expat/libexpat1_${EXPAT_VERSION}_armhf.deb" \
      "e/expat/libexpat1-dev_${EXPAT_VERSION}_armhf.deb" \
      "z/zlib/zlib1g_${ZLIB_VERSION}_armhf.deb" \
      "z/zlib/zlib1g-dev_${ZLIB_VERSION}_armhf.deb" \
      "libp/libpng1.6/libpng16-16_${LIBPNG_VERSION}_armhf.deb" \
      "libp/libpng1.6/libpng-dev_${LIBPNG_VERSION}_armhf.deb" \
      "b/brotli/libbrotli1_${BROTLI_VERSION}_armhf.deb" \
      "b/brotli/libbrotli-dev_${BROTLI_VERSION}_armhf.deb" \
    ; do \
      curl --retry 5 -fsSLO "$pool/$deb" \
      && dpkg -x "$(basename "$deb")" /opt/sysroot; \
    done \
 && rm -f /tmp/*.deb \
 && ls /opt/sysroot/usr/lib/arm-linux-gnueabihf/libSDL2*.so \
       /opt/sysroot/usr/lib/arm-linux-gnueabihf/libfontconfig.so \
       /opt/sysroot/usr/lib/arm-linux-gnueabihf/libz.so \
       /opt/sysroot/usr/include/zlib.h \
 && PKG_CONFIG_LIBDIR=/opt/sysroot/usr/lib/arm-linux-gnueabihf/pkgconfig \
    PKG_CONFIG_SYSROOT_DIR=/opt/sysroot \
    pkg-config --libs --cflags fontconfig sdl2
