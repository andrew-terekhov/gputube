//! Phone controls use the same logical coordinates for drawing and tapping.
use super::*;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Button { Previous, Play, Next, Mute, Pip, Captions, Speed, Full }

struct Layout {
    w: f32,
    h: f32,
    buttons: Vec<(Button, f32, f32, f32)>,
    bottom: f32,
}

impl Layout {
    fn new(w: f32, h: f32, full: bool, cc: bool) -> Self {
        use Button::*;
        let portrait = full && h > w;
        let edge = if full && !portrait { 56. } else { 6. };
        let top = if portrait { 80. } else { 27. };
        let bottom = if portrait { h - 36. } else { h - 12. };
        let (x, y) = (w / 2., h / 2.);
        let dx = (w * 0.245).min(118.);
        let right = w - edge - 24.;
        let mut buttons = vec![
            (Previous, x - dx, y, 25.), (Play, x, y, 32.), (Next, x + dx, y, 25.),
            (Mute, edge + 24., top, 23.), (Speed, right, top, 24.),
            (Pip, right - if cc { 110. } else { 56. }, top, 23.),
            (Full, right, bottom - 34., 23.),
        ];
        if cc { buttons.push((Captions, right - 56., top, 23.)); }
        Self { w, h, buttons, bottom }
    }

    fn hit(&self, x: f32, y: f32) -> Option<Button> {
        self.buttons.iter().find(|(_, bx, by, r)| (x - bx).abs() <= *r && (y - by).abs() <= *r).map(|b| b.0)
    }

