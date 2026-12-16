use super::*;

impl GpuTube {
    pub(crate) fn compact_size(window: &Window) -> bool {
        let size = window.viewport_size();
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        w < 600. || h < 500. || h > w * 1.2
    }

    /// Compact layout for a window narrower than 600 px, lower than 500 px or taller than wide
    /// (a phone, either way round). Called
    /// every frame. A handler that shows a column clears its collapse flag: with both clear,
    /// the page that was hidden is the one asked for.
    pub(crate) fn update_compact(&mut self, window: &Window) {
        let size = window.viewport_size();
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let compact = Self::compact_size(window);
        if self.compact_transition.is_some()
            && ((w - self.compact_w).abs() > 1. || (h - self.compact_h).abs() > 1.)
        {
            self.compact_transition = None;
            self.sync_embed();
        }
        (self.compact_w, self.compact_h) = (w, h);
        // A phone turned on its side while a video plays on the player page goes fullscreen, and
        // back upright leaves it again, as YouTube's app does.
        let landscape = w > h;
        if self.landscape.is_some_and(|was| was != landscape) && (compact || self.auto_fullscreen) {
            let playing = self.state.is_some() && self.casting.is_none() && !self.pip;
            if landscape && compact && self.compact_watch && playing && !self.fullscreen {
                self.player.set_fullscreen(true);
                self.auto_fullscreen = true;
            } else if !landscape && self.auto_fullscreen {
                self.player.set_fullscreen(false);
                self.auto_fullscreen = false;
            }
        }
        if !self.fullscreen && !landscape {
            self.auto_fullscreen = false;
        }
        self.landscape = Some(landscape);
        self.player.set_touch(if compact { window.scale_factor() } else { 0. });
        if compact != self.compact {
            self.compact = compact;
            self.compact_transition = None;
            if compact {
                self.compact_watch = false;
                self.left_collapsed = false;
                self.right_collapsed = true;
                self.sync_embed();
            } else {
                self.compact_watch = false;
                self.left_collapsed = false;
                self.right_collapsed = false;
                self.sync_embed();
            }
        } else if compact && self.left_collapsed == self.right_collapsed {
            self.compact_page(!self.compact_watch);
        } else if compact {
            self.compact_watch = self.left_collapsed;
        }
        let _ = self.compact_transition_rect();
        if self.compact_transition.is_some() {
            window.request_animation_frame();
        }
    }

    /// Compact layout held upright: the video across the width, the rest under it.
    pub(crate) fn compact_tall(&self) -> bool {
        self.compact && self.compact_h >= self.compact_w
    }

    /// Compact layout: show the player page (`watch`) or the list.
    pub(crate) fn compact_page(&mut self, watch: bool) {
        let mut animated = false;
        if watch != self.compact_watch {
            let now = Instant::now();
            let can_animate = self.compact
                && self.compact_tall()
                && !self.fullscreen
                && self.current.is_some()
                && self.embed.is_some()
                && self.embed_content_allowed();
            if can_animate {
                animated = true;
                let from = self.compact_transition
                    .and_then(|transition| transition.rect(now))
                    .unwrap_or_else(|| self.compact_video_rect(self.compact_watch));
                let to = self.compact_video_rect(watch);
                self.compact_transition = Some(CompactTransition { from, to, started: now });
                // Expanding from the mini-player starts with mpv hidden. Hold its old full-size
                // surface until the first animation canvas has placed it at the thumbnail.
                if watch {
                    if let Some(embed) = &self.embed {
                        let mut embed = embed.borrow_mut();
                        embed.resized();
                        embed.set_visible(false);
                    }
                }
            } else {
                self.compact_transition = None;
            }
        }
        self.compact_watch = watch;
        self.left_collapsed = watch;
        self.right_collapsed = !watch;
        if !animated {
            self.sync_embed();
        }
    }

    fn compact_video_rect(&self, watch: bool) -> CompactVideoRect {
        if watch {
            let h = if self.current.as_ref().is_some_and(|video| video.short) {
                (self.compact_w * 16. / 9.)
                    .min(self.compact_h - 300.)
                    .max(self.compact_w * 9. / 16.)
            } else {
                (self.compact_w * 9. / 16.).round()
            };
            CompactVideoRect {
                x: 0.,
                y: 0.,
                w: self.compact_w,
                h: h.round(),
            }
        } else {
            // The mini-player's 71×40 thumbnail is centered in its 56 px bar, with 12 px
            // horizontal padding; the 56 px navigation bar sits immediately beneath it.
            CompactVideoRect {
                x: 12.,
                y: self.compact_h - 2. * 56. + 8.,
                w: 71.,
                h: 40.,
            }
        }
    }

    /// The rectangle to use for the moving video overlay this frame. Also expires the transition
    /// and restores normal embedded-video visibility when it reaches its destination.
    pub(crate) fn compact_transition_rect(&mut self) -> Option<CompactVideoRect> {
        if self.fullscreen || !self.compact || !self.compact_tall() {
            if self.compact_transition.take().is_some() {
                self.sync_embed();
            }
            return None;
        }
        let transition = self.compact_transition?;
        match transition.rect(Instant::now()) {
            Some(rect) => Some(rect),
            None => {
                self.compact_transition = None;
                self.sync_embed();
                None
            }
        }
    }

