#!/bin/bash
# Put the aarch64 build on a Linux phone (or any aarch64 machine) over ssh and work with it there.
#
#   tools/mobile/device.sh deps            check the programs and libraries gputube needs
#   tools/mobile/device.sh deploy          copy target/mobile/gputube-aarch64 and run.sh
#   tools/mobile/device.sh desktop         install a launcher entry and icon for the user
#   tools/mobile/device.sh start | stop    start gputube on the device's screen / stop that one
#   tools/mobile/device.sh log [N]         the started gputube's stderr
#   tools/mobile/device.sh shot NAME       screenshot of the device (grim) to target/mobile/shots
#
# GPUTUBE_DEVICE      ssh destination (user@host or a Host from ~/.ssh/config), required
# GPUTUBE_DEVICE_DIR  directory on the device, relative to its home (default: gputube)
# Deploying never touches a running gputube: the new binary replaces the file by rename.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
HERE="$ROOT/tools/mobile"
DEV=${GPUTUBE_DEVICE:?set GPUTUBE_DEVICE to the ssh destination of the device}
DIR=$(printf %q "${GPUTUBE_DEVICE_DIR:-gputube}")   # quoted for the remote shell
on() { ssh -o BatchMode=yes "$DEV" "$@"; }
# The device's own Wayland session, for commands started over ssh.
SESSION='export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)};
  export WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-$(ls "$XDG_RUNTIME_DIR" | grep -E "^wayland-[0-9]+$" | head -n 1)}'
case "${1:-}" in
  deps)
    on 'for p in mpv yt-dlp deno; do printf "%-8s %s\n" "$p" "$(command -v $p || echo MISSING)"; done
        for l in libmpv.so.2 libEGL.so.1 libwayland-egl.so.1 libvulkan.so.1 libxkbcommon.so.0; do
          printf "%-20s %s\n" "$l" "$(ldconfig -p | grep -q "$l" && echo ok || echo MISSING)"; done
        ls /usr/share/vulkan/icd.d/ 2>/dev/null | sed "s/^/vulkan icd: /"
        ldd --version | head -n 1'
    if on "test -x $DIR/gputube"; then on "ldd $DIR/gputube | grep 'not found' || echo 'gputube: all libraries found'"; fi ;;
  deploy)
    BIN="$ROOT/target/mobile/gputube-aarch64"
    [ -f "$BIN" ] || { echo "no $BIN: run tools/mobile/build-aarch64.sh first" >&2; exit 1; }
    on "mkdir -p $DIR"
    on "cat > $DIR/gputube.new" < "$BIN"
    on "cat > $DIR/run.sh.new" < "$HERE/device/run.sh"
    on "cd $DIR && chmod +x gputube.new run.sh.new && mv gputube.new gputube && mv run.sh.new run.sh && ls -l gputube" ;;
  desktop)
    on "mkdir -p ~/.local/share/applications ~/.local/share/icons/hicolor/scalable/apps"
    scp -q "$ROOT/packaging/gputube.svg" "$DEV:.local/share/icons/hicolor/scalable/apps/gputube.svg"
    dir=$(on "cd $DIR && pwd")
    sed "s|@DIR@|$dir|" "$HERE/device/gputube.desktop" | on 'cat > ~/.local/share/applications/gputube.desktop
      update-desktop-database ~/.local/share/applications 2>/dev/null || true; echo installed' ;;
  start)
    # `cd` first: with `cd && nohup ... &` the pid would be a subshell's, not the app's.
    on "$SESSION; cd $DIR; nohup ./run.sh > /tmp/gputube-device.log 2>&1 & echo \$! > /tmp/gputube-device.pid; echo started" ;;
  stop) on 'test -f /tmp/gputube-device.pid && kill "$(cat /tmp/gputube-device.pid)" && rm /tmp/gputube-device.pid; true' ;;
  log) on "tail -n ${2:-30} /tmp/gputube-device.log" ;;
  shot)
    mkdir -p "$ROOT/target/mobile/shots"
    on "$SESSION; grim /tmp/gputube-shot.png"
    scp -q "$DEV:/tmp/gputube-shot.png" "$ROOT/target/mobile/shots/$2.png"
    echo "$ROOT/target/mobile/shots/$2.png" ;;
  *) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//' ;;
esac
