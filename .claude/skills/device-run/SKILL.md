---
name: device-run
description: Deploy, run, screenshot and debug gputube on a Linux phone or other aarch64 device over ssh. Use when asked to copy a build to the device, check its dependencies, start the app there or look at it on the device.
---

# Run on a device

`tools/mobile/device.sh` (details in `docs/mobile.md`). It needs `GPUTUBE_DEVICE`, the ssh
destination; the user's own setup (which device, its address, its Vulkan driver) is not in this
repository: ask, or use the user's local notes if they have them.

```sh
export GPUTUBE_DEVICE=...                 # ssh destination
tools/mobile/build-aarch64.sh             # see the cross-build skill
tools/mobile/device.sh deps               # mpv/libmpv, yt-dlp, deno, EGL, Vulkan
tools/mobile/device.sh deploy             # ~/gputube/gputube and run.sh (GPUTUBE_DEVICE_DIR)
tools/mobile/device.sh desktop            # launcher entry + icon, once
tools/mobile/device.sh start | stop | log
tools/mobile/device.sh shot NAME          # target/mobile/shots/NAME.png
```

- Deploy replaces the binary by rename, so a running instance keeps going; tell the user to
  restart the app to pick up the new build.
- `start` opens the app on the device's screen. Only `stop` what `start` started; never kill an
  instance the user opened.
- Per-device environment (Vulkan driver, library path) goes in `gputube.env` next to `run.sh` on
  the device, never in the repository.
- Packages need root on the device: don't try sudo, give the user the command.
- Touch (swipes, fling, long press) can only be checked here; describe what to try and ask the
  user, there is no input injection on the device.
- A device can be asleep: an ssh timeout is not a failure of the build.
