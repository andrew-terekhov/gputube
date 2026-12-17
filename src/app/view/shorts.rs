use super::*;
use gpui::{ScrollWheelEvent, TouchPhase};

use crate::app::shorts::ShortsSettle;

const SHORT_SLOP: f32 = 8.;
const SHORT_BACK_EDGE: f32 = 24.;
const SHORT_BACK_TRAVEL: f32 = 64.;
const SHORT_CAPTION_H: f32 = 56.;

impl GpuTube {
    fn shorts_height(window: &Window) -> f32 {
        (f32::from(window.viewport_size().height) - COMPACT_NAV_H).max(1.)
    }

    fn shorts_offset(&self, height: f32) -> f32 {
        let Some(session) = &self.shorts else { return 0. };
        if let Some(settle) = &session.settle {
            let progress = (settle.started.elapsed().as_secs_f32() / settle.duration.as_secs_f32()).min(1.);
            let eased = 1. - (1. - progress).powi(3);
            return settle.from + (-settle.step as f32 * height - settle.from) * eased;
        }
        let distance = session.gesture.distance;
        let step = if distance < 0. { 1 } else { -1 };
        if session.at(step).is_some() {
            distance.clamp(-height, height)
        } else {
            distance.signum() * (distance.abs() * 0.24).min(height * 0.16)
        }
    }

    fn shorts_begin_drag(&mut self, height: f32, cx: &mut Context<Self>) {
        let offset = self.shorts_offset(height);
        let Some(session) = self.shorts.as_mut() else { return };
        if session.settle.take().is_some() {
            let step = if offset < 0. { 1 } else { -1 };
            session.gesture.distance = if session.at(step).is_some() { offset } else { offset / 0.24 };
        }
        session.gesture.begin_vertical();
        cx.notify();
    }

    fn shorts_finish_drag(&mut self, height: f32, cancelled: bool, cx: &mut Context<Self>) {
        let offset = self.shorts_offset(height);
        let Some(session) = self.shorts.as_mut() else { return };
        let step = if offset < 0. { 1 } else { -1 };
        let retry = !cancelled && step > 0 && session.gesture.distance < -48. && session.at(step).is_none();
        let threshold = (height * 0.18).clamp(48., 120.);
        let step = if !cancelled && session.gesture.commits_page(offset, threshold) && session.at(step).is_some() {
            step
        } else {
            0
        };
        session.gesture = Default::default();
        if offset.abs() < 0.5 {
            session.settle = None;
        } else {
            let remainder = (offset + step as f32 * height).abs();
            session.settle = Some(ShortsSettle {
                from: offset,
                step,
                started: Instant::now(),
                duration: Duration::from_secs_f32((0.07 + 0.16 * remainder / height).clamp(0.07, 0.23)),
            });
        }
        if retry {
            self.ensure_shorts_continuation(cx);
        }
        cx.notify();
    }

    fn short_control_touch(event: &ScrollWheelEvent, window: &mut Window, cx: &mut gpui::App) {
        if event.touch_id.is_some() && matches!(event.touch_phase, TouchPhase::Started) {
            window.capture_touch_scroll(event, false, |_, _, _| {});
            cx.stop_propagation();
        }
    }

