# gpui 0.2.2, patched for GPUTube

The crates.io release of gpui 0.2.2 (Apache-2.0, see LICENSE-APACHE), used through
`[patch.crates-io]` in the top-level Cargo.toml. Removed: `examples/`, `tests/` and their
`[[example]]` / `[[test]]` entries in Cargo.toml. Changes are marked `// GPUTUBE:` in the code.

- `src/platform/linux/wayland/client.rs`: the touchscreen (`wl_touch`). Without it the
  compositor turns touches into pointer drags: no scrolling by swiping, no long press. The first
  finger is followed: a tap is a left click (two quick taps a double click), holding still for
  500 ms a right click, moving scrolls the view under the finger (`ScrollDelta::Pixels`), and a
  fling keeps scrolling and slows down. Scroll events stay routed to the element under the initial
  touch point, so short controls keep receiving the full swipe after the finger moves beyond them.
  The fling's speed comes from the compositor's event times, not from when the events are handled,
  so a busy UI thread doesn't inflate it.
