use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Tab {
    Home,
    Shorts,
    Subscriptions,
    Playlists,
    History,
    Downloads,
    Search,
    Settings,
}

/// Accumulated precise scroll motion used to recognize a touch swipe. GPUI emits the first
/// scroll delta as the full distance from the finger-down point, then incremental deltas.
#[derive(Default)]
pub(crate) struct SwipeMotion {
    pub(crate) consumed: bool,
    pub(crate) y: f32,
    pub(crate) last: Option<Instant>,
}

/// A logical-pixel rectangle used to move the video between the watch page and its mini-player
/// thumbnail. The native Wayland subsurface is placed into this same rectangle while animating.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CompactVideoRect {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CompactTransition {
    pub(crate) from: CompactVideoRect,
    pub(crate) to: CompactVideoRect,
    pub(crate) started: Instant,
}

impl CompactTransition {
    pub(crate) const DURATION: Duration = Duration::from_millis(340);

    pub(crate) fn rect(self, now: Instant) -> Option<CompactVideoRect> {
        let t = now.duration_since(self.started).as_secs_f32() / Self::DURATION.as_secs_f32();
        if t >= 1. { return None; }
        // Smoothstep: soft start and stop with no overshoot, which keeps the native surface
        // aligned to its container throughout the move.
        let t = t.clamp(0., 1.);
        let t = t * t * (3. - 2. * t);
        Some(CompactVideoRect {
            x: self.from.x + (self.to.x - self.from.x) * t,
            y: self.from.y + (self.to.y - self.from.y) * t,
            w: self.from.w + (self.to.w - self.from.w) * t,
            h: self.from.h + (self.to.h - self.from.h) * t,
        })
    }
}

