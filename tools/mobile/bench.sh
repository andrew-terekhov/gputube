#!/bin/bash
# Phone-like test bench in Docker: headless labwc with one output, gputube built for x86_64 and
# run inside it, driven with a virtual pointer and keyboard, captured with grim.
#
#   tools/mobile/bench.sh up             build the image, start the container and labwc
#   tools/mobile/bench.sh build          build gputube (debug) inside the image
#   tools/mobile/bench.sh app            (re)start gputube; its stderr goes to `log`
#   tools/mobile/bench.sh log [N]        last N lines of the app's stderr (default 30)
#   tools/mobile/bench.sh video          where the video was last placed (needs GPUTUBE_WAYLAND_DEBUG)
#   tools/mobile/bench.sh shot NAME      screenshot to target/mobile/shots/NAME.png
#   tools/mobile/bench.sh rotate T       output transform: normal | 90 | 180 | 270
#   tools/mobile/bench.sh mode WxH S     output mode (device pixels) and scale
#   tools/mobile/bench.sh click X Y [right|double] | drag X1 Y1 X2 Y2 | move X Y   (logical px)
#   tools/mobile/bench.sh key NAME       a key (wtype -k), e.g. f, Escape, Return
#   tools/mobile/bench.sh type TEXT      type text
#   tools/mobile/bench.sh x CMD...       run a command in the session (WAYLAND_DISPLAY etc. set)
#   tools/mobile/bench.sh down           remove the container
#
# BENCH_MODE (device pixels, default 720x1440) and BENCH_SCALE (default 2) set the output at `up`.
# The app gets a private HOME and XDG directories inside the container: no account, no cookies.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
HERE="$ROOT/tools/mobile"
C=gputube-bench
IMAGE=gputube-bench
SHOTS="$ROOT/target/mobile/shots"
ENV=(-e XDG_RUNTIME_DIR=/run/xdg -e WAYLAND_DISPLAY=wayland-0 -e HOME=/home/test
     -e XDG_CONFIG_HOME=/home/test/.config -e XDG_DATA_HOME=/home/test/.local/share
     -e XDG_CACHE_HOME=/home/test/.cache
     -e VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json -e LIBGL_ALWAYS_SOFTWARE=1)
ex() { docker exec "${ENV[@]}" "$C" "$@"; }
# The layout size in logical pixels: the mode turned with the transform, divided by the scale.
layout() {
  ex wlr-randr | awk '
    /current/ { split($1, m, "x") }
    /Transform/ { t = $2 }
    /Scale/ { s = $2 }
    END { w = m[1] / s; h = m[2] / s; if (t == "90" || t == "270") { x = w; w = h; h = x }
          printf "%d %d\n", w, h }'
}
case "${1:-}" in
  up)
    docker build -q -t "$IMAGE" "$HERE/bench" >/dev/null
    docker rm -f "$C" >/dev/null 2>&1 || true
    mkdir -p "$SHOTS"
    docker run -d --init --name "$C" \
      -v "$ROOT":/src:ro -v "$SHOTS":/shots \
      -v "$HERE/bench/labwc":/home/test/.config/labwc:ro \
      -v gputube-bench-target:/target -v gputube-bench-cargo:/root/.cargo/registry \
      "$IMAGE" sleep infinity >/dev/null
    docker exec "$C" bash -c 'mkdir -p /run/xdg /home/test/.local/share /home/test/.cache && chmod 700 /run/xdg'
    docker exec -d "${ENV[@]}" -e WLR_BACKENDS=headless -e WLR_RENDERER=pixman -e WLR_HEADLESS_OUTPUTS=1 "$C" \
      bash -c 'unset WAYLAND_DISPLAY; exec labwc > /tmp/labwc.log 2>&1'
    sleep 2
    ex wlr-randr --output HEADLESS-1 --custom-mode "${BENCH_MODE:-720x1440}" --scale "${BENCH_SCALE:-2}"
    echo "layout (logical px): $(layout)" ;;
  build)
    ex bash -c 'cd /src && CARGO_TARGET_DIR=/target cargo build --locked > /tmp/build.log 2>&1; rc=$?
      grep -E "^(error|warning: unused)" -A12 /tmp/build.log | head -80; exit $rc' ;;
  app)
    ex bash -c 'pkill -x gputube; sleep 0.5; cd /home/test; (GPUTUBE_WAYLAND_DEBUG=1 /target/debug/gputube > /tmp/app.log 2>&1 &)' || true ;;
  log) ex bash -c "grep -v -e '^ALSA' -e 'pw.conf' -e Jack /tmp/app.log | tail -n ${2:-30}" ;;
  video) ex bash -c 'grep "wayland video: at" /tmp/app.log | tail -n 1' ;;
  shot) ex grim "/shots/$2.png"; echo "$SHOTS/$2.png" ;;
  rotate) ex wlr-randr --output HEADLESS-1 --transform "$2" ;;
  mode) ex wlr-randr --output HEADLESS-1 --custom-mode "$2" --scale "${3:-1}"; echo "layout: $(layout)" ;;
  click|drag|move)
    read -r lw lh < <(layout)
    docker exec "${ENV[@]}" -e VPTR_W="$lw" -e VPTR_H="$lh" "$C" vptr "$@" ;;
  key) ex wtype -k "$2" ;;
  type) ex wtype "$2" ;;
  x) shift; ex "$@" ;;
  down) docker rm -f "$C" >/dev/null ;;
  *) sed -n '2,22p' "$0" | sed 's/^# \{0,1\}//' ;;
esac
