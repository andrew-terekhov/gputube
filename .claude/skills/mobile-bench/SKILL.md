---
name: mobile-bench
description: Test and debug gputube's compact (phone) layout on a PC in a phone-sized headless Wayland compositor (Docker). Use for any change to the compact layout, touch handling, the video subsurface, fullscreen or rotation, before trying it on a device.
---

# Test the phone layout on a PC

The bench is `tools/mobile/bench.sh` (details in `docs/mobile.md`): headless labwc in Docker,
software Vulkan/GL, real playback, a virtual pointer and keyboard, grim screenshots. It does not
touch the user's desktop session, account or files.

## Start

```sh
BENCH_MODE=720x1440 BENCH_SCALE=2 tools/mobile/bench.sh up   # pick the device's mode and scale
tools/mobile/bench.sh build        # debug build inside the image; prints only errors
tools/mobile/bench.sh app          # (re)start; first run: click "Continue without account"
```

`up` is only needed once per container (it builds the image the first time: several minutes).
Rebuild and restart after every source change: `build && app`, then wait ~15 s for the list.

## Drive and look

- `bench.sh shot NAME`, then read `target/mobile/shots/NAME.png`. Crop or scale with ImageMagick
  (`magick a.png b.png -resize 40% +append ab.png`) to compare states side by side.
- Coordinates are logical pixels of the current layout (rotated): `bench.sh click X Y`,
  `click X Y double`, `click X Y right`, `drag X1 Y1 X2 Y2`. Find them from a screenshot
  (device pixels / scale).
- `bench.sh key f` / `key Escape` (fullscreen), `type TEXT`, `rotate 90` / `rotate normal`.
- `bench.sh video` shows the last placement of the video subsurface: the quickest check that
  the window redraws after fullscreen or rotation. `bench.sh log` for the app's stderr.
- `tools/mobile/stress.sh` runs the fullscreen and rotation scenarios; every "turned back" line
  must match "before".

## Debugging

- Window frozen: `bench.sh x bash -c 'cat /proc/$(pgrep -nx gputube)/wchan'`. `do_epoll_wait`
  = gpui waits for a frame callback (something covers the window), not a deadlock.
- Add temporary `eprintln!` lines marked `TMPDBG` and remove them all before finishing
  (`grep -rn TMPDBG src third_party` must be empty).
- The app's log file is written without O_APPEND: don't append markers to it; note line numbers
  (`wc -l`) between steps instead.
- A key pressed right after a rotation can be lost by the test compositor; repeat it before
  calling a scenario broken.

## Limits

No touch device: swipes, momentum and long presses (third_party/gpui's wl_touch code) can only
be checked on a device (see the device-run skill). Taps behave like clicks.