    fn shorts_touch(&mut self, event: &ScrollWheelEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = event.touch_id else { return };
        let height = Self::shorts_height(window);
        let delta = event.delta.pixel_delta(px(1.));
        if matches!(event.touch_phase, TouchPhase::Started) {
            if self.shorts.is_none() {
                return;
            }
            let horizontal = delta.x.abs() > delta.y.abs();
            let edge_back = horizontal && f32::from(event.position.x) <= SHORT_BACK_EDGE;
            if horizontal && !edge_back {
                return;
            }
            window.capture_touch_scroll(event, false, cx.listener(Self::shorts_touch));
            if !horizontal {
                self.shorts_begin_drag(height, cx);
            }
            if let Some(session) = &mut self.shorts {
                session.gesture.mouse_start = None;
                session.gesture.touch_id = Some(id);
                session.gesture.horizontal = horizontal;
                session.gesture.edge_back = edge_back;
                session.gesture.horizontal_distance = 0.;
            }
        }
        let Some(session) = self.shorts.as_mut().filter(|s| s.gesture.touch_id == Some(id)) else { return };
        match event.touch_phase {
            TouchPhase::Started | TouchPhase::Moved => {
                if session.gesture.edge_back {
                    session.gesture.horizontal_distance += f32::from(delta.x);
                } else {
                    session.gesture.track_vertical(session.gesture.distance + f32::from(delta.y));
                    cx.notify();
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled if session.gesture.edge_back => {
                let back = matches!(event.touch_phase, TouchPhase::Ended)
                    && session.gesture.horizontal_distance >= SHORT_BACK_TRAVEL;
                session.gesture.touch_id = None;
                if back {
                    self.leave_shorts(cx);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.shorts_finish_drag(height, matches!(event.touch_phase, TouchPhase::Cancelled), cx);
            }
            _ => {}
        }
        cx.stop_propagation();
    }

    pub(super) fn render_shorts_shell(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        if window.focused(cx).is_none() || self.search_focus.is_focused(window) {
            window.focus(&self.root_focus);
        }
        self.hint_targets.borrow_mut().clear();
        let finished = self.shorts.as_ref().and_then(|s| s.settle.as_ref())
            .is_some_and(|s| s.started.elapsed() >= s.duration);
        if finished {
            if let Some(settle) = self.shorts.as_mut().and_then(|s| s.settle.take()) {
                if settle.step != 0 {
                    self.step_short(settle.step, cx);
                }
            }
        } else if self.shorts.as_ref().is_some_and(|s| s.settle.is_some()) {
            window.request_animation_frame();
        }

        let height = Self::shorts_height(window);
        let offset = self.shorts_offset(height);
        let width = f32::from(window.viewport_size().width);
        let (ready, previous, current, next) = self.shorts.as_ref().map(|session| (
            offset.abs() < 0.5 && session.settle.is_none(),
            session.at(-1).cloned(),
            session.at(0).cloned(),
            session.at(1).cloned(),
        )).unwrap_or_default();
        #[cfg(target_os = "linux")]
        let can_clip = self.embed.as_ref().is_some_and(|embed| {
            matches!(&*embed.borrow(), Embed::Wayland(video) if video.can_clip())
        });
        #[cfg(not(target_os = "linux"))]
        let can_clip = false;
        let show_video = (ready || can_clip) && offset > -height + SHORT_CAPTION_H && offset < height
            && current.is_some() && self.state.is_some() && self.embed_content_allowed();
        if let Some(embed) = self.embed.as_ref().filter(|_| !show_video) {
            embed.borrow_mut().set_visible(false);
        }
        let generation = self.shorts.as_ref().map_or(0, |session| session.generation);
        let mut pages = div().id("short-pages").relative().flex_1().min_h_0().overflow_hidden().bg(gpui::black())
            .on_scroll_wheel(cx.listener(Self::shorts_touch))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                this.shorts_begin_drag(Self::shorts_height(window), cx);
                if let Some(session) = &mut this.shorts {
                    session.gesture.mouse_start = Some(event.position);
                    session.gesture.touch_id = None;
                    session.gesture.horizontal = false;
                    session.gesture.edge_back = f32::from(event.position.x) <= SHORT_BACK_EDGE;
                    session.gesture.moved = false;
                }
                cx.stop_propagation();
            }));
        if let Some(video) = current {
            pages = pages.child(self.short_page(&video, offset, (width, height), true, show_video, cx));
            if let Some(video) = previous {
                pages = pages.child(self.short_page(&video, offset - height, (width, height), false, false, cx));
            }
            if let Some(video) = next {
                pages = pages.child(self.short_page(&video, offset + height, (width, height), false, false, cx));
            }
        } else {
            let message = match &self.shorts_feed {
                Load::Failed(error) => error.clone(),
                Load::Ready(_) => "No Shorts.".into(),
                _ => "Loading Shorts…".into(),
            };
            let mut empty = div().size_full().flex().flex_col().items_center().justify_center().gap_3()
                .child(div().px_4().text_center().child(message));
            if matches!(self.shorts_feed, Load::Failed(_)) {
                empty = empty.child(self.chip("short-feed-retry", "Retry", true)
                    .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| this.load_tab(cx)));
            }
            pages = pages.child(empty);
        }
        let hints = self.hints.as_ref().map(|(targets, typed)| hint_labels(targets, typed));
        let shell = div().id(("shorts-shell", generation as usize)).size_full().relative().flex().flex_col().track_focus(&self.root_focus)
            .bg(gpui::black()).text_color(gpui::white())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.video_menu.is_some() || this.hints.is_some() || this.show_keys || this.kb_focus.is_some() {
                    this.shortcut(event, window, cx);
                    return;
                }
                match event.keystroke.key.as_str() {
                    "escape" => this.leave_shorts(cx),
                    "up" | "pagedown" => { this.step_short(1, cx); }
                    "down" | "pageup" => { this.step_short(-1, cx); }
                    "space" | "k" => this.short_toggle(cx),
                    _ => this.shortcut(event, window, cx),
                }
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                let Some(session) = this.shorts.as_mut() else { return };
                let Some(start) = session.gesture.mouse_start else { return };
                if !event.dragging() {
                    this.shorts_finish_drag(Self::shorts_height(window), true, cx);
                    return;
                }
                let dx = f32::from(event.position.x - start.x);
                let dy = f32::from(event.position.y - start.y);
                if !session.gesture.moved && dx.abs().max(dy.abs()) > SHORT_SLOP {
                    session.gesture.moved = true;
                    session.gesture.horizontal = dx.abs() > dy.abs();
                }
                if session.gesture.moved && !session.gesture.horizontal {
                    session.gesture.track_vertical(session.gesture.start_offset + dy);
                    cx.notify();
                }
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _: &gpui::MouseUpEvent, window, cx| {
                if this.shorts.as_ref().is_some_and(|s| s.gesture.mouse_start.is_some()) {
                    this.shorts_finish_drag(Self::shorts_height(window), true, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, event: &gpui::MouseUpEvent, window, cx| {
                let Some(session) = this.shorts.as_mut() else { return };
                let Some(start) = session.gesture.mouse_start else { return };
                let dx = f32::from(event.position.x - start.x);
                let dy = f32::from(event.position.y - start.y);
                let horizontal = if session.gesture.moved { session.gesture.horizontal } else { dx.abs() > dy.abs() };
                let dragged = session.gesture.moved || window.mouse_click_cancelled();
                if horizontal && session.gesture.edge_back && dx >= SHORT_BACK_TRAVEL {
                    this.leave_shorts(cx);
                    cx.stop_propagation();
                    return;
                }
                if dragged && !horizontal {
                    session.gesture.track_vertical(session.gesture.start_offset + dy);
                }
                this.shorts_finish_drag(Self::shorts_height(window), !dragged || horizontal, cx);
                if dragged {
                    cx.stop_propagation();
                }
            }))
            .child(pages)
            .child(self.render_bottom_nav(cx))
            .children(self.render_video_menu(window, cx))
            .children(self.render_toasts())
            .children(self.show_keys.then(|| self.render_cheatsheet(cx)))
            .children(hints);
        div().size_full().child(shell)
    }

