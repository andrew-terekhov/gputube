use super::*;
use gpui::{DispatchPhase, MouseUpEvent, ScrollWheelEvent, TouchPhase};

impl GpuTube {
    pub(super) fn player_gesture_capture(cx: &Context<Self>) -> impl IntoElement {
        let press = cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
            if event.button == MouseButton::Left && this.player_gesture.is_some() {
                this.finish_player_gesture(true, false, window, cx);
            }
        });
        let moving = cx.listener(|this, event: &MouseMoveEvent, window, cx| {
            if this.player_gesture.is_some() && event.pressed_button == Some(MouseButton::Left) {
                this.move_player_gesture(event.position, window, cx);
                cx.stop_propagation();
            }
        });
        let release = cx.listener(|this, event: &MouseUpEvent, window, cx| {
            if this.player_gesture.is_some() && event.button == MouseButton::Left {
                this.move_player_gesture(event.position, window, cx);
                this.finish_player_gesture(false, !window.mouse_click_cancelled(), window, cx);
                cx.stop_propagation();
            }
        });
        canvas(|_, _, _| {}, move |_, _, window, _| {
            window.on_mouse_event(move |event, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    press(event, window, cx);
                }
            });
            window.on_mouse_event(move |event, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    moving(event, window, cx);
                }
            });
            window.on_mouse_event(move |event, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    release(event, window, cx);
                }
            });
        })
        .absolute()
        .w(px(0.)).h(px(0.))
    }

    pub(super) fn begin_player_gesture(
        &mut self,
        target: PlayerGestureTarget,
        start: gpui::Point<Pixels>,
        clicks: usize,
    ) {
        let initial_progress = self.compact_progress();
        self.player_gesture = Some(PlayerGesture {
            target,
            start,
            position: start,
            clicks,
            axis: PlayerGestureAxis::Pending,
            tap_cancelled: false,
            initial_progress,
            initial_watch: self.compact_watch,
            sample: Instant::now(),
            velocity: 0.,
        });
        if self.compact_transition.is_some() && target == PlayerGestureTarget::Mini {
            self.compact_transition = Some(CompactTransition::Dragging(initial_progress));
        }
    }

    pub(super) fn start_player_touch(
        &mut self,
        target: PlayerGestureTarget,
        event: &ScrollWheelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.touch_id.is_none() || !matches!(event.touch_phase, TouchPhase::Started) {
            return;
        }
        self.begin_player_gesture(target, event.position, 1);
        window.capture_touch_scroll(event, false, cx.listener(Self::player_touch));
        self.player_touch(event, window, cx);
        cx.stop_propagation();
    }

    fn player_touch(&mut self, event: &ScrollWheelEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.touch_phase {
            TouchPhase::Started | TouchPhase::Moved => {
                if let Some(gesture) = &self.player_gesture {
                    let position = gesture.position + event.delta.pixel_delta(px(1.));
                    self.move_player_gesture(position, window, cx);
                }
            }
            TouchPhase::Ended => self.finish_player_gesture(false, false, window, cx),
            TouchPhase::Cancelled => self.finish_player_gesture(true, false, window, cx),
            _ => {}
        }
    }

    fn move_player_gesture(
        &mut self,
        position: gpui::Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mut gesture) = self.player_gesture.take() else { return };
        let delta = position - gesture.start;
        let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
        if gesture.target != PlayerGestureTarget::Blocked && dx.hypot(dy) > 10. {
            gesture.tap_cancelled = true;
        }
        if gesture.tap_cancelled && gesture.axis == PlayerGestureAxis::Pending {
            if dx.abs() > dy.abs() * 1.2 {
                gesture.axis = PlayerGestureAxis::Horizontal;
            } else if dy.abs() > dx.abs() * 1.2 {
                gesture.axis = PlayerGestureAxis::Vertical;
            }
        }
        let now = Instant::now();
        let delta_y = f32::from(position.y - gesture.position.y);
        if delta_y != 0. {
            let elapsed = now.duration_since(gesture.sample).as_secs_f32();
            gesture.velocity = (delta_y / elapsed.max(0.008)).clamp(-3000., 3000.);
            gesture.sample = now;
        }
        gesture.position = position;
        match (gesture.target, gesture.axis) {
            (
                PlayerGestureTarget::Video | PlayerGestureTarget::Preview | PlayerGestureTarget::Mini,
                PlayerGestureAxis::Vertical,
            ) => {
                let from = self.compact_video_rect(true);
                let to = self.compact_video_rect(false);
                let rect = from.interpolate(to, gesture.initial_progress);
                let anchor = ((f32::from(gesture.start.y) - rect.y) / rect.h.max(1.)).clamp(0., 1.);
                let progress = (gesture.initial_progress + dy / self.compact_drag_distance(anchor)).clamp(0., 1.);
                if progress != gesture.initial_progress || self.compact_transition.is_some() {
                    self.compact_transition = Some(CompactTransition::Dragging(progress));
                    self.controls_since = None;
                    cx.notify();
                }
            }
            (PlayerGestureTarget::Seek, PlayerGestureAxis::Horizontal) => {
                if let Some(point) = self.video_gesture_point(position, window) {
                    self.video_gesture_seek(point, cx);
                }
            }
            _ => {}
        }
        self.player_gesture = Some(gesture);
    }

    fn finish_player_gesture(
        &mut self,
        cancelled: bool,
        mouse_tap: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(gesture) = self.player_gesture.take() else { return };
        if gesture.target == PlayerGestureTarget::Blocked {
            return;
        }
        let progress = self.compact_progress();
        if !cancelled && mouse_tap && !gesture.tap_cancelled {
            match gesture.target {
                PlayerGestureTarget::Mini => self.settle_compact_page(true, progress, 0.),
                PlayerGestureTarget::MiniPause | PlayerGestureTarget::MiniClose => {
                    let rect = self.compact_video_rect(true).interpolate(self.compact_video_rect(false), progress);
                    if Self::compact_overlay_target(rect, true, gesture.position) == gesture.target {
                        if gesture.target == PlayerGestureTarget::MiniPause {
                            self.pause_toggle(cx);
                        } else {
                            self.close_mini_player(cx);
                        }
                    }
                }
                PlayerGestureTarget::Preview => {
                    if self.can_play_preview() {
                        if let Some(video) = self.current.clone() {
                            self.play(video, None, cx);
                        }
                    }
                }
                PlayerGestureTarget::Video | PlayerGestureTarget::Control | PlayerGestureTarget::Seek => {
                    if self.state.is_some() {
                        if let Some(point) = self.video_gesture_point(gesture.start, window) {
                            self.video_tap(point, gesture.clicks > 1, cx);
                        }
                    }
                }
                PlayerGestureTarget::Blocked => {}
            }
        } else if self.compact_transition.is_some() {
            let velocity = if gesture.sample.elapsed() < Duration::from_millis(100) { gesture.velocity } else { 0. };
            let travelled = f32::from(gesture.position.y - gesture.start.y).abs();
            let projected = progress + velocity * 0.14 / self.compact_drag_distance(0.5);
            let watch = if cancelled || gesture.axis != PlayerGestureAxis::Vertical || travelled < 16. {
                gesture.initial_watch
            } else if progress <= 0. {
                true
            } else if progress >= 1. {
                false
            } else if velocity.abs() > 425. {
                velocity < 0.
            } else if gesture.initial_watch {
                projected < 0.32
            } else {
                projected < 0.81
            };
            self.settle_compact_page(watch, progress, velocity);
        }
        cx.notify();
    }

    pub(super) fn can_play_preview(&self) -> bool {
        !self.pip
            && self.casting.is_none()
            && !self.loading
            && self.state.is_none()
            && self.settings.video_controls
    }

    pub(super) fn compact_screen_target(
        &self,
        position: gpui::Point<Pixels>,
        window: &Window,
    ) -> PlayerGestureTarget {
        if self.can_play_preview() {
            PlayerGestureTarget::Preview
        } else if self.state.is_some() {
            self.video_gesture_point(position, window)
                .map_or(PlayerGestureTarget::Video, |point| self.video_gesture_target(point))
        } else {
            PlayerGestureTarget::Video
        }
    }

    pub(super) fn video_gesture_point(&self, position: gpui::Point<Pixels>, window: &Window) -> Option<(i32, i32)> {
        let embed = self.embed.as_ref()?;
        Some(embed.borrow().video_point(f32::from(position.x), f32::from(position.y), window.scale_factor()))
    }
}
