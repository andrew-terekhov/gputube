# Cross-compiles gputube for Linux aarch64 (glibc 2.35+) on an x86_64 host with cargo-zigbuild:
# rustc, zig and build scripts run natively, no qemu. Used by tools/mobile/build-aarch64.sh.
FROM --platform=linux/amd64 ubuntu:22.04
ENV DEBIAN_FRONTEND=noninteractive

# arm64 packages from ports.ubuntu.com: only what the binary links against (or its build
# scripts look up with pkg-config).
RUN sed -i 's/^deb /deb [arch=amd64] /' /etc/apt/sources.list \
 && printf '%s\n' \
    'deb [arch=arm64] http://ports.ubuntu.com/ubuntu-ports jammy main universe' \
    'deb [arch=arm64] http://ports.ubuntu.com/ubuntu-ports jammy-updates main universe' \
    'deb [arch=arm64] http://ports.ubuntu.com/ubuntu-ports jammy-security main universe' \
    > /etc/apt/sources.list.d/arm64.list \
 && dpkg --add-architecture arm64 \
 && apt-get update \
 && apt-get install -y --no-install-recommends \
    build-essential git pkg-config curl ca-certificates python3-pip \
    libfontconfig-dev:arm64 libasound2-dev:arm64 libfreetype-dev:arm64 \
    libxcb1-dev:arm64 libxkbcommon-dev:arm64 libxkbcommon-x11-dev:arm64 libx11-dev:arm64 \
    libx11-xcb-dev:arm64 libxcb-xkb-dev:arm64 libwayland-dev:arm64 libdbus-1-dev:arm64 \
    libssl-dev:arm64 \
 && rm -rf /var/lib/apt/lists/*

# Crates that link with #[link(name = ...)] find the arm64 .so files here: a directory of
# symlinks only, so arm64 glibc never shadows zig's own.
RUN mkdir -p /opt/arm64-link \
 && for l in xcb xkbcommon xkbcommon-x11 asound fontconfig ssl crypto wayland-client X11 X11-xcb \
             freetype dbus-1 xcb-xkb; do \
      ln -s /usr/lib/aarch64-linux-gnu/lib$l.so /opt/arm64-link/; done \
 && mkdir -p /opt/arm64-ssl/include \
 && cp -r /usr/include/openssl /opt/arm64-ssl/include/ \
 && cp -r /usr/include/aarch64-linux-gnu/openssl/. /opt/arm64-ssl/include/openssl/

RUN pip3 install --no-cache-dir ziglang==0.13.0

ARG RUST=1.100.1
ENV PATH=/root/.cargo/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain $RUST \
 && rustup target add aarch64-unknown-linux-gnu \
 && cargo install --locked cargo-zigbuild \
 && rm -rf /root/.cargo/registry

# pkg-config sees only the arm64 .pc files; openssl-sys takes one include directory, so the
# arch-independent and arm64 headers are merged above.
ENV PKG_CONFIG_ALLOW_CROSS=1 \
    PKG_CONFIG_LIBDIR=/usr/lib/aarch64-linux-gnu/pkgconfig:/usr/share/pkgconfig \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-L native=/opt/arm64-link" \
    CXXSTDLIB_aarch64_unknown_linux_gnu=c++ \
    OPENSSL_LIB_DIR=/usr/lib/aarch64-linux-gnu \
    OPENSSL_INCLUDE_DIR=/opt/arm64-ssl/include