impl SwipeMotion {
    pub(crate) fn push(&mut self, dy: f32, direction: f32, threshold: f32) -> bool {
        let now = Instant::now();
        if self.last.is_none_or(|last| now.duration_since(last) > Duration::from_millis(450))
            || self.y.signum() != 0. && self.y.signum() != dy.signum()
        {
            self.y = 0.;
        }
        self.last = Some(now);
        self.y += dy;
        if self.y * direction >= threshold {
            self.y = 0.;
            self.last = None;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod swipe_tests {
    use super::*;

    #[test]
    fn mini_player_swipe_up_fits_inside_its_bar() {
        let mut swipe = SwipeMotion::default();
        assert!(!swipe.push(-12., -1., 20.));
        assert!(swipe.push(-10., -1., 20.));
    }

    #[test]
    fn video_swipe_down_uses_its_own_threshold_and_direction() {
        let mut swipe = SwipeMotion::default();
        assert!(!swipe.push(-80., 1., 72.));
        assert!(swipe.push(80., 1., 72.));
    }
}

#[cfg(test)]
mod compact_transition_tests {
    use super::*;

    #[test]
    fn compact_video_moves_and_scales_smoothly_between_endpoints() {
        let started = Instant::now();
        let transition = CompactTransition {
            from: CompactVideoRect { x: 0., y: 0., w: 400., h: 225. },
            to: CompactVideoRect { x: 12., y: 680., w: 71., h: 40. },
            started,
        };
        let middle = transition.rect(started + Duration::from_millis(170)).unwrap();
        assert_eq!((middle.x, middle.y, middle.w, middle.h), (6., 340., 235.5, 132.5));
        assert!(transition.rect(started + CompactTransition::DURATION).is_none());
    }
}

/// A split being dragged: the column divider, the one between player and recommendations,
/// or the one under History's Continue watching.
#[derive(Clone, Copy)]
pub(crate) enum Split {
    Columns,
    Player,
    Continue,
}

/// Comments fetched per page: the first fetch, and each "Load more".
pub(crate) const COMMENTS_PAGE: usize = 40;

/// History entries fetched per page: the first fetch, and each time the list nears its bottom.
pub(crate) const HISTORY_PAGE: usize = 150;

/// A row of the History list: a watched-day heading, or a video (index into the filtered list).
#[derive(Clone)]
pub(crate) enum HistoryRow {
    Day(String),
    Video(usize),
}

/// The History list with a heading before each new watched day. A page that starts mid-day has
/// no heading of its own, so its entries stay under the day they continue.
pub(crate) fn history_rows(videos: &[Video]) -> Vec<HistoryRow> {
    let mut rows = Vec::with_capacity(videos.len() + 8);
    let mut day: Option<&str> = None;
    for (i, video) in videos.iter().enumerate() {
        if let Some(watched) = video.watched.as_deref() && day != Some(watched) {
            rows.push(HistoryRow::Day(watched.to_string()));
            day = Some(watched);
        }
        rows.push(HistoryRow::Video(i));
    }
    rows
}

/// The "New uploads" pseudo-channel at the top of Subscriptions.
pub(crate) const FEED_ID: &str = "feed";

/// Where the project lives; opened by the button at the bottom of Settings.
pub(crate) const REPO_URL: &str = env!("CARGO_PKG_REPOSITORY");

/// A list being fetched. `Loading` already holds whatever has arrived (or the previous list
/// during a refresh), so the UI can show it right away.
pub(crate) enum Load<T> {
    Idle,
    Loading(Vec<T>),
    Ready(Vec<T>),
    Failed(String),
}

impl<T> Load<T> {
    pub(crate) fn items(&self) -> &[T] {
        match self {
            Load::Loading(v) | Load::Ready(v) => v,
            _ => &[],
        }
    }
}

/// A tab listing groups (channels or playlists); clicking one shows its videos.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Lower {
    Recommended,
    Description,
    Transcript,
    UpNext,
    Chapters,
    Comments,
    WatchLater,
}

/// An entry of the left column's list, for Vim navigation.
#[derive(Clone)]
pub(crate) enum Item {
    Group(Group),
    /// A video and the list it plays from (for Prev / Next).
    Video(Video, Arc<[Video]>),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum ChannelView {
    Videos,
    Shorts,
    /// A channel's live streams (its /streams page).
    Live,
}

pub(crate) struct Browser {
    pub(crate) groups: Load<Group>,
    pub(crate) open: Option<Group>,
    pub(crate) videos: Load<Video>,
    /// Videos or Shorts tab of an open channel.
    pub(crate) view: ChannelView,
}

impl Browser {
    pub(crate) fn new() -> Self {
        Self { groups: Load::Idle, open: None, videos: Load::Idle, view: ChannelView::Videos }
    }
}

/// Entries streamed by a background yt-dlp run, plus its result once finished (`R` is extra
/// data the fetch wants back, like a continuation token; `()` when there is none).
pub(crate) type Inbox<T, R = ()> = Arc<Mutex<(Vec<T>, Option<Result<R, String>>)>>;

/// The video is playing on a receiver that speaks the remote API: the app's controls drive it.
pub(crate) struct Casting {
    pub(crate) name: String,
    pub(crate) remote: cast::Remote,
    /// The last answer of the receiver; None until the first one.
    pub(crate) status: Option<cast::Status>,
    /// Whether the receiver has played it yet: it may take seconds to start, and only after that
    /// does "nothing playing" mean it ended.
    pub(crate) seen: bool,
    pub(crate) started: Instant,
    pub(crate) polling: bool,
    /// A list was sent, so the receiver has a queue: Next and Previous drive it.
    pub(crate) listed: bool,
    /// The videos sent (what the receiver's queue position indexes), and which of them were
    /// already put in the YouTube history.
    pub(crate) items: Vec<Video>,
    pub(crate) marked: std::collections::HashSet<usize>,
    /// How many of `items` the receiver has been sent: it takes 200 at a time, the rest follows
    /// when its queue runs low.
    pub(crate) sent: usize,
}

/// Progress of the Connect YouTube / Test connection flow in Settings.
#[derive(Clone, Default)]
pub(crate) enum Connect {
    #[default]
    Idle,
    /// Steps run 1..=3 in the background: profile, session, feed.
    Running(u8),
    /// The step that failed, and why.
    Failed { step: u8, error: String },
    /// Everything passed; `me` is what YouTube showed for the account.
    Done { me: Me },
}

/// The Connect panel's three checks, in order.
pub(crate) const PROBE_STEPS: [&str; 3] = ["Browser profile found", "YouTube session valid", "Subscription feed reachable"];

impl Connect {
    /// The three checks with their marks, shown while they run and after they finished.
    pub(crate) fn steps(&self) -> Vec<AnyElement> {
        (0..PROBE_STEPS.len())
            .map(|i| {
                let n = i as u8 + 1;
                let (mark, mark_color) = match self {
                    Connect::Running(s) if *s > n => ("✓", themed(TEXT)),
                    Connect::Running(s) if *s == n => ("…", themed(ACCENT)),
                    Connect::Failed { step, .. } if *step > n => ("✓", themed(TEXT)),
                    Connect::Failed { step, .. } if *step == n => ("✕", themed(ACCENT)),
                    Connect::Done { .. } => ("✓", themed(TEXT)),
                    _ => ("·", themed(MUTED)),
                };
                let reached = match self {
                    Connect::Running(s) => *s >= n,
                    Connect::Failed { step, .. } => *step >= n,
                    Connect::Done { .. } => true,
                    Connect::Idle => false,
                };
                div()
                    .px_4()
                    .py(px(1.))
                    .flex()
                    .gap_2()
                    .text_sm()
                    .child(div().w(px(14.)).flex_none().text_color(mark_color).child(mark))
                    .child(div().text_color(if reached { themed(TEXT) } else { themed(MUTED) }).child(PROBE_STEPS[i]))
                    .into_any_element()
            })
            .collect()
    }
}

/// A video saved with Download: listed in the Downloads tab and played from its file.
#[derive(Clone, Serialize, serde::Deserialize)]
pub(crate) struct Saved {
    pub(crate) video: Video,
    pub(crate) path: String,
}

impl Saved {
    /// The library, without entries whose file was deleted or moved outside the app.
    pub(crate) fn load() -> Vec<Saved> {
        let mut list: Vec<Saved> = store::load_data("downloads").unwrap_or_default();
        list.retain(|s| std::path::Path::new(&s.path).exists());
        list
    }
}

/// A row of the player menu's subtitle list.
#[derive(Clone, PartialEq)]
pub(crate) enum SubChoice {
    Off,
    /// A caption track: its language code and whether it is generated.
    Lang(String, bool),
    /// A line that says something (loading, an error), not a choice.
    Info,
}

/// The sleep timer: pause at a time, or let the playing video end without starting another.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Sleep {
    At(Instant),
    EndOfVideo,
}

#[derive(Clone)]
pub(crate) struct Download {
    pub(crate) progress: f32,
    pub(crate) result: Option<Result<String, String>>,
    /// When it finished; the result is shown for a few seconds, then hidden.
    pub(crate) done_at: Option<std::time::Instant>,
}

impl Download {
    /// Status line under the player: progress while running, the result briefly after.
    pub(crate) fn visible_status(&self) -> Option<String> {
        self.done_at.is_none_or(|t| t.elapsed() < Duration::from_secs(6)).then(|| self.status())
    }

    pub(crate) fn status(&self) -> String {
        match &self.result {
            None => format!("Downloading… {:.0}%", self.progress),
            Some(Ok(file)) => format!("Downloaded to {file}"),
            Some(Err(e)) => format!("Download failed: {e}"),
        }
    }
}

/// A draggable 5px bar between two panes.
/// A list that failed (most often without a login) may load again after the login changed.
pub(crate) fn clear_failed<T>(load: &mut Load<T>) {
    if matches!(load, Load::Failed(_)) {
        *load = Load::Idle;
    }
}

/// Friendlier wording for a session YouTube rejected: the browser cookies expired.
/// Whether a list's error reads like a login problem (and not, say, a network one).
pub(crate) fn looks_like_login_error(error: &str) -> bool {
    let e = error.to_lowercase();
    ["sign in", "log in", "login", "cookie", "unauthorized", "403"].iter().any(|p| e.contains(p))
}

pub(crate) fn session_hint(error: String) -> String {
    if error.contains("cookies database") {
        "Couldn't find that browser's profile: is it installed, and has it been opened once?".into()
    } else if error.contains("no YouTube login cookies") {
        "That browser has no YouTube login cookies: open youtube.com in it while signed in, then try again (signing in only at accounts.google.com is not enough; Chromium browsers also need an unlocked keyring).".into()
    } else if error.contains("no longer valid") {
        // yt-dlp's wording when YouTube rotated the cookies it was given.
        crate::backend::account::SIGNED_OUT.into()
    } else if error.contains("refused") || error.to_lowercase().contains("sign in") {
        format!("{error} — your YouTube session may have expired; sign in to YouTube in your browser, then try again")
    } else {
        error
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::account::SIGNED_OUT;

    #[test]
    fn a_login_youtube_no_longer_accepts_is_a_login_problem() {
        assert!(looks_like_login_error(SIGNED_OUT));
        // Said once, not wrapped in a second hint.
        assert_eq!(session_hint(SIGNED_OUT.to_string()), SIGNED_OUT);
    }

    #[test]
    fn yt_dlps_rotated_cookies_get_the_same_message() {
        let yt_dlp = "The provided YouTube account cookies are no longer valid";
        assert!(looks_like_login_error(yt_dlp));
        assert_eq!(session_hint(yt_dlp.to_string()), SIGNED_OUT);
    }

    #[test]
    fn history_rows_without_days_are_plain_rows() {
        let video = |id: &str| Video {
            id: id.into(),
            title: id.into(),
            channel: None,
            channel_url: None,
            duration: None,
            short: false,
            views: None,
            watched: None,
            live: false,
        };
        let videos = [video("a"), video("b")];
        let rows = history_rows(&videos);
        assert!(matches!(rows[0], HistoryRow::Video(0)));
        assert!(matches!(rows[1], HistoryRow::Video(1)));
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn history_rows_put_one_heading_before_each_day() {
        let video = |id: &str, watched: Option<&str>| Video {
            id: id.into(),
            title: id.into(),
            channel: None,
            channel_url: None,
            duration: None,
            short: false,
            views: None,
            watched: watched.map(String::from),
            live: false,
        };
        let videos = [video("a", Some("Dec 5")), video("b", Some("Dec 5")), video("c", Some("Dec 4")), video("d", None), video("e", None)];
        let rows = history_rows(&videos);
        assert!(matches!(&rows[0], HistoryRow::Day(d) if d == "Dec 5"));
        assert!(matches!(rows[1], HistoryRow::Video(0)));
        assert!(matches!(rows[2], HistoryRow::Video(1)));
        assert!(matches!(&rows[3], HistoryRow::Day(d) if d == "Dec 4"));
        assert!(matches!(rows[4], HistoryRow::Video(2)));
        assert!(matches!(rows[5], HistoryRow::Video(3)));
        assert!(matches!(rows[6], HistoryRow::Video(4)));
        assert_eq!(rows.len(), 7);
    }
}
