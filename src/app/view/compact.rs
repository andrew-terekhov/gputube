//! The compact (phone) layout's own pieces: the tab bar at the bottom, the bar of the playing
//! video over it, and the slim header of the list page.
use super::*;

/// Height of the bottom tab bar and of the playing bar.
const NAV_H: f32 = 56.;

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
        let home = item("nav-home".into(), "home", "Home", !self.compact_watch && (self.tab == Tab::Home || (!self.cfg.has_auth() && self.tab == Tab::Subscriptions)))
            .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| this.select_tab(Tab::Home, cx));
        let shorts = self.settings.shorts.then(|| item("nav-shorts".into(), "shorts", "Shorts", !self.compact_watch && self.tab == Tab::Shorts)
            .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| this.select_tab(Tab::Shorts, cx)));
        let feed = (self.cfg.has_auth() && tabs.contains(&Tab::Subscriptions)).then(|| {
            item("nav-feed".into(), "subscriptions", if self.compact_watch { "Subs" } else { "Subscriptions" }, !self.compact_watch && self.tab == Tab::Subscriptions)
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
        let collapse = self.compact_watch.then(|| {
            item("nav-collapse".into(), "collapse", "Minimize", true)
                .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| {
                    this.compact_page(false);
                    cx.notify();
                })
        });
        div()
            .flex()
            .flex_none()
            .h(px(NAV_H))
            .border_t_1()
            .border_color(themed(BORDER))
            .bg(themed(PANEL))
            .child(home)
            .children(shorts)
            .children(feed)
            .child(search)
            .child(item("nav-you".into(), "you", "You", personal && !self.compact_watch)
                .on_click_hinted(&self.hint_reg(), cx, move |this, _, _, cx| this.select_tab(you, cx)))
            .children(collapse)
    }

    /// On the list page while a video is open: its picture, title and a play / pause button.
    /// A tap opens the player page.
    pub(crate) fn render_mini_player(&mut self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        // Keep the source thumbnail visible for the first frame when expanding. The native video
        // surface is held until its animation canvas places it at this same position.
        let transition_source = self.compact_watch
            && self.compact_transition.is_some_and(|t| t.from.w < 100.);
        let video = self.current.clone().filter(|_| !self.compact_watch || transition_source)?;
        let (paused, pos, dur) = match &self.casting {
            Some(cast) => cast.status.as_ref().map(|s| (s.paused, s.position, s.duration)),
            None => self.state.as_ref().map(|s| (s.paused, s.position, s.duration)),
        }.unwrap_or((true, 0., 0.));
        let thumb = self.video_thumb(&video, 71., 40., px(4.), cx);
        let (title, _) = self.shown_title(&video, cx);
        Some(
            div().relative().flex_none().child(
                div()
                    .id("mini-player")
                    .flex()
                    .items_center()
                    .gap_3()
                    .h(px(NAV_H))
                    .px_3()
                    .border_t_1()
                    .border_color(themed(BORDER))
                    .bg(themed(PANEL))
                    .cursor_pointer()
                    .child(thumb)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_sm().text_color(themed(TEXT)).truncate().child(title))
                            .children(video.channel.clone().map(|c| div().text_xs().text_color(themed(MUTED)).truncate().child(c))),
                    )
                    .child(
                        div()
                            .id("mini-pause")
                            .flex_none()
                            .p(px(12.))
                            .rounded_md()
                            .child(svg().path(icons::path(if paused { "play" } else { "pause" })).size(px(22.)).text_color(themed(TEXT)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.pause_toggle(cx);
                            })),
                    )
                    .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, ev: &gpui::MouseDownEvent, _, _| {
                        this.mini_swipe_start = Some(ev.position);
                        this.mini_swipe_active = false;
                    }))
                    .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| {
                        this.compact_page(true);
                        cx.notify();
                    })
                    .on_scroll_wheel(cx.listener(|this, ev: &gpui::ScrollWheelEvent, _, cx| {
                        if !ev.delta.precise() { return; }
                        if matches!(ev.touch_phase, gpui::TouchPhase::Started) {
                            this.mini_touch_swipe = SwipeMotion::default();
                        }
                        let dy = f32::from(ev.delta.pixel_delta(px(1.)).y);
                        if dy >= 0. { return; }
                        cx.stop_propagation();
                        if this.mini_touch_swipe.push(dy, -1., 20.) {
                            this.compact_page(true);
                            cx.notify();
                        }
                    })),
            ).when(!video.live && dur > 0., |d| d.child(
                div().absolute().bottom_0().left_0().h(px(2.)).bg(themed(ACCENT))
                    .w(relative((pos / dur).clamp(0., 1.) as f32)))),
        )
    }
}
