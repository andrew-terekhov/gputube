use super::*;
use std::collections::VecDeque;

struct WatchContext {
    video: Option<Video>,
    playing: bool,
    position: f64,
    paused: bool,
    pip: bool,
    tab: Tab,
    search: bool,
    left_collapsed: bool,
    right_collapsed: bool,
    compact_watch: bool,
}

pub(crate) struct ShortsSession {
    watch: WatchContext,
    pub(crate) generation: u64,
    pub(crate) feed: bool,
    pub(crate) items: Vec<Video>,
    pub(crate) index: usize,
    pub(crate) gesture: ShortsGesture,
    pub(crate) settle: Option<ShortsSettle>,
}

#[derive(Default)]
pub(crate) struct ShortsGesture {
    pub(crate) mouse_start: Option<gpui::Point<Pixels>>,
    pub(crate) touch_id: Option<u64>,
    pub(crate) horizontal: bool,
    pub(crate) edge_back: bool,
    pub(crate) horizontal_distance: f32,
    pub(crate) moved: bool,
    pub(crate) distance: f32,
    pub(crate) start_offset: f32,
    vertical_samples: VecDeque<(Instant, f32)>,
    vertical_extent: (f32, f32),
}

impl ShortsGesture {
    const VELOCITY_WINDOW: Duration = Duration::from_millis(110);
    const RELEASE_PAUSE: Duration = Duration::from_millis(75);

    pub(crate) fn begin_vertical(&mut self) {
        self.start_offset = self.distance;
        self.vertical_extent = (self.distance, self.distance);
        self.vertical_samples.clear();
        self.vertical_samples.push_back((Instant::now(), self.distance));
    }

    pub(crate) fn track_vertical(&mut self, distance: f32) {
        self.distance = distance;
        self.vertical_extent.0 = self.vertical_extent.0.min(distance);
        self.vertical_extent.1 = self.vertical_extent.1.max(distance);
        if self.vertical_samples.back().is_some_and(|(_, last)| (distance - last).abs() < 2.) {
            return;
        }
        let now = Instant::now();
        while self.vertical_samples.front().is_some_and(|(at, _)| now.duration_since(*at) > Self::VELOCITY_WINDOW) {
            self.vertical_samples.pop_front();
        }
        self.vertical_samples.push_back((now, distance));
    }

    pub(crate) fn commits_page(&self, offset: f32, threshold: f32) -> bool {
        let direction = offset.signum();
        let travel = (self.distance - self.start_offset) * direction;
        let retreat = if direction < 0. {
            self.distance - self.vertical_extent.0
        } else {
            self.vertical_extent.1 - self.distance
        };
        if travel < 8. || retreat > 12. {
            return false;
        }
        offset.abs() >= threshold || (travel >= 45. && self.vertical_velocity() * direction >= 400.)
    }

    fn vertical_velocity(&self) -> f32 {
        let (Some(&(first_time, first)), Some(&(last_time, last))) =
            (self.vertical_samples.front(), self.vertical_samples.back()) else { return 0.; };
        let duration = last_time.duration_since(first_time);
        if last_time.elapsed() > Self::RELEASE_PAUSE || duration < Duration::from_millis(20) {
            return 0.;
        }
        let displacement = last - first;
        let last_step = self.vertical_samples.iter().rev().nth(1).map_or(0., |(_, prev)| last - prev);
        if last_step * displacement <= 0. {
            return 0.;
        }
        displacement / duration.as_secs_f32()
    }
}

pub(crate) struct ShortsSettle {
    pub(crate) from: f32,
    pub(crate) step: isize,
    pub(crate) started: Instant,
    pub(crate) duration: Duration,
}

impl ShortsSession {
    pub(crate) fn at(&self, step: isize) -> Option<&Video> {
        self.items.get(self.index.checked_add_signed(step)?)
    }
}

