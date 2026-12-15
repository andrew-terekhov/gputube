---
name: cross-build
description: Build gputube for Linux aarch64 (phones, ARM boards) from an x86_64 PC with Docker and cargo-zigbuild. Use when asked to compile for arm64/aarch64 or before deploying to a device.
---

# Build for aarch64

```sh
tools/mobile/build-aarch64.sh              # release
PROFILE=dev tools/mobile/build-aarch64.sh  # quicker to build, slower to run
```

- Output: `target/mobile/gputube-aarch64`, glibc 2.35 baseline (runs on newer glibc).
- The image (`tools/mobile/cross/Dockerfile`) has Rust, zig, cargo-zigbuild and the arm64
  libraries the binary links against. Sources are copied into a Docker volume, so the working
  tree is mounted read-only and nothing in it changes.
- First build: ~10 minutes. Later: only what changed.
- Errors are compile errors of the working tree; to see them faster, build natively first
  (`cargo build` in the nix shell, or `tools/mobile/bench.sh build`).
- A new native dependency: add its arm64 `-dev` package to the Dockerfile and, if it links by
  name, a symlink in `/opt/arm64-link`. Check with `readelf -d target/mobile/gputube-aarch64`.
- After `Cargo.toml` changes run `cargo update -p <crate> --offline` (or a plain `cargo build`)
  so `Cargo.lock` follows: the build uses `--locked`.
