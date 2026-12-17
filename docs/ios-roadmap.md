# Compact UI roadmap

See [research](research/youtube-ios.md) and [bench instructions](mobile.md).

Next iteration — [жесты, плавающий плеер и лента Shorts](ios-gestures.md).

1. Group personal tabs under You. Keep search and the primary feed one tap away. Give the player an explicit collapse action.
2. Use full-width portrait previews, duration badges, channel identity, two title lines and a 44 px menu target. Preserve horizontal landscape rows.
3. Align portrait playback with the feed. Center play/pause on the touch overlay and show progress on the mini-player.
4. Build and test in Docker. Inspect the feed, personal sections, playback, collapse and rotation. Verify that menu taps do not start playback.
5. On a touchscreen, check fling, long press, side double taps and rotation during playback. Check authenticated subscriptions and playlists with a test account.

## Follow-up from device testing

- [x] Separate Home recommendations, Shorts and Subscriptions. Render vertical clips in a grid.
- [x] Move mobile playback buttons into a dedicated touch layout, separate the timeline and disable hover previews on touch.
- [x] Support swipe down from the embedded video and swipe up from the mini-player.
- [x] Use the YouTube Shorts sequence and group Home Shorts in a horizontal shelf.
- [x] Animate the live video surface and restore playback when the external player closes.
- [x] Move Wayland controls onto a separate surface and reserve fullscreen cutout space.
- [ ] Verify on the physical touchscreen with both slow and fast swipes. Check for distorted icons, intermittent disappearance and unintended seeks in both orientations.