impl GpuTube {
    fn begin_shorts(&mut self, feed: bool, cx: &mut Context<Self>) {
        if self.shorts.is_some() {
            return;
        }
        let video = self.current.take();
        let (position, paused) = video.as_ref().map_or((0., false), |v| self.window_resume(v));
        let watch = WatchContext {
            video,
            playing: self.player.alive() && (self.state.is_some() || self.loading),
            position,
            paused,
            pip: self.pip,
            tab: self.tab,
            search: self.searching,
            left_collapsed: self.left_collapsed,
            right_collapsed: self.right_collapsed,
            compact_watch: self.compact_watch,
        };
        if self.casting.is_some() {
            self.stop_cast(cx);
        }
        // Keep a single player. Until a clip is ready, the previous video and its audio are suspended.
        if let Some(embed) = &self.embed {
            let mut embed = embed.borrow_mut();
            embed.set_visible(false);
            #[cfg(target_os = "linux")]
            if let Embed::Wayland(video) = &mut *embed {
                video.controls(None);
            }
        }
        self.player.stop();
        self.player_generation = self.player_generation.wrapping_add(1);
        self.pip = false;
        self.state = None;
        self.loading = false;
        self.ended = None;
        self.controls_since = None;
        self.compact_transition = None;
        self.interrupt_player_gesture();
        self.text_sel = None;
        self.searching = false;
        self.shorts = Some(ShortsSession {
            watch,
            generation: self.player_generation,
            feed,
            items: Vec::new(),
            index: 0,
            gesture: ShortsGesture::default(),
            settle: None,
        });
        self.sync_embed();
    }

    pub(crate) fn open_shorts_feed(&mut self, cx: &mut Context<Self>) {
        if self.shorts.is_some() {
            return;
        }
        self.begin_shorts(true, cx);
        self.tab = Tab::Shorts;
        self.update_shorts_feed(cx);
        if matches!(self.shorts_feed, Load::Idle | Load::Failed(_)) {
            self.load_tab(cx);
        }
        cx.notify();
    }

    pub(crate) fn open_short(&mut self, selected: Video, queue: &[Video], cx: &mut Context<Self>) {
        self.begin_shorts(false, cx);
        let mut ids = HashSet::new();
        ids.insert(selected.id.clone());
        let Some(session) = self.shorts.as_mut() else { return };
        session.feed = false;
        session.items = std::iter::once(selected)
            .chain(queue.iter().filter(|v| v.short && ids.insert(v.id.clone())).cloned())
            .collect();
        session.index = 0;
        session.gesture = ShortsGesture::default();
        session.settle = None;
        self.play_short(cx);
        if matches!(self.shorts_feed, Load::Idle | Load::Failed(_)) {
            self.load_shorts_feed(cx);
        } else {
            self.update_shorts_feed(cx);
        }
    }

    /// The feed can publish IDs first, then append videos or replace their metadata.
    pub(crate) fn update_shorts_feed(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.shorts.as_mut() else { return };
        let items = self.shorts_feed.items();
        if items.is_empty() {
            cx.notify();
            return;
        }
        if session.items.is_empty() {
            session.items = items.to_vec();
            session.index = self.shorts_feed_current.as_ref()
                .and_then(|id| items.iter().position(|v| &v.id == id)).unwrap_or(0);
            self.play_short(cx);
            return;
        }
        let new_by_id: HashMap<_, _> = items.iter().map(|v| (v.id.as_str(), v)).collect();
        let mut history_changed = false;
        for old in &mut session.items {
            if let Some(new) = new_by_id.get(old.id.as_str())
                && (old.title.is_empty() || old.title == old.id)
                && !new.title.is_empty() && new.title != new.id
            {
                *old = (*new).clone();
                if let Some(watched) = self.history.items.iter_mut().find(|watched| watched.video.id == old.id) {
                    watched.video.title = old.title.clone();
                    if watched.video.channel.is_none() {
                        watched.video.channel = old.channel.clone();
                    }
                    history_changed = true;
                }
            }
        }
        if history_changed {
            self.history.save();
        }
        let mut known: HashSet<_> = session.items.iter().map(|v| v.id.clone()).collect();
        session.items.extend(items.iter().filter(|v| known.insert(v.id.clone())).cloned());
        if let (Some(item), Some(current)) = (session.at(0), self.current.as_mut()) {
            if !item.title.is_empty() {
                current.title.clone_from(&item.title);
            }
            if current.channel.is_none() {
                current.channel.clone_from(&item.channel);
            }
        }
        self.prefetch_short(cx);
        cx.notify();
    }

