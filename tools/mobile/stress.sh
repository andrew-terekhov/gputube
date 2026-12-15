#!/bin/bash
# Fullscreen and rotation scenarios on the bench (tools/mobile/bench.sh): play a video first and
# stay on the player page. After each scenario prints where the video ended up; it should be back
# at the same place it was before (the first line).
set -uo pipefail
B="$(dirname "$0")/bench.sh"
at() { "$B" video | grep -o 'at [^,]*,[^ ]* [0-9]*x[0-9]*' ; }
"$B" rotate normal; sleep 3
echo "before:                                       $(at)"
for d in 0.3 1 3; do
  "$B" key f; sleep "$d"; "$B" rotate 90; sleep "$d"; "$B" rotate normal; sleep "$d"; "$B" key Escape; sleep 3
  echo "fullscreen, turn, turn back, leave (${d}s):  $(at)"
  "$B" key f; sleep "$d"; "$B" rotate 90; sleep "$d"; "$B" key Escape; sleep 3
  echo "fullscreen, turn, leave (${d}s):             $(at)   (on its side)"
  "$B" rotate normal; sleep 3
  echo "  turned back:                                $(at)"
  "$B" rotate 90; sleep 3; "$B" key Escape; sleep 2
  echo "turned (auto fullscreen), leave (${d}s):      $(at)   (on its side)"
  "$B" rotate normal; sleep 3
  echo "  turned back:                                $(at)"
done
