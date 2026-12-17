//! Navigation and the floating player in the compact layout.
use super::*;

impl GpuTube {
    /// The feed header or personal section switcher.
    pub(crate) fn render_compact_header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let icon = |id: &'static str, icon: &'static str| {
            div()
                .id(id)
                .flex_none()
                .p(px(12.))
                .rounded_md()
                .cursor_pointer()
                .hover(|d| d.bg(themed(HOVER)))
                .child(svg().path(icons::path(icon)).size(px(20.)).text_color(themed(MUTED)))
        };
        let feed = matches!(self.tab, Tab::Home | Tab::Shorts | Tab::Subscriptions);
        let header = div()
            .flex()
            .items_center()
            .h(px(48.))
            .px_3()
            .gap_1()
            .when(feed, |d| d.child(div().flex().items_center().justify_center().w(px(32.)).h(px(22.))
                .rounded_md().bg(themed(ACCENT))
                .child(svg().path(icons::path("play")).size(px(16.)).text_color(themed(ON_ACCENT)))))
            .child(div().flex_1().min_w_0().truncate().text_lg().font_weight(gpui::FontWeight::BOLD).child(match self.tab { Tab::Home => "GPUTube", Tab::Shorts => "Shorts", Tab::Subscriptions if !self.cfg.has_auth() => "GPUTube", Tab::Subscriptions => "Subscriptions", Tab::Search => "Search", _ => "You" }))
            .when(!matches!(self.tab, Tab::Settings | Tab::Downloads), |d| d.child(
                icon("refresh", "refresh").on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| this.load_tab(cx))))
            .child(icon("search-open", "search").on_click_hinted(&self.hint_reg(), cx, |this, _, window, cx| this.open_search(window, cx)));
        if feed || self.tab == Tab::Search {
            return header;
        }
        let mut sections = div().flex().flex_wrap().px_2().gap_1();
        for tab in self.tab_list() {
            let name = match tab {
                Tab::Playlists => "Playlists",
                Tab::History => "History",
                Tab::Downloads => "Downloads",
                Tab::Settings => "Settings",
                _ => continue,
            };
            let active = tab == self.tab;
            sections = sections.child(div().id(name).flex().items_center().h(px(44.)).cursor_pointer()
                .child(div().rounded_lg().px_2().py_1().text_xs()
                    .bg(themed(if active { TEXT } else { HOVER }))
                    .text_color(themed(if active { BG } else { TEXT })).child(name))
                .on_click_hinted(&self.hint_reg(), cx, move |this, _, _, cx| this.select_tab(tab, cx)));
        }
        div().flex().flex_col().child(header).child(sections)
    }

    /// Keep the feed, search and personal sections accessible while watching.
    pub(crate) fn render_bottom_nav(&self, cx: &mut Context<Self>) -> gpui::Div {
        let item = |id: SharedString, icon: &'static str, label: &'static str, active: bool| {
            let color = if active { themed(TEXT) } else { themed(MUTED) };
            div()
                .id(id)
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .cursor_pointer()
                .child(svg().path(icons::path(icon)).size(px(22.)).text_color(color))
                .child(div().text_size(px(10.)).text_color(color).truncate().child(label))
        };
        let tabs = self.tab_list();
        let home = item("nav-home".into(), "home", "Home", self.shorts.is_none() && !self.compact_watch && (self.tab == Tab::Home || (!self.cfg.has_auth() && self.tab == Tab::Subscriptions)))
            .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| this.select_tab(Tab::Home, cx));
        let shorts = self.settings.shorts.then(|| item("nav-shorts".into(), "shorts", "Shorts", self.shorts.is_some() || (!self.compact_watch && self.tab == Tab::Shorts))
            .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| this.select_tab(Tab::Shorts, cx)));
        let feed = (self.cfg.has_auth() && tabs.contains(&Tab::Subscriptions)).then(|| {
            item("nav-feed".into(), "subscriptions", if self.compact_watch { "Subs" } else { "Subscriptions" }, self.shorts.is_none() && !self.compact_watch && self.tab == Tab::Subscriptions)
                .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| {
                    this.subs.open = None;
                    this.select_tab(Tab::Subscriptions, cx);
                })
        });
        let personal = !matches!(self.tab, Tab::Home | Tab::Shorts | Tab::Subscriptions | Tab::Search);
        let you = if personal { self.tab } else {
            tabs.into_iter().find(|t| *t != Tab::Subscriptions).unwrap_or(Tab::Settings)
        };
        let search = item("nav-search".into(), "search", "Search", !self.compact_watch && self.tab == Tab::Search)
            .on_click_hinted(&self.hint_reg(), cx, |this, _, window, cx| this.open_search(window, cx));
        let collapse = (self.compact_watch && self.shorts.is_none()).then(|| {
            item("nav-collapse".into(), "collapse", "Minimize", true)
                .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| {
                    this.compact_page(false);
                    cx.notify();
                })
        });
        div()
            .flex()
            .flex_none()
            .h(px(COMPACT_NAV_H))
            .border_t_1()
            .border_color(themed(BORDER))
            .bg(themed(PANEL))
            .child(home)
            .children(shorts)
            .children(feed)
            .child(search)
            .child(item("nav-you".into(), "you", "You", personal && self.shorts.is_none() && !self.compact_watch)
                .on_click_hinted(&self.hint_reg(), cx, move |this, _, _, cx| this.select_tab(you, cx)))
            .children(collapse)
    }

    pub(super) fn render_compact_video(
        &mut self,
        rect: CompactVideoRect,
        progress: f32,
        moving: bool,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<gpui::Div>> {
        let video = self.current.clone()?;
        let paused = match &self.casting {
            Some(cast) => cast.status.as_ref().is_none_or(|s| s.paused),
            None => self.state.as_ref().is_none_or(|s| s.paused),
        };
        let thumb = self.video_thumb(&video, rect.w, rect.h, px(0.), cx);
        let visible = self.embed_content_allowed()
            && self.channel_menu.is_none()
            && self.playlist_menu.is_none()
            && self.video_menu.is_none()
            && self.hints.is_none()
            && !self.quit_prompt;
        let mini = !moving && !self.compact_watch;
        let show_controls = mini || progress > 0.6;
        let hints = self.hint_reg();
        let icon = |name| svg().path(icons::path(name)).size(px(20.)).text_color(themed(TEXT));
        let controls = div()
            .flex()
            .h(px(MINI_CONTROL_H))
            .bg(themed(PANEL))
            .opacity(((progress - 0.6) / 0.4).clamp(0., 1.))
            .child(div().id("mini-pause").flex_1().h_full().flex().items_center().justify_center()
                .tooltip(tip(if paused { "Play" } else { "Pause" }))
                .child(icon(if paused { "play" } else { "pause" }))
                .on_scroll_wheel(cx.listener(|this, event: &gpui::ScrollWheelEvent, window, cx| {
                    this.start_player_touch(PlayerGestureTarget::MiniPause, event, window, cx);
                }))
                .when(mini, |d| d.on_click_hinted(&hints, cx, |this, _, _, cx| this.pause_toggle(cx))))
            .child(div().id("mini-close").flex_1().h_full().flex().items_center().justify_center()
                .tooltip(tip("Close player"))
                .child(icon("close"))
                .on_scroll_wheel(cx.listener(|this, event: &gpui::ScrollWheelEvent, window, cx| {
                    this.start_player_touch(PlayerGestureTarget::MiniClose, event, window, cx);
                }))
                .when(mini, |d| d.on_click_hinted(&hints, cx, |this, _, _, cx| this.close_mini_player(cx))));
        let surface = div()
            .id("mini-video")
            .relative()
            .w_full()
            .h(px(rect.h))
            .bg(gpui::black())
            .child(thumb)
            .children(self.embed.clone().map(|embed| Self::embedded_video_canvas(embed, Some(visible))))
            .on_scroll_wheel(cx.listener(|this, event: &gpui::ScrollWheelEvent, window, cx| {
                this.start_player_touch(PlayerGestureTarget::Mini, event, window, cx);
            }))
            .when(mini, |d| d.on_click_hinted(&hints, cx, |this, _, _, cx| {
                this.compact_page(true);
                cx.notify();
            }));
        Some(
            div()
                .id("compact-video")
                .absolute()
                .left(px(rect.x))
                .top(px(rect.y))
                .w(px(rect.w))
                .rounded_md()
                .overflow_hidden()
                .occlude()
                .cursor_pointer()
                .child(surface)
                .when(show_controls, |d| d.child(controls))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                        this.begin_player_gesture(Self::compact_overlay_target(rect, show_controls, ev.position), ev.position, ev.click_count);
                        cx.stop_propagation();
                    }),
                ),
        )
    }

    pub(super) fn compact_overlay_target(
        rect: CompactVideoRect,
        controls: bool,
        position: gpui::Point<Pixels>,
    ) -> PlayerGestureTarget {
        let x = f32::from(position.x) - rect.x;
        let y = f32::from(position.y) - rect.y;
        let height = rect.h + if controls { MINI_CONTROL_H } else { 0. };
        if x < 0. || x >= rect.w || y < 0. || y >= height {
            PlayerGestureTarget::Blocked
        } else if controls && y >= rect.h {
            if x < rect.w * 0.5 { PlayerGestureTarget::MiniPause } else { PlayerGestureTarget::MiniClose }
        } else {
            PlayerGestureTarget::Mini
        }
    }

    pub(super) fn close_mini_player(&mut self, cx: &mut Context<Self>) {
        if self.casting.is_some() {
            self.stop_cast(cx);
        }
        self.history.save();
        self.player_generation = self.player_generation.wrapping_add(1);
        self.player.stop();
        self.current = None;
        self.state = None;
        self.loading = false;
        self.ended = None;
        self.seek_target = None;
        self.pip = false;
        self.pip_resume = None;
        self.controls_since = None;
        self.compact_page(false);
        cx.notify();
    }
}