    pub(crate) fn shorts_feed_remaining(&self) -> Option<usize> {
        let session = self.shorts.as_ref()?;
        (!session.items.is_empty()).then(|| session.items.len() - session.index - 1)
    }

    fn prefetch_short(&mut self, cx: &mut Context<Self>) {
        self.prefetch_next_short(cx);
        self.ensure_shorts_continuation(cx);
    }

    fn play_short(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &self.shorts else { return };
        let Some(video) = session.at(0).cloned() else { return };
        if session.feed {
            self.shorts_feed_current = Some(video.id.clone());
        }
        self.history.touch(&video);
        self.history.save();
        self.mark_watched(&video.id, cx);
        self.ended = None;
        self.state = None;
        self.link_start = Some(0.);
        self.start(video, false);
        #[cfg(target_os = "linux")]
        if let Some(embed) = &self.embed {
            embed.borrow().set_input_passthrough(true);
        }
        self.prefetch_short(cx);
        cx.notify();
    }

    pub(crate) fn retry_short(&mut self, cx: &mut Context<Self>) {
        if let Some(video) = self.current.as_ref() {
            prefetch::forget(&video.id);
        }
        self.stall_retried = None;
        self.end_retried = None;
        self.play_short(cx);
    }

    pub(crate) fn step_short(&mut self, step: isize, cx: &mut Context<Self>) -> bool {
        let Some(session) = self.shorts.as_mut() else { return false };
        if session.at(step).is_none() {
            if step > 0 {
                self.ensure_shorts_continuation(cx);
            }
            return false;
        }
        session.index = session.index.saturating_add_signed(step);
        self.play_short(cx);
        true
    }

    pub(crate) fn leave_shorts(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.shorts.take() else { return };
        self.pause_shorts_feed();
        self.restore_short_input();
        self.player.stop();
        self.player_generation = self.player_generation.wrapping_add(1);
        self.loading = false;
        self.state = None;
        self.ended = None;
        self.current = session.watch.video;
        self.pip = session.watch.pip;
        self.tab = session.watch.tab;
        self.searching = session.watch.search;
        self.left_collapsed = session.watch.left_collapsed;
        self.right_collapsed = session.watch.right_collapsed;
        self.compact_watch = session.watch.compact_watch;
        if let (true, Some(video)) = (session.watch.playing, self.current.clone()) {
            self.link_start = Some(session.watch.position);
            self.start(video, session.watch.paused);
        }
        self.sync_embed();
        cx.notify();
    }

    fn restore_short_input(&self) {
        #[cfg(target_os = "linux")]
        if let Some(embed) = &self.embed {
            embed.borrow().set_input_passthrough(false);
        }
    }

    pub(crate) fn discard_shorts(&mut self) {
        self.shorts_feed_current = None;
        self.home_shorts_page = 0;
        self.home_shorts_row = None;
        self.home_shorts_gesture = Default::default();
        self.home_list.reset(0);
        if let Some(session) = self.shorts.take() {
            self.restore_short_input();
            self.player.stop();
            self.player_generation = self.player_generation.wrapping_add(1);
            self.current = None;
            self.state = None;
            self.loading = false;
            self.tab = session.watch.tab;
            self.searching = false;
        }
    }
}
