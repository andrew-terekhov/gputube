#!/bin/bash
# Cross-compile gputube for Linux aarch64 (glibc 2.35 or newer) on an x86_64 host, in Docker.
#   tools/mobile/build-aarch64.sh            release build of the working tree
#   PROFILE=dev tools/mobile/build-aarch64.sh   unoptimized deps, faster to build
# Result: target/mobile/gputube-aarch64. The cargo registry and target directory live in Docker
# volumes (gputube-cross-cargo, gputube-cross-target), so later builds only redo what changed.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
IMAGE=gputube-cross
PROFILE=${PROFILE:-release}
docker build --platform linux/amd64 -q -t "$IMAGE" "$ROOT/tools/mobile/cross" >/dev/null
mkdir -p "$ROOT/target/mobile"
docker run --rm --platform linux/amd64 \
  -v "$ROOT":/src:ro -v "$ROOT/target/mobile":/out \
  -v gputube-cross-target:/work -v gputube-cross-cargo:/root/.cargo/registry \
  -e HOST_UID="$(id -u)" -e HOST_GID="$(id -g)" -e PROFILE="$PROFILE" \
  "$IMAGE" bash -euo pipefail -c '
rm -rf /work/src && mkdir -p /work/src && cd /work/src
# A copy of the sources (no target/ or .git), so the bind mount stays read-only.
tar -C /src --exclude=./target --exclude=./.git -cf - . | tar -xf -
CARGO_TARGET_DIR=/work/target cargo zigbuild --profile "$PROFILE" --locked --target aarch64-unknown-linux-gnu.2.35
dir=$([ "$PROFILE" = dev ] && echo debug || echo "$PROFILE")
install -m755 -o "$HOST_UID" -g "$HOST_GID" "/work/target/aarch64-unknown-linux-gnu/$dir/gputube" /out/gputube-aarch64
'
ls -l "$ROOT/target/mobile/gputube-aarch64"
