# Phone-like test bench: headless labwc (a wlroots compositor), software Vulkan (lavapipe) and GL,
# mpv / yt-dlp / deno, and a Rust toolchain to build gputube natively (x86_64) in the same image.
# Used by tools/mobile/bench.sh.
FROM archlinux:latest
RUN pacman -Syu --noconfirm --needed \
    labwc grim wlr-randr wtype mpv yt-dlp deno vulkan-swrast vulkan-icd-loader mesa \
    rust clang cmake pkgconf libxkbcommon libxkbcommon-x11 wayland openssl fontconfig freetype2 \
    alsa-lib libxcb libx11 dbus zstd ttf-dejavu noto-fonts imagemagick python gdb \
    gcc wlr-protocols \
 && pacman -Scc --noconfirm
# labwc ships with a file capability (cap_sys_nice) that an unprivileged container can't exec.
RUN setcap -r /usr/bin/labwc
# vptr: clicks and drags through the virtual-pointer protocol.
COPY vptr.c /tmp/vptr.c
RUN cd /tmp && X=/usr/share/wlr-protocols/unstable/wlr-virtual-pointer-unstable-v1.xml \
 && wayland-scanner client-header $X wlr-virtual-pointer-unstable-v1-client-protocol.h \
 && wayland-scanner private-code $X vp.c \
 && gcc -O2 -I. vptr.c vp.c -lwayland-client -o /usr/local/bin/vptr && rm -f /tmp/*.c /tmp/*.h
