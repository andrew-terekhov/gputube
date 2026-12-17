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
        if (w - self.compact_w).abs() > 1. || (h - self.compact_h).abs() > 1. {
            self.interrupt_player_gesture();
            self.compact_transition = None;
            self.sync_embed();
        }
        (self.compact_w, self.compact_h) = (w, h);
        // A phone turned on its side while a video plays on the player page goes fullscreen, and
        // back upright leaves it again, as YouTube's app does.
        let landscape = w > h;
        if self.landscape.is_some_and(|was| was != landscape) && (compact || self.auto_fullscreen) {
            let playing = self.state.is_some() && self.casting.is_none() && !self.pip;
            if landscape && compact && self.compact_watch && self.shorts.is_none() && playing && !self.fullscreen {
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
        if self.fullscreen {
            self.interrupt_player_gesture();
            self.compact_transition = None;
        }
        if matches!(self.compact_transition, Some(CompactTransition::Settling { .. })) {
            window.request_animation_frame();
        }
    }

    /// Compact layout held upright: the video across the width, the rest under it.
    pub(crate) fn compact_tall(&self) -> bool {
        self.compact && self.compact_h >= self.compact_w
    }

    /// Compact layout: show the player page (`watch`) or the list.
    pub(crate) fn compact_page(&mut self, watch: bool) {
        let from = self.compact_progress();
        self.interrupt_player_gesture();
        self.settle_compact_page(watch, from, 0.);
    }

    pub(crate) fn settle_compact_page(&mut self, watch: bool, from: f32, velocity: f32) {
        let to = if watch { 0. } else { 1. };
        let distance = (to - from).abs();
        self.compact_watch = watch;
        self.left_collapsed = watch;
        self.right_collapsed = !watch;
        self.compact_transition = if distance > 0.001 && self.compact && !self.fullscreen && self.current.is_some() {
            let pixels = distance * self.compact_drag_distance(0.5);
            let seconds = (pixels / velocity.abs().max(1700.)).clamp(0.08, 0.32);
            Some(CompactTransition::Settling { from, to, started: Instant::now(), duration: Duration::from_secs_f32(seconds) })
        } else {
            None
        };
        self.sync_embed();
    }

    pub(crate) fn compact_watch_video_height(&self) -> f32 {
        if self.current.as_ref().is_some_and(|video| video.short) {
            (self.compact_w * 16. / 9.).min(self.compact_h - 300.).max(self.compact_w * 9. / 16.).round()
        } else {
            (self.compact_w * 9. / 16.).round()
        }
    }

    pub(crate) fn compact_video_rect(&self, watch: bool) -> CompactVideoRect {
        if watch {
            let (w, h) = if self.compact_tall() {
                (self.compact_w, self.compact_watch_video_height())
            } else {
                (self.compact_w * 0.6, (self.compact_h - COMPACT_NAV_H).max(0.))
            };
            CompactVideoRect { x: 0., y: 0., w, h }
        } else {
            let edge = 10.;
            let w = (self.compact_w * 0.49).min((self.compact_w - edge * 2.).max(0.));
            let h = (w * 9. / 16.).min((self.compact_h - COMPACT_NAV_H - MINI_CONTROL_H - edge * 2.).max(0.));
            CompactVideoRect {
                x: self.compact_w - w - edge,
                y: (self.compact_h - COMPACT_NAV_H - MINI_CONTROL_H - edge - h).max(0.),
                w,
                h,
            }
        }
    }

    pub(crate) fn compact_drag_distance(&self, anchor: f32) -> f32 {
        let watch = self.compact_video_rect(true);
        let mini = self.compact_video_rect(false);
        (mini.y + anchor * (mini.h - watch.h)).max(80.)
    }

    pub(crate) fn compact_progress(&self) -> f32 {
        self.compact_transition
            .and_then(|transition| transition.progress(Instant::now()))
            .unwrap_or(if self.compact_watch { 0. } else { 1. })
    }

    pub(crate) fn compact_transition_progress(&mut self) -> Option<f32> {
        let progress = self.compact_transition?.progress(Instant::now());
        if progress.is_none() {
            self.compact_transition = None;
            self.sync_embed();
        }
        progress
    }

    pub(crate) fn interrupt_player_gesture(&mut self) {
        if let Some(gesture) = &mut self.player_gesture {
            gesture.target = PlayerGestureTarget::Blocked;
            gesture.tap_cancelled = true;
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