    fn svg(&self, state: &player::State, speed: f32) -> String {
        use Button::*;
        let (w, h) = (self.w, self.h);
        let mut out = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" font-family="DejaVu Sans" fill="white"><rect width="100%" height="100%" fill="black" opacity=".43"/>"#);
        for &(button, x, y, r) in &self.buttons {
            if matches!(button, Previous | Play | Next) {
                let _ = write!(out, r#"<circle cx="{x}" cy="{y}" r="{r}" fill="black" opacity=".48"/>"#);
            }
            let name = match button {
                Previous => "prev",
                Play => if state.paused { "play" } else { "pause" },
                Next => "next",
                Mute => if state.muted { "volume-off" } else { "volume" },
                Pip => "pip",
                Full => if state.fullscreen { "exit-full" } else { "fullscreen" },
                Captions => if state.sub_on { "cc" } else { "cc-off" },
                Speed => {
                    let _ = write!(out, r#"<text x="{x}" y="{}" text-anchor="middle" font-size="16" font-weight="bold">{speed}×</text>"#, y + 6.);
                    continue;
                }
            };
            let size = if button == Play { 36. } else { 26. };
            let _ = write!(out, r#"<g transform="translate({} {}) scale({})">{}</g>"#,
                x - size/2., y - size/2., size/24., icons::white_group(name));
        }
        let y = self.bottom;
        let _ = write!(out, r#"<text x="16" y="{}" font-size="14">{} / {}</text>"#, y-29., fmt_duration(state.position), fmt_duration(state.duration));
        if state.duration > 0. {
            let end = w - 16.;
            let thumb = 16. + (w - 32.) * (state.position / state.duration).clamp(0., 1.) as f32;
            let _ = write!(out, r##"<path d="M16 {y}H{end}" stroke="white" opacity=".5" stroke-width="3"/><path d="M16 {y}H{thumb}" stroke="#ff2448" stroke-width="4"/><circle cx="{thumb}" cy="{y}" r="6" fill="#ff2448"/>"##);
        }
        out.push_str("</svg>");
        out
    }
}

impl GpuTube {
    pub(super) fn video_gesture_target(&self, at: (i32, i32)) -> PlayerGestureTarget {
        #[cfg(target_os = "linux")]
        if self.controls_since.is_some() && self.settings.video_controls {
            let bounds = self.embed.as_ref().and_then(|embed| match &*embed.borrow() {
                Embed::Wayland(video) => video.controls_size(),
                _ => None,
            });
            if let Some((w, h, scale)) = bounds {
                let (x, y) = (at.0 as f32 / scale, at.1 as f32 / scale);
                let layout = Layout::new(w, h, self.fullscreen, self.settings.subtitles_button);
                if layout.hit(x, y).is_some() {
                    return PlayerGestureTarget::Control;
                }
                if (y - layout.bottom).abs() <= 14. && w > 32. {
                    return PlayerGestureTarget::Seek;
                }
            }
        }
        let _ = at;
        PlayerGestureTarget::Video
    }

    pub(super) fn video_gesture_seek(&mut self, at: (i32, i32), cx: &mut Context<Self>) {
        #[cfg(target_os = "linux")]
        {
            let bounds = self.embed.as_ref().and_then(|embed| match &*embed.borrow() {
                Embed::Wayland(video) => video.controls_size(),
                _ => None,
            });
            if let Some((w, _, scale)) = bounds.filter(|(w, _, _)| *w > 32.) {
                if let Some(state) = self.state.as_ref().filter(|state| state.duration > 0.) {
                    let x = at.0 as f32 / scale;
                    let fraction = ((x - 16.) / (w - 32.)).clamp(0., 1.);
                    self.controls_since = Some(Instant::now());
                    self.seek_to(fraction as f64 * state.duration, cx);
                }
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (at, cx);
    }

    pub(super) fn video_tap(&mut self, at: (i32, i32), double: bool, cx: &mut Context<Self>) {
        #[cfg(target_os = "linux")]
        if self.compact && self.settings.video_controls {
            let bounds = self.embed.as_ref().and_then(|e| match &*e.borrow() {
                Embed::Wayland(v) => v.controls_size(),
                _ => None,
            });
            if let Some((w, h, scale)) = bounds {
                let (x, y) = (at.0 as f32 / scale, at.1 as f32 / scale);
                let layout = Layout::new(w, h, self.fullscreen, self.settings.subtitles_button);
                if self.controls_since.is_some() {
                    self.controls_since = Some(Instant::now());
                    if let Some(button) = layout.hit(x, y) {
                        if double { return; }
                        match button {
                            Button::Play => self.pause_toggle(cx),
                            Button::Previous => self.next_prev(false, cx),
                            Button::Next => self.next_prev(true, cx),
                            Button::Mute => self.player.toggle_mute(),
                            Button::Pip => self.toggle_pip(cx),
                            Button::Captions => self.toggle_subtitles(cx),
                            Button::Speed => self.cycle_speed(cx),
                            Button::Full => self.player.set_fullscreen(!self.fullscreen),
                        }
                        cx.notify();
                        return;
                    }
                    if (y - layout.bottom).abs() <= 14. && w > 32. {
                        if let Some(s) = self.state.as_ref().filter(|s| s.duration > 0.) {
                            self.seek_to(((x - 16.) / (w - 32.)).clamp(0., 1.) as f64 * s.duration, cx);
                        }
                        return;
                    }
                }
                self.controls_tap += 1;
                if double {
                    if x < w / 3. { self.seek_by(-10., cx); }
                    else if x > 2. * w / 3. { self.seek_by(10., cx); }
                    else { self.player.set_fullscreen(!self.fullscreen); }
                } else {
                    let tap = self.controls_tap;
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(Duration::from_millis(260)).await;
                        let _ = this.update(cx, |this, cx| {
                            if this.controls_tap == tap && this.compact_watch {
                                this.controls_since = this.controls_since.is_none().then(Instant::now);
                                cx.notify();
                            }
                        });
                    }).detach();
                }
                return;
            }
        }
        self.player.pointer(Some(at), Some(0), double);
    }

    pub(super) fn update_controls(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(embed) = &self.embed {
            let mut embed = embed.borrow_mut();
            if let Embed::Wayland(video) = &mut *embed {
                if !self.compact || !self.compact_watch || self.compact_transition.is_some() || self.pip || self.casting.is_some() || !self.settings.video_controls
                    || self.controls_since.is_some_and(|t| t.elapsed() >= Duration::from_secs(4) && !self.state.as_ref().is_some_and(|s| s.paused)) {
                    self.controls_since = None;
                }
                let svg = self.controls_since.and_then(|_| {
                    let (w, h, _) = video.controls_size()?;
                    if w < 160. || h < 100. { return None; }
                    Some(Layout::new(w, h, self.fullscreen, self.settings.subtitles_button).svg(self.state.as_ref()?, self.settings.speed))
                });
                video.controls(svg);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portrait_fullscreen_reserves_the_cutout_and_home_indicator() {
        let layout = Layout::new(414., 895., true, true);
        assert_eq!(layout.hit(30., 25.), None);
        assert_eq!(layout.hit(30., 80.), Some(Button::Mute));
        assert_eq!(layout.hit(207., 447.), Some(Button::Play));
        assert!(layout.bottom <= 895. - 34.);
        assert_eq!(Layout::new(414., 233., false, true).hit(30., 27.), Some(Button::Mute));
    }
}