    /// At most one column is hidden: hiding one brings the other back.
    pub(crate) fn toggle_left_collapsed(&mut self, cx: &mut Context<Self>) {
        self.left_collapsed = !self.left_collapsed;
        self.right_collapsed = false;
        self.sync_embed();
        cx.notify();
    }

    pub(crate) fn toggle_right_collapsed(&mut self, cx: &mut Context<Self>) {
        self.right_collapsed = !self.right_collapsed;
        self.left_collapsed = false;
        self.sync_embed();
        cx.notify();
    }

    /// Give the lower pane the whole right column, or take it back. Nothing to do without a lower pane.
    pub(crate) fn toggle_lower_full(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = window;
        if self.lower_full || self.settings.recommendations || !self.up_next.is_empty() || !self.chapter_list().is_empty() {
            self.lower_full = !self.lower_full;
            self.player_full = false;
            self.sync_embed();
            cx.notify();
        }
    }

    /// Hide the lower pane so the player takes the whole right column, or bring it back.
    pub(crate) fn toggle_player_full(&mut self, cx: &mut Context<Self>) {
        self.player_full = !self.player_full;
        self.lower_full = false;
        self.sync_embed();
        cx.notify();
    }

    /// The lower pane's tabs as shown, in the order its tab bar draws them.
    pub(crate) fn lower_tabs(&self) -> Vec<Lower> {
        let mut tabs = Vec::new();
        if self.settings.recommendations {
            tabs.push(Lower::Recommended);
        }
        if self.description_on() {
            tabs.push(Lower::Description);
        }
        if self.transcript_on() {
            tabs.push(Lower::Transcript);
        }
        if !self.chapter_list().is_empty() {
            tabs.push(Lower::Chapters);
        }
        if self.watch_later_on() {
            tabs.push(Lower::WatchLater);
        }
        if self.comments_on() {
            tabs.push(Lower::Comments);
        }
        tabs.push(Lower::UpNext);
        tabs
    }

    /// The lower pane tab shown now (see the lower pane in `render`).
    pub(crate) fn shown_lower(&self, tabs: &[Lower]) -> Lower {
        match self.lower {
            Lower::Chapters | Lower::Comments | Lower::WatchLater | Lower::Recommended | Lower::Description | Lower::Transcript if !tabs.contains(&self.lower) => tabs[0],
            tab => tab,
        }
    }

    /// `[` / `]`: go to the previous (-1) or next (1) tab, through the header tabs and then the
    /// lower pane's, wrapping around: the same tabs as the number keys.
    pub(crate) fn cycle_tabs(&mut self, step: isize, cx: &mut Context<Self>) {
        let header = self.tab_list();
        let lower = self.lower_tabs();
        let at = if self.cycle_lower {
            header.len() + lower.iter().position(|t| *t == self.shown_lower(&lower)).unwrap_or(0)
        } else {
            header.iter().position(|t| *t == self.tab).unwrap_or(0)
        };
        let next = (at as isize + step).rem_euclid((header.len() + lower.len()) as isize) as usize;
        if next < header.len() {
            self.select_tab(header[next], cx);
        } else {
            self.show_lower(lower[next - header.len()], cx);
        }
    }

    pub(crate) fn show_lower(&mut self, tab: Lower, cx: &mut Context<Self>) {
        self.lower = tab;
        if tab == Lower::WatchLater && !matches!(self.watch_later, Load::Idle) {
            // Pick up changes made elsewhere; the list shown stays until the new one arrives.
            self.fetch(cx, "watch-later", |s| &mut s.watch_later, Some("watch-later".into()), |cfg, on| yt::group_videos(cfg, ":ytwatchlater", on));
        }
        self.cycle_lower = true;
        self.player_full = false;
        self.right_collapsed = false;
        cx.notify();
    }

    /// Jump to a tab by number, in the order shown: the header row first, then the lower
    /// pane's. Nothing if there are fewer.
    pub(crate) fn tab_number(&mut self, n: usize, cx: &mut Context<Self>) {
        let header = self.tab_list();
        if n <= header.len() {
            self.select_tab(header[n - 1], cx);
        } else if let Some(tab) = self.lower_tabs().get(n - header.len() - 1).copied() {
            self.show_lower(tab, cx);
        }
    }

    /// Header tabs in order, as shown.
    pub(crate) fn tab_list(&self) -> Vec<Tab> {
        let st = &self.settings;
        if !self.cfg.has_auth() {
            // No account tabs: the anonymous home (Subscriptions), local History, Downloads and Settings.
            let mut tabs = vec![Tab::Subscriptions];
            if st.history {
                tabs.push(Tab::History);
            }
            tabs.extend(self.downloads_on().then_some(Tab::Downloads));
            tabs.push(Tab::Settings);
            return tabs;
        }
        let mut tabs: Vec<Tab> = [(st.subscriptions, Tab::Subscriptions), (st.playlists, Tab::Playlists), (st.history, Tab::History), (self.downloads_on(), Tab::Downloads)]
            .into_iter()
            .filter_map(|(on, t)| on.then_some(t))
            .collect();
        tabs.push(Tab::Settings);
        tabs
    }
}
