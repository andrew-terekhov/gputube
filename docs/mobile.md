# Mobile Linux

GPUTube runs on Linux phones (aarch64, a Wayland compositor, a touchscreen). This page covers
what the app does differently there, how to build it for aarch64, how to run it on a device, and
how to test the phone layout on a PC. The scripts are in `tools/mobile/`.

## What is different on a phone

- **Compact layout** (`src/app/layout.rs`, `src/app/view/compact.rs`). A window narrower than
  600 px, lower than 500 px or more than 1.2 times as tall as wide shows one page at a time: the list or the player.
  The tabs are a bar at the bottom, videos are cards (`video_card` in `src/app/view/browser.rs`)
  with a ⋮ menu instead of hover buttons and right click, and the playing video has a bar over the
  tabs. Upright, the video spans the width; on its side, the player sits beside the lower pane.
  The page is kept as the two collapse flags of the desktop layout, exactly one set.
- **Turning the screen** on the player page while a video plays goes fullscreen, turning it back
  leaves it (`update_compact`).
- **Playback bar for touch** (`src/controls.lua`, `user-data/gputube/touch`): a tap shows or hides
  the bar instead of pausing, a double tap on the left or right third seeks 10 s.
- **Menus** stay open until a tap outside them (they close by themselves only when a pointer has
  left them).
- **Touchscreen in gpui** (`third_party/gpui`, see its `GPUTUBE-CHANGES.md`): gpui 0.2.2 doesn't
  read `wl_touch`, so the compositor sends touches as pointer drags. The vendored copy reads it: a
  tap is a click, a hold a right click, a drag scrolls with momentum after a fling.
- **The video subsurface never covers the whole window** (`WaylandVideo::place`), and is hidden
  while the window changes size (`WaylandVideo::resized`). An opaque subsurface over all of the
  visible window makes the compositor stop sending the window frame callbacks; gpui then draws
  nothing, not even the frame that would move the video away, and the window stays frozen
  (leaving fullscreen, turning the screen).

## Build for aarch64

On an x86_64 PC with Docker:

```sh
tools/mobile/build-aarch64.sh            # release; PROFILE=dev for a faster, slower-running build
```

It cross-compiles with cargo-zigbuild (no qemu) against glibc 2.35, so the binary runs on any
newer glibc (Arch Linux ARM, Debian 12+, Ubuntu 22.04+). The result is
`target/mobile/gputube-aarch64`. The first build takes a while; the cargo registry and target
directory are kept in Docker volumes, so later ones only rebuild what changed.

## Run on a device

The device needs `mpv` (with `libmpv`), `yt-dlp` and preferably `deno`, plus EGL,
`libwayland-egl`, a Vulkan loader and a Vulkan driver. If the distribution has no `deno` package,
Deno's releases have an `aarch64-unknown-linux-gnu` build.

```sh
export GPUTUBE_DEVICE=user@phone          # any ssh destination
tools/mobile/device.sh deps               # what is missing
tools/mobile/device.sh deploy             # binary + run.sh into ~/gputube on the device
tools/mobile/device.sh desktop            # launcher entry and icon
tools/mobile/device.sh start              # on the device's screen; stop, log
tools/mobile/device.sh shot NAME          # screenshot (grim) to target/mobile/shots/
```

`run.sh` reads `gputube.env` next to it (`VAR=value` lines) for settings of that device, such
as which Vulkan driver to use (`VK_DRIVER_FILES=...`). A software driver (lavapipe,
`lvp_icd.json`) always draws correctly but costs CPU and battery.

## Test the phone layout on a PC

`tools/mobile/bench.sh` runs the app in Docker in a headless labwc (a wlroots compositor) with
a phone-sized output, software Vulkan and GL, and real playback through mpv. Nothing from your
desktop session, account or cookies is used.

```sh
BENCH_MODE=720x1440 BENCH_SCALE=2 tools/mobile/bench.sh up     # once; then
tools/mobile/bench.sh build && tools/mobile/bench.sh app
tools/mobile/bench.sh shot home                  # target/mobile/shots/home.png
tools/mobile/bench.sh click 180 160              # logical pixels of the current layout
tools/mobile/bench.sh rotate 90                  # normal | 90 | 180 | 270
tools/mobile/bench.sh key f                      # fullscreen; Escape leaves it
tools/mobile/bench.sh video                      # where the video was last placed
tools/mobile/stress.sh                           # fullscreen and rotation scenarios
```

Click coordinates are logical pixels (device pixels divided by the scale), in the rotated layout.
The first run shows the connect screen: continue without an account. The bench has no touch
device: clicks and drags come from a virtual pointer, which covers taps and the layout but not
swipes, momentum or long presses; those need the device.

Known limits of touch: a finger that moves becomes a scroll, so controls dragged with the mouse
(the seek bar, the column divider, selecting text) can't be dragged by touch; tap the seek bar
instead.

## Debugging notes

- `GPUTUBE_WAYLAND_DEBUG=1` logs every placement of the video subsurface and every pointer
  event passed to mpv. The bench sets it.
- A window that stops redrawing: look at the main thread (`bench.sh x cat /proc/<pid>/wchan`).
  `do_epoll_wait` means gpui is idle waiting for a frame callback, not deadlocked; check what
  covers the window. The bench image has `gdb`.
- mpv `user-data` properties observed from Lua as `"string"` come back JSON-quoted; observe them
  as `"native"`.
- The app polls mpv every 250 ms: a state change (fullscreen, pause) shows in the UI on the next
  tick, not at once.
- Screenshots are in device pixels; divide by the scale for click coordinates.
