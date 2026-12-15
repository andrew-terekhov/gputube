#!/bin/bash
# Starts gputube on the device. Settings for this device (a Vulkan driver, LD_LIBRARY_PATH, ...)
# go in gputube.env next to this script, as VAR=value lines; for example
#   VK_DRIVER_FILES=/usr/share/vulkan/icd.d/<driver>_icd.json
HERE=$(cd "$(dirname "$0")" && pwd)
if [ -f "$HERE/gputube.env" ]; then
  set -a; . "$HERE/gputube.env"; set +a
fi
exec "$HERE/gputube" "$@"
