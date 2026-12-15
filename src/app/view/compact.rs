//! The compact (phone) layout's own pieces: the tab bar at the bottom, the bar of the playing
//! video over it, and the slim header of the list page.
use super::*;

/// Height of the bottom tab bar and of the playing bar.
const NAV_H: f32 = 56.;

impl GpuTube {
    /// The list page's header: the tab's name, search and refresh.
    pub(crate) fn render_compact_header(&self, label: String, cx: &mut Context<Self>) -> gpui::Div {
        let icon = |id: &'static str, icon: &'static str| {
            div()
                .id(id)
                .flex_none()
                .p(px(10.))
                .rounded_md()
                .cursor_pointer()
                .hover(|d| d.bg(themed(HOVER)))
                .child(svg().path(icons::path(icon)).size(px(20.)).text_color(themed(MUTED)))
        };
        div()
            .flex()
            .items_center()
            .h(px(48.))
            .px_3()
            .border_b_1()
            .border_color(themed(BORDER))
            .child(div().flex_1().min_w_0().truncate().text_lg().font_weight(gpui::FontWeight::BOLD).child(label))
            .child(icon("search-open", "search").on_click_hinted(&self.hint_reg(), cx, |this, _, window, cx| this.open_search(window, cx)))
            .child(icon("refresh", "refresh").on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| this.load_tab(cx)))
    }

    /// The tabs as a bar at the bottom, with the player page as the last one while a video is open.
    pub(crate) fn render_bottom_nav(&self, cx: &mut Context<Self>) -> gpui::Div {
        let auth = self.cfg.has_auth();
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
        let tabs = self.tab_list().into_iter().filter(|t| *t != Tab::Search).map(|tab| {
            let (icon, label) = match tab {
                Tab::Subscriptions if auth => ("home", "Subscriptions"),
                Tab::Subscriptions => ("home", "Home"),
                Tab::Playlists => ("save", "Playlists"),
                Tab::History => ("recent", "History"),
                Tab::Downloads => ("download", "Downloads"),
                Tab::Settings if auth => ("settings", "Settings"),
                Tab::Settings => ("settings", "Sign in"),
                Tab::Search => ("search", "Search"),
            };
            let active = !self.compact_watch && (self.tab == tab || (self.tab == Tab::Search && tab == self.prev_tab));
            item(format!("nav-{label}").into(), icon, label, active)
                .on_click_hinted(&self.hint_reg(), cx, move |this, _, _, cx| this.select_tab(tab, cx))
        })
        .collect::<Vec<_>>();
        let player = self.current.is_some().then(|| {
            item("nav-player".into(), "play", "Player", self.compact_watch).on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| {
                this.compact_page(true);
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
            .children(tabs)
            .children(player)
    }

    /// On the list page while a video is open: its picture, title and a play / pause button.
    /// A tap opens the player page.
    pub(crate) fn render_mini_player(&mut self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let video = self.current.clone().filter(|_| !self.compact_watch)?;
        let paused = self.state.as_ref().is_none_or(|s| s.paused);
        let thumb = self.video_thumb(&video, 71., 40., px(4.), cx);
        let (title, _) = self.shown_title(&video, cx);
        Some(
            div().flex_none().child(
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
                            .p(px(10.))
                            .rounded_md()
                            .child(svg().path(icons::path(if paused { "play" } else { "pause" })).size(px(22.)).text_color(themed(TEXT)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.pause_toggle(cx);
                            })),
                    )
                    .on_click_hinted(&self.hint_reg(), cx, |this, _, _, cx| {
                        this.compact_page(true);
                        cx.notify();
                    }),
            ),
        )
    }
}