    fn short_toggle(&mut self, cx: &mut Context<Self>) {
        if self.state.as_ref().is_some_and(|state| !state.ended) {
            self.pause_toggle(cx);
            cx.notify();
        } else if !self.loading {
            self.retry_short(cx);
        }
    }

    fn short_page(&mut self, video: &Video, y: f32, (width, height): (f32, f32), current: bool, live: bool, cx: &mut Context<Self>) -> gpui::Div {
        let mut picture = div().relative().flex_1().min_h_0().overflow_hidden();
        let hq_key = format!("{}-hq", video.id);
        let preview = match self.thumb(&hq_key, Some(video.thumb_url_hq()), cx) {
            Thumb::Missing => self.thumb(&video.id, Some(video.thumb_url()), cx),
            preview => preview,
        };
        if let Thumb::Ready(path) = preview {
            let picture_height = (height - SHORT_CAPTION_H).max(0.);
            // Landscape Shorts thumbnails can have a centered 9:16 frame with baked-in side bars.
            // Cover a portrait box first, then clip to the visible video area.
            let preview_height = picture_height.max(width * 16. / 9.);
            picture = picture.child(img(path).absolute().left_0().top(px((picture_height - preview_height) / 2.))
                .w_full().h(px(preview_height)).object_fit(ObjectFit::Cover));
        }
        if let Some(embed) = self.embed.clone().filter(|_| live) {
            #[cfg(target_os = "linux")]
            let clipped = matches!(&*embed.borrow(), Embed::Wayland(video) if video.can_clip());
            #[cfg(not(target_os = "linux"))]
            let clipped = false;
            if clipped && y.abs() >= 0.5 {
                #[cfg(target_os = "linux")]
                {
                    picture = picture.child(canvas(|_, _, _| {}, move |bounds, _, window, _| {
                        let scale = window.scale_factor();
                        let device = |value: Pixels| (f32::from(value) * scale).round() as i32;
                        let x = device(bounds.origin.x);
                        let y = device(bounds.origin.y);
                        let width = device(bounds.origin.x + bounds.size.width) - x;
                        let picture_height = device(bounds.origin.y + bounds.size.height) - y;
                        let viewport = window.viewport_size();
                        let win = (device(viewport.width).max(0) as u32, device(viewport.height).max(0) as u32);
                        if let Embed::Wayland(video) = &mut *embed.borrow_mut() {
                            video.place_clipped((x, y, width.max(0) as u32, picture_height.max(0) as u32),
                                scale, win, (0, (height * scale).round() as i32));
                            video.set_visible(true);
                        }
                    }).absolute().inset_0());
                }
            } else {
                picture = picture.child(Self::embedded_video_canvas(embed, Some(true)));
            }
        }
        let more = svg().path(icons::path("more")).size(px(22.)).text_color(gpui::white());
        let more = if current && y.abs() < 0.5 {
            let selected = video.clone();
            if !self.loading && self.state.is_none() {
                picture = picture.child(div().absolute().bottom_2().left_2().child(
                    self.chip("short-retry", "Retry", true)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_scroll_wheel(Self::short_control_touch)
                        .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| {
                            this.retry_short(cx);
                            cx.stop_propagation();
                        }),
                ));
            }
            div().id("short-more").flex_none().p(px(9.)).cursor_pointer().tooltip(tip_left("More"))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(more)
                .on_click_hinted(&self.hint_reg(), cx, move |this, event, window, cx| {
                    this.open_video_menu(selected.clone(), None, event.position(), window, cx);
                    cx.stop_propagation();
                })
                .into_any_element()
        } else {
            div().flex_none().p(px(9.)).child(more).into_any_element()
        };
        let title = if video.title.is_empty() || video.title == video.id { "Short".to_string() } else { video.title.clone() };
        let picture = if current && y.abs() < 0.5 {
            picture.id("short-picture")
                .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| this.short_toggle(cx))
                .into_any_element()
        } else {
            picture.into_any_element()
        };
        div().absolute().top(px(y)).left_0().w_full().h(px(height)).flex().flex_col().bg(gpui::black())
            .child(picture)
            .child(div().flex().flex_none().h(px(SHORT_CAPTION_H)).items_center().overflow_hidden().px_3()
                .child(div().flex_1().min_w_0()
                    .children(video.channel.clone().map(|channel| div().text_sm().font_weight(gpui::FontWeight::BOLD).truncate().child(channel)))
                    .child(div().text_sm().truncate().child(title)))
                .child(more))
    }
}
