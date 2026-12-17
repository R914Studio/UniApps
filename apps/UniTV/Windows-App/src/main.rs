#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod downloads;
mod epg;
mod events;
mod icons;
mod images;
mod library;
mod loader;
mod player;
mod relay;
mod text;
mod theme;
mod ui;
mod window_fit;
mod xtream;

use config::{Channel, Config, MAX_TIMESHIFT_MINUTES};
use eframe::egui::{self, pos2, Align, Align2, Color32, Layout, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, Vec2};
use epg::Guide;
use icons::Icon;
use images::Images;
use library::{episode_key, movie_key, Library, Progress};
use loader::Loader;
use player::{PlayOpts, Player};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use theme::Kind;
use xtream::{Catalog, Creds, Episode, SeriesInfo, VodInfo};

/// Channels played with keys 1–8 (the first Quick Access tiles).
const QUICK_KEYS: [egui::Key; 8] = [
    egui::Key::Num1,
    egui::Key::Num2,
    egui::Key::Num3,
    egui::Key::Num4,
    egui::Key::Num5,
    egui::Key::Num6,
    egui::Key::Num7,
    egui::Key::Num8,
];
/// Seconds jumped by the rewind / forward buttons and arrow keys.
const SKIP_SECS: f64 = 30.0;
/// Within this many seconds of the newest buffered moment counts as live.
const LIVE_SLACK_SECS: f64 = 4.0;
const MIN_WINDOW_SIZE: Vec2 = Vec2::new(900.0, 560.0);
/// Picture-in-picture window size (points) and its gap to the screen edge (pixels).
const PIP_SIZE: Vec2 = Vec2::new(426.0, 240.0);
const PIP_MARGIN_PX: i32 = 24;
/// How long PiP shows the channel name after switching channel.
const CHANNEL_NAME_SHOWN: Duration = Duration::from_secs(2);
const RECONNECT_DELAY: Duration = relay::RETRY_DELAY;
/// How often the watch position of movies and episodes is noted / saved.
const PROGRESS_EVERY: Duration = Duration::from_secs(3);
const LIBRARY_SAVE_EVERY: Duration = Duration::from_secs(20);
/// The TV guide is fetched again after this long.
const GUIDE_REFRESH: Duration = Duration::from_secs(6 * 3600);
/// Header logo height in points (including its glow).
const LOGO_HEIGHT: f32 = 36.0;

fn main() -> eframe::Result<()> {
    player::remove_stale_caches();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("UniTV")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("valid app icon"))
            .with_inner_size([1320.0, 900.0])
            .with_min_inner_size(MIN_WINDOW_SIZE),
        ..Default::default()
    };
    eframe::run_native("UNITV", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

fn load_logo(ctx: &egui::Context) -> egui::TextureHandle {
    let png = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png")).expect("valid logo");
    let size = [png.width as usize, png.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &png.rgba);
    ctx.load_texture("logo", image, egui::TextureOptions::LINEAR)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Quick,
    Live,
    Movies,
    Series,
    /// Sport and live programmes from the TV guide (events.rs).
    Events,
    Downloads,
}

impl Tab {
    const ALL: [Tab; 6] = [Tab::Quick, Tab::Live, Tab::Movies, Tab::Series, Tab::Events, Tab::Downloads];

    fn label(self) -> &'static str {
        match self {
            Tab::Quick => "Quick Access",
            Tab::Live => "Live",
            Tab::Movies => "Movies",
            Tab::Series => "Series",
            Tab::Events => "Live Events",
            Tab::Downloads => "Downloads",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Tab::Quick => Icon::Star,
            Tab::Live => Icon::Broadcast,
            Tab::Movies => Icon::Film,
            Tab::Series => Icon::Stack,
            Tab::Events => Icon::Trophy,
            Tab::Downloads => Icon::Download,
        }
    }
}

/// What is playing.
#[derive(Clone, PartialEq, Debug)]
enum Media {
    /// A channel of the provider's list.
    Live { id: String },
    /// A Quick Access entry with its own stream URL.
    Custom,
    /// A past programme of a channel.
    Catchup { id: String },
    Movie { id: String },
    Episode { series: String, id: String },
}

impl Media {
    /// Has a length and ends (movies, episodes, recordings).
    fn is_vod(&self) -> bool {
        matches!(self, Media::Catchup { .. } | Media::Movie { .. } | Media::Episode { .. })
    }

    /// Key of its watch position in the library.
    fn progress_key(&self) -> Option<String> {
        match self {
            Media::Movie { id } => Some(movie_key(id)),
            Media::Episode { id, .. } => Some(episode_key(id)),
            _ => None,
        }
    }
}

#[derive(Clone)]
struct NowPlaying {
    media: Media,
    title: String,
    /// Under the title in the player view: channel / series and episode.
    subtitle: String,
    url: String,
    /// Picture kept with the watch position (Continue watching).
    image: String,
    /// Started from Quick Access: N / B and the arrows move through it.
    quick: bool,
    /// The preview of the Live tab (stops when leaving the tab).
    preview: bool,
    /// Seconds in to start at (resuming, reconnecting).
    start_secs: f64,
}

/// What the delete confirmation is about.
#[derive(Clone, PartialEq)]
enum ConfirmDelete {
    One(String),
    All,
}

#[derive(Default)]
struct SettingsDraft {
    server: String,
    username: String,
    password: String,
    stream_format: String,
    timeshift_minutes: u32,
}

/// The dialog to add or edit a Quick Access entry by hand.
struct Editor {
    /// The channel being edited, or `None` when adding a new one.
    index: Option<usize>,
    name: String,
    stream_id: String,
    custom_url: String,
    use_custom: bool,
    search: String,
}

/// Picture-in-picture: the main window shrunk to a borderless video-only window.
struct Pip {
    /// Where the window was before, to go back to.
    placement: Option<windows_sys::Win32::UI::WindowsAndMessaging::WINDOWPLACEMENT>,
    /// Move/resize next frame, once the smaller minimum size has been applied.
    place_pending: bool,
}

/// Where the video goes this frame, and what must show on top of it.
struct VideoSpot {
    rect: Rect,
    holes: Vec<Rect>,
    radius: f32,
    round_bottom: bool,
}

/// A filtered and sorted list of indices, rebuilt only when its inputs change.
#[derive(Default)]
struct ListCache {
    key: String,
    items: Vec<usize>,
}

#[derive(Clone, PartialEq, Debug, Default)]
enum Filter {
    #[default]
    All,
    Favourites,
    Category(String),
}

#[derive(Default)]
struct QuickState {
    /// The tile last picked; the arrow keys move on from it.
    cursor: Option<usize>,
    /// Scroll the grid so the cursor's tile is visible.
    scroll_to_cursor: bool,
    /// "Edit order": tiles can be dragged, deleted and added.
    editing: bool,
    /// The tile being dragged.
    dragging: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum LiveSort {
    #[default]
    Number,
    Name,
    Added,
}

#[derive(Default)]
struct LiveState {
    filter: Filter,
    sort: LiveSort,
    selected: Option<String>,
    /// The TV guide grid instead of the list.
    guide: bool,
    /// The side panel lists past programmes instead of upcoming ones.
    catchup: bool,
    scroll_to_selected: bool,
    list: ListCache,
    /// A category being dragged by its handle.
    category_drag: Option<CategoryDrag>,
}

/// A Live category picked up by its handle.
#[derive(Clone)]
struct CategoryDrag {
    /// Its place among the movable categories when picked up.
    from: usize,
    /// Pointer height above the row's top when picked up.
    grab: f32,
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum VodSort {
    #[default]
    Added,
    Name,
    Rating,
    Year,
}

impl VodSort {
    fn label(self) -> &'static str {
        match self {
            VodSort::Added => "Recently added",
            VodSort::Name => "Name",
            VodSort::Rating => "Rating",
            VodSort::Year => "Year",
        }
    }

    fn next(self) -> Self {
        match self {
            VodSort::Added => VodSort::Name,
            VodSort::Name => VodSort::Rating,
            VodSort::Rating => VodSort::Year,
            VodSort::Year => VodSort::Added,
        }
    }
}

#[derive(Default)]
struct VodState {
    filter: Filter,
    sort: VodSort,
    selected: Option<String>,
    /// Scroll back to the top (after picking a poster, to show it).
    scroll_top: bool,
    /// Series: the season whose episodes are shown.
    season: Option<u32>,
    list: ListCache,
    /// The banner's page, and the titles it shows (see ui/banner.rs).
    banner: usize,
    banner_list: ListCache,
}

struct App {
    cfg: Config,
    creds: Creds,
    library: Library,
    library_dirty: bool,
    library_saved: Instant,
    player: Option<Player>,
    catalog: Option<Catalog>,
    fetch_rx: Option<Receiver<Result<Catalog, String>>>,
    guide: Option<Guide>,
    guide_rx: Option<Receiver<Result<Guide, String>>>,
    guide_fetched: Option<Instant>,
    images: Images,
    vod_info: Loader<String, VodInfo>,
    series_info: Loader<String, SeriesInfo>,
    /// Bumped whenever the lists' inputs change (catalog, favourites).
    data_gen: u64,
    status: String,
    settings: Option<SettingsDraft>,
    editor: Option<Editor>,
    tab: Tab,
    /// The big player over the current tab (Live, Movies, Series).
    player_view: bool,
    /// Search text of each tab.
    search: [String; 6],
    /// The search bar is open (under the header's top row).
    search_open: bool,
    /// Put the keyboard in the search bar on the next frame.
    search_focus: bool,
    /// Live events from the guide: found once (when the app opens), then kept.
    events: Option<Vec<events::LiveEvent>>,
    /// The Live Events tab shows only this kind.
    events_filter: Option<events::Kind>,
    /// Movies and episodes saved on the PC.
    downloads: downloads::Downloads,
    /// Downloads are held back because something plays online.
    downloads_held: bool,
    /// A delete waiting for "Delete" in the confirmation dialog.
    confirm_delete: Option<ConfirmDelete>,
    quick: QuickState,
    live: LiveState,
    movies: VodState,
    series: VodState,
    now: Option<NowPlaying>,
    /// The UNITV wordmark shown in the header.
    logo: egui::TextureHandle,
    fullscreen: bool,
    /// Height the AI upscaling enlarges to: the screen's, at most 4K.
    picture_target: u32,
    /// Where the Picture panel is this frame (cut out of the video).
    picture_hole: Option<Rect>,
    /// The mouse is over the fullscreen controls (keep them up).
    fs_controls_hovered: bool,
    /// Keeps the window on screen when moved to a monitor with a different DPI.
    window_fit: Option<window_fit::WindowFit>,
    /// Seek slider value while it is being dragged (seconds behind live, or
    /// seconds into a movie).
    seek_drag: Option<f64>,
    pip: Option<Pip>,
    /// When the current stream started, to briefly show its name in PiP.
    channel_started: Option<Instant>,
    /// When to try `now` again after it got disconnected.
    reconnect_at: Option<Instant>,
    /// The current stream is an automatic retry, so it keeps retrying even if
    /// the server refuses it (it may just still be down).
    reconnecting: bool,
    progress_noted: Instant,
}

fn info_loaders(ctx: &egui::Context, creds: &Creds) -> (Loader<String, VodInfo>, Loader<String, SeriesInfo>) {
    let (a, b) = (creds.clone(), creds.clone());
    (
        Loader::new(ctx, 2, 50, move |id: &String| xtream::fetch_vod_info(&a, id)),
        Loader::new(ctx, 2, 50, move |id: &String| xtream::fetch_series_info(&b, id)),
    )
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        text::install_fonts(&cc.egui_ctx);
        let cfg = Config::load();
        let creds = cfg.creds();
        let (vod_info, series_info) = info_loaders(&cc.egui_ctx, &creds);
        let mut app = Self {
            cfg,
            creds,
            library: Library::load(),
            library_dirty: false,
            library_saved: Instant::now(),
            player: None,
            catalog: None,
            fetch_rx: None,
            guide: None,
            guide_rx: None,
            guide_fetched: None,
            images: Images::new(&cc.egui_ctx),
            vod_info,
            series_info,
            data_gen: 0,
            status: String::new(),
            settings: None,
            editor: None,
            tab: Tab::Quick,
            player_view: false,
            search: Default::default(),
            search_open: false,
            events: None,
            events_filter: None,
            search_focus: false,
            downloads: downloads::Downloads::new(&cc.egui_ctx),
            downloads_held: false,
            confirm_delete: None,
            quick: QuickState::default(),
            live: LiveState::default(),
            movies: VodState::default(),
            series: VodState::default(),
            now: None,
            logo: load_logo(&cc.egui_ctx),
            fullscreen: false,
            picture_target: 1440,
            picture_hole: None,
            fs_controls_hovered: false,
            window_fit: None,
            seek_drag: None,
            pip: None,
            channel_started: None,
            reconnect_at: None,
            reconnecting: false,
            progress_noted: Instant::now(),
        };
        if app.cfg.has_credentials() {
            app.start_fetch(&cc.egui_ctx, false);
        } else {
            app.open_settings();
            app.status = "Enter your IPTV server details to get started.".into();
        }
        app
    }

    // ---------- Data ----------

    /// Loads the channel, movie and series lists (from disk when recent,
    /// unless `force`), then the TV guide.
    fn start_fetch(&mut self, ctx: &egui::Context, force: bool) {
        let (tx, rx) = mpsc::channel();
        let creds = self.creds.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(xtream::fetch_catalog(&creds, force));
            ctx2.request_repaint();
        });
        self.fetch_rx = Some(rx);
        self.status = if force { "Reloading lists…".into() } else { "Connecting…".into() };
        self.start_guide_fetch(ctx, force);
    }

    fn start_guide_fetch(&mut self, ctx: &egui::Context, force: bool) {
        let (tx, rx) = mpsc::channel();
        let creds = self.creds.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(epg::fetch(&creds, force));
            ctx.request_repaint();
        });
        self.guide_rx = Some(rx);
        self.guide_fetched = Some(Instant::now());
    }

    fn poll_fetch(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.fetch_rx {
            if let Ok(result) = rx.try_recv() {
                self.fetch_rx = None;
                match result {
                    Ok(catalog) => {
                        self.status = catalog.summary.clone();
                        self.catalog = Some(catalog);
                        self.data_gen += 1;
                    }
                    Err(e) => self.status = e,
                }
            }
        }
        if let Some(rx) = &self.guide_rx {
            if let Ok(result) = rx.try_recv() {
                self.guide_rx = None;
                match result {
                    Ok(guide) => self.guide = Some(guide),
                    Err(e) => eprintln!("{e}"),
                }
            }
        }
        let guide_due = self.guide_fetched.is_some_and(|t| t.elapsed() > GUIDE_REFRESH);
        if guide_due && self.guide_rx.is_none() && self.cfg.has_credentials() {
            self.start_guide_fetch(ctx, true);
        }
        self.vod_info.poll();
        self.series_info.poll();
    }

    /// A new IPTV account: what plays, the picks, filters and searches of the
    /// old one go (the lists, guide and details are replaced by the caller).
    fn forget_account(&mut self) {
        self.stop();
        self.player_view = false;
        self.live.selected = None;
        self.live.filter = Filter::All;
        self.live.guide = false;
        self.live.catchup = false;
        self.live.list = Default::default();
        for vod in [&mut self.movies, &mut self.series] {
            vod.filter = Filter::All;
            vod.selected = None;
            vod.season = None;
            vod.banner = 0;
            vod.list = Default::default();
            vod.banner_list = Default::default();
            vod.scroll_top = true;
        }
        self.search = Default::default();
        self.search_open = false;
        // The new account's events are found once its lists and guide are in.
        self.events = None;
        self.events_filter = None;
        self.data_gen += 1;
    }

    fn open_settings(&mut self) {
        self.settings = Some(SettingsDraft {
            server: self.cfg.server.clone(),
            username: self.cfg.username.clone(),
            password: self.cfg.password.clone(),
            stream_format: self.cfg.stream_format.clone(),
            timeshift_minutes: self.cfg.timeshift_minutes,
        });
    }

    fn open_editor(&mut self, index: Option<usize>) {
        let ch = index.and_then(|i| self.cfg.channels.get(i)).cloned().unwrap_or_default();
        self.editor = Some(Editor {
            index,
            use_custom: !ch.custom_url.is_empty() || index.is_none(),
            name: ch.name,
            stream_id: ch.stream_id,
            custom_url: ch.custom_url,
            search: String::new(),
        });
    }

    fn save_config(&mut self) {
        self.data_gen += 1;
        if let Err(e) = self.cfg.save() {
            self.status = format!("Could not save settings: {e}");
        }
    }

    fn save_library(&mut self) {
        self.library_dirty = false;
        self.library_saved = Instant::now();
        if let Err(e) = self.library.save() {
            self.status = format!("Could not save watch history: {e}");
        }
    }

    fn library_changed(&mut self) {
        self.data_gen += 1;
        self.save_library();
    }

    // ---------- Quick Access / favourite channels ----------

    /// Index in Quick Access of the provider channel `id`.
    fn quick_index(&self, id: &str) -> Option<usize> {
        self.cfg.channels.iter().position(|c| c.custom_url.is_empty() && c.stream_id == id)
    }

    fn toggle_quick(&mut self, id: &str) {
        match self.quick_index(id) {
            Some(i) => self.remove_channel(i),
            None => {
                let name = self.catalog.as_ref().and_then(|c| c.live(id)).map_or(id.to_string(), |s| s.name.clone());
                self.cfg.channels.push(Channel { name, stream_id: id.to_string(), custom_url: String::new() });
                self.save_config();
            }
        }
    }

    /// The Quick Access tile of what is playing, if it is one.
    fn quick_playing(&self) -> Option<usize> {
        let now = self.now.as_ref()?;
        match &now.media {
            Media::Live { id } => self.quick_index(id),
            Media::Custom => self.cfg.channels.iter().position(|c| !c.custom_url.is_empty() && c.custom_url.trim() == now.url),
            _ => None,
        }
    }

    fn remove_channel(&mut self, index: usize) {
        if index >= self.cfg.channels.len() {
            return;
        }
        self.quick.cursor = match self.quick.cursor {
            Some(c) if c == index => None,
            Some(c) if c > index => Some(c - 1),
            c => c,
        };
        self.cfg.channels.remove(index);
        self.save_config();
    }

    // ---------- Playback ----------

    fn play(&mut self, np: NowPlaying) {
        self.note_progress(true);
        self.reconnect_at = None;
        self.reconnecting = false;
        self.seek_drag = None;
        let Some(player) = &mut self.player else { return };
        let opts = PlayOpts {
            volume: self.cfg.volume,
            muted: self.cfg.muted,
            captions: self.cfg.captions,
            timeshift_minutes: self.cfg.timeshift_minutes,
            vod: np.media.is_vod(),
            start_secs: np.start_secs,
            picture: self.cfg.picture.clone(),
            target_height: self.picture_target,
        };
        match player.play(&np.url, &np.title, opts) {
            Ok(()) => {
                self.channel_started = Some(Instant::now());
                self.status = format!("Playing {}", np.title);
                if let Media::Episode { series, id } = &np.media {
                    self.library.last_episode.insert(series.clone(), id.clone());
                    self.library_dirty = true;
                }
                self.now = Some(np);
            }
            Err(e) => {
                self.now = None;
                self.status = e;
            }
        }
    }

    /// Plays Quick Access tile `index`.
    fn play_channel(&mut self, index: usize) {
        let Some(ch) = self.cfg.channels.get(index).cloned() else { return };
        let live = self.catalog.as_ref().and_then(|c| c.live(ch.stream_id.trim()));
        let subtitle = live.map_or(String::new(), |s| self.catalog.as_ref().unwrap().live_category(&s.category_id).to_string());
        let media = if ch.custom_url.trim().is_empty() {
            Media::Live { id: ch.stream_id.trim().to_string() }
        } else {
            Media::Custom
        };
        let np = NowPlaying {
            media,
            title: ch.name.clone(),
            subtitle,
            url: self.cfg.stream_url(&ch),
            image: live.map_or(String::new(), |s| s.icon.clone()),
            quick: true,
            preview: false,
            start_secs: 0.0,
        };
        self.quick.cursor = Some(index);
        self.quick.scroll_to_cursor = true;
        self.play(np);
    }

    /// Plays a channel of the provider's list; `preview` = in the Live tab's box.
    fn play_live(&mut self, id: &str, preview: bool) {
        let Some(cat) = &self.catalog else { return };
        let Some(s) = cat.live(id) else { return };
        let np = NowPlaying {
            media: Media::Live { id: id.to_string() },
            title: s.name.clone(),
            subtitle: cat.live_category(&s.category_id).to_string(),
            url: self.creds.live_url(id, &self.cfg.stream_format),
            image: s.icon.clone(),
            quick: false,
            preview,
            start_secs: 0.0,
        };
        self.play(np);
    }

    /// Keeps the Live tab's preview playing after leaving the tab.
    fn unpreview(&mut self) {
        if let Some(now) = &mut self.now {
            now.preview = false;
        }
    }

    /// Watch channel `id` in the big player.
    fn watch_live(&mut self, id: &str) {
        let playing = matches!(&self.now, Some(NowPlaying { media: Media::Live { id: cur }, .. }) if cur == id);
        if playing && self.is_playing() {
            self.unpreview();
        } else {
            self.play_live(id, false);
        }
        self.player_view = self.now.is_some();
    }

    fn play_catchup(&mut self, id: &str, prog: &epg::Programme) {
        let Some(cat) = &self.catalog else { return };
        let Some(s) = cat.live(id) else { return };
        let np = NowPlaying {
            media: Media::Catchup { id: id.to_string() },
            title: prog.title.clone(),
            subtitle: format!("{} · {} {}", s.title, ui::day_label(prog.start), ui::clock(prog.start)),
            url: self.creds.catchup_url(id, &prog.start_server, prog.minutes()),
            image: s.icon.clone(),
            quick: false,
            preview: false,
            start_secs: 0.0,
        };
        self.play(np);
        self.player_view = self.now.is_some();
    }

    /// Plays a movie, from where it was left unless `from_start`.
    fn play_movie(&mut self, id: &str, from_start: bool) {
        let Some(cat) = &self.catalog else { return };
        let Some(m) = cat.movie(id) else { return };
        let info = self.vod_info.get(&id.to_string()).cloned();
        let progress = self.library.get(&movie_key(id));
        let start_secs = match progress {
            Some(p) if p.resumable() && !from_start => p.pos - 5.0,
            _ => 0.0,
        };
        let ext = info.as_ref().map(|i| i.ext.clone()).filter(|e| !e.is_empty()).unwrap_or_else(|| m.ext.clone());
        let image = info.as_ref().map(|i| i.backdrop.clone()).filter(|b| !b.is_empty()).unwrap_or_else(|| m.poster.clone());
        let np = NowPlaying {
            media: Media::Movie { id: id.to_string() },
            title: m.title.clone(),
            subtitle: [m.year.as_str(), cat.movie_category(&m.category_id)].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · "),
            url: self.local_or(&movie_key(id), self.creds.movie_url(id, &ext)),
            image,
            quick: false,
            preview: false,
            start_secs,
        };
        // The Movies banner follows whatever movie plays.
        self.movies.selected = Some(id.to_string());
        self.movies.banner = 0;
        self.play(np);
        self.player_view = self.now.is_some();
    }

    fn play_episode(&mut self, series_id: &str, ep: &Episode, from_start: bool) {
        let Some(cat) = &self.catalog else { return };
        let Some(s) = cat.series(series_id) else { return };
        let start_secs = match self.library.get(&episode_key(&ep.id)) {
            Some(p) if p.resumable() && !from_start => p.pos - 5.0,
            _ => 0.0,
        };
        let image = if s.backdrop.is_empty() { s.cover.clone() } else { s.backdrop.clone() };
        // The Series banner follows whatever series plays (as Movies does).
        if self.series.selected.as_deref() != Some(series_id) {
            self.series.season = None;
        }
        self.series.selected = Some(series_id.to_string());
        self.series.banner = 0;
        let np = NowPlaying {
            media: Media::Episode { series: series_id.to_string(), id: ep.id.clone() },
            title: format!("{} · S{} E{}", s.title, ep.season, ep.num),
            subtitle: ep.title.clone(),
            url: self.local_or(&episode_key(&ep.id), self.creds.episode_url(&ep.id, &ep.ext)),
            image,
            quick: false,
            preview: false,
            start_secs,
        };
        self.play(np);
        self.player_view = self.now.is_some();
    }

    /// The downloaded copy of `key` if there is one, else `online`.
    fn local_or(&self, key: &str, online: String) -> String {
        self.downloads.local_path(key).map_or(online, |p| p.to_string_lossy().into_owned())
    }

    /// Plays a download from the PC (works offline, without the lists).
    fn play_download(&mut self, item: &downloads::Item, from_start: bool) {
        let Some(path) = self.downloads.local_path(&item.id) else { return };
        let start_secs = match self.library.get(&item.id) {
            Some(p) if p.resumable() && !from_start => p.pos - 5.0,
            _ => 0.0,
        };
        let (media, title) = match item.kind {
            downloads::Kind::Movie => (Media::Movie { id: item.media_id.clone() }, item.title.clone()),
            downloads::Kind::Episode => (
                Media::Episode { series: item.series_id.clone(), id: item.media_id.clone() },
                format!("{} · S{} E{}", item.series_title, item.season, item.episode),
            ),
        };
        let np = NowPlaying {
            media,
            title,
            subtitle: item.subtitle.clone(),
            url: path.to_string_lossy().into_owned(),
            image: item.image.clone(),
            quick: false,
            preview: false,
            start_secs,
        };
        self.play(np);
        self.player_view = self.now.is_some();
    }

    fn download_movie(&mut self, id: &str) {
        let Some(cat) = &self.catalog else { return };
        let Some(m) = cat.movie(id) else { return };
        let info = self.vod_info.get(&id.to_string()).cloned();
        let ext = info.as_ref().map(|i| i.ext.clone()).filter(|e| !e.is_empty()).unwrap_or_else(|| m.ext.clone());
        self.downloads.start(downloads::NewItem {
            id: movie_key(id),
            kind: downloads::Kind::Movie,
            media_id: id.to_string(),
            title: m.title.clone(),
            subtitle: [m.year.as_str(), cat.movie_category(&m.category_id)].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · "),
            image: m.poster.clone(),
            series_id: String::new(),
            series_title: String::new(),
            season: 0,
            episode: 0,
            duration_secs: info.as_ref().map_or(0, |i| i.duration_secs as u64),
            remote_url: self.creds.movie_url(id, &ext),
            ext,
        });
    }

    fn download_episode(&mut self, series_id: &str, ep: &Episode) {
        let Some(s) = self.catalog.as_ref().and_then(|c| c.series(series_id)) else { return };
        self.downloads.start(downloads::NewItem {
            id: episode_key(&ep.id),
            kind: downloads::Kind::Episode,
            media_id: ep.id.clone(),
            title: ep.title.clone(),
            subtitle: ep.title.clone(),
            image: if ep.image.is_empty() { s.cover.clone() } else { ep.image.clone() },
            series_id: series_id.to_string(),
            series_title: s.title.clone(),
            season: ep.season,
            episode: ep.num,
            duration_secs: ep.duration_secs as u64,
            remote_url: self.creds.episode_url(&ep.id, &ep.ext),
            ext: ep.ext.clone(),
        });
    }

    /// The episode after the one playing, if the series details are loaded.
    fn next_episode(&mut self) -> Option<(String, Episode)> {
        let Some(NowPlaying { media: Media::Episode { series, id }, .. }) = &self.now else { return None };
        let (series, id) = (series.clone(), id.clone());
        let info = self.series_info.get(&series)?;
        info.next_after(&id).cloned().map(|e| (series, e))
    }

    /// The episode before the one playing, if the series details are loaded.
    fn previous_episode(&mut self) -> Option<(String, Episode)> {
        let Some(NowPlaying { media: Media::Episode { series, id }, .. }) = &self.now else { return None };
        let (series, id) = (series.clone(), id.clone());
        let info = self.series_info.get(&series)?;
        info.before(&id).cloned().map(|e| (series, e))
    }

    fn stop(&mut self) {
        self.note_progress(true);
        if let Some(p) = &mut self.player {
            p.stop();
        }
        self.now = None;
        self.reconnect_at = None;
        self.reconnecting = false;
        if self.library_dirty {
            self.save_library();
        }
    }

    /// Notes how far the movie or episode playing has got (every few seconds,
    /// or now with `force`), and saves it now and then.
    fn note_progress(&mut self, force: bool) {
        if !force && self.progress_noted.elapsed() < PROGRESS_EVERY {
            return;
        }
        self.progress_noted = Instant::now();
        let Some(now) = &self.now else { return };
        let Some(key) = now.media.progress_key() else { return };
        let Some(tl) = self.player.as_ref().filter(|p| p.is_playing() && p.is_vod()).and_then(Player::timeline) else {
            return;
        };
        let series = match &now.media {
            Media::Episode { series, .. } => series.clone(),
            _ => String::new(),
        };
        self.library.progress.insert(
            key,
            Progress { pos: tl.pos, dur: tl.end, at: epg::now_secs(), title: now.title.clone(), image: now.image.clone(), series },
        );
        self.library_dirty = true;
        if force || self.library_saved.elapsed() > LIBRARY_SAVE_EVERY {
            self.save_library();
        }
    }

    /// Handles mpv exiting by itself. A movie that played to the end is
    /// marked watched (and a series moves on to the next episode); a stream
    /// that dropped is retried after a delay, until it plays again or the
    /// user stops or picks something else.
    fn on_player_exit(&mut self, exit: player::Exit) {
        let Some(now) = self.now.clone() else { return };
        if exit.never_opened && !self.reconnecting {
            self.status = exit.message;
            self.now = None;
            return;
        }
        if now.media.is_vod() && exit.ended {
            if let Some(key) = now.media.progress_key() {
                if let Some(p) = self.library.progress.get_mut(&key) {
                    p.pos = p.dur;
                    p.at = epg::now_secs();
                }
                self.save_library();
            }
            if let Some((series, ep)) = self.next_episode() {
                self.play_episode(&series, &ep, true);
            } else {
                self.status = format!("Finished {}", now.title);
                self.now = None;
                self.player_view = false;
            }
            return;
        }
        // Resume a movie where it dropped.
        if now.media.is_vod() {
            if let (Some(n), Some(p)) = (&mut self.now, now.media.progress_key().and_then(|k| self.library.get(&k))) {
                n.start_secs = p.pos;
            }
        }
        self.reconnecting = true;
        self.reconnect_at = Some(Instant::now() + RECONNECT_DELAY);
        self.status = format!("Disconnected. Trying again in {} seconds…", RECONNECT_DELAY.as_secs());
    }

    fn poll_reconnect(&mut self) {
        let due = self.reconnect_at.is_some_and(|at| Instant::now() >= at);
        if let Some(np) = self.now.clone().filter(|_| due) {
            self.play(np);
            self.reconnecting = true;
        }
    }

    fn is_playing(&self) -> bool {
        self.player.as_ref().is_some_and(|p| p.is_playing())
    }

    /// Next (`step` = 1) or previous (-1) channel: in Quick Access if that is
    /// where it was started, else in the Live tab's list.
    fn switch_channel(&mut self, step: isize) {
        let Some(now) = &self.now else {
            if !self.cfg.channels.is_empty() {
                self.play_channel(0);
            }
            return;
        };
        if now.quick {
            let n = self.cfg.channels.len() as isize;
            if n == 0 {
                return;
            }
            let from = self.quick_playing().or(self.quick.cursor).map_or(if step > 0 { -1 } else { 0 }, |i| i as isize);
            self.play_channel((from + step).rem_euclid(n) as usize);
        } else if let Media::Live { id } = &now.media {
            let id = id.clone();
            self.refresh_live_list();
            let Some(cat) = &self.catalog else { return };
            let list = &self.live.list.items;
            if list.is_empty() {
                return;
            }
            let from = list.iter().position(|&i| cat.live[i].id == id).map_or(-1, |p| p as isize);
            let next = cat.live[list[(from + step).rem_euclid(list.len() as isize) as usize]].id.clone();
            self.live.selected = Some(next.clone());
            self.live.scroll_to_selected = true;
            self.play_live(&next, false);
        }
    }

    // ---------- Window modes ----------

    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.fullscreen = on;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }

    fn enter_pip(&mut self, ctx: &egui::Context) {
        let dialog_open = self.settings.is_some() || self.editor.is_some();
        if self.pip.is_some() || self.fullscreen || dialog_open || !self.is_playing() {
            return;
        }
        self.unpreview();
        let placement = self.window_fit.as_ref().and_then(|f| f.placement());
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(160.0, 90.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(self.pip_level()));
        window_fit::set_edge_resize(true);
        self.pip = Some(Pip { placement, place_pending: true });
    }

    fn exit_pip(&mut self, ctx: &egui::Context) {
        self.remember_pip_place();
        let Some(pip) = self.pip.take() else { return };
        window_fit::set_edge_resize(false);
        if let (Some(fit), Some(wp)) = (&self.window_fit, &pip.placement) {
            fit.restore_placement(wp);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(MIN_WINDOW_SIZE));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    /// Save where the PiP window is, to reopen it there on the same screen.
    fn remember_pip_place(&mut self) {
        if self.pip.as_ref().is_none_or(|p| p.place_pending) {
            return;
        }
        if let Some(place) = self.window_fit.as_ref().and_then(|f| f.place()) {
            self.cfg.pip_place = Some(place);
            self.save_config();
        }
    }

    fn pip_level(&self) -> egui::WindowLevel {
        if self.cfg.pip_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        }
    }

    fn set_tab(&mut self, tab: Tab) {
        if self.now.as_ref().is_some_and(|n| n.preview) {
            self.stop();
        }
        self.tab = tab;
        self.player_view = false;
    }

    // ---------- Header ----------

    /// Logo, tabs, the search button, what's playing, Reload and Settings;
    /// the search bar under them while it's open.
    fn header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin { left: 24, right: 24, top: 14, bottom: 14 })
                    .stroke(Stroke::new(1.0_f32, theme::LINE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    let size = self.logo.size_vec2() * (LOGO_HEIGHT / self.logo.size_vec2().y);
                    let (spot, resp) = ui.allocate_exact_size(Vec2::new(size.x, 44.0), Sense::click());
                    let logo = Rect::from_center_size(spot.center(), size);
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    ui.painter().with_clip_rect(ui.clip_rect().expand(20.0)).image(self.logo.id(), logo, uv, Color32::WHITE);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.set_tab(Tab::Quick);
                    }
                    self.tabs(ui);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        if theme::button(ui, Kind::Outline, Some(Icon::Sliders), "", None, 44.0, true)
                            .on_hover_text("Settings")
                            .clicked()
                        {
                            self.open_settings();
                        }
                        let can_reload = self.fetch_rx.is_none() && self.cfg.has_credentials();
                        let reload = theme::button(ui, Kind::Outline, Some(Icon::Reload), "", None, 44.0, can_reload)
                            .on_hover_text("Fetch the channel, movie and series lists and the TV guide again");
                        if reload.clicked() {
                            self.start_fetch(ctx, true);
                        }
                        // Search: a button; the bar opens under this row.
                        let searching = !self.search[self.tab as usize].trim().is_empty();
                        let kind = if self.search_open || searching { Kind::Soft } else { Kind::Outline };
                        let search = theme::button(ui, kind, Some(Icon::Search), "", None, 44.0, true).on_hover_text("Search (Ctrl+F)");
                        if search.clicked() {
                            self.toggle_search();
                        }
                        if self.fetch_rx.is_some() {
                            ui.spinner();
                        }
                        self.header_status(ui);
                    });
                });
                if self.search_open {
                    ui.add_space(12.0);
                    let width = ui.available_width();
                    self.search_box(ui, width);
                }
            });
    }

    /// Opens the search bar with the keyboard in it, or closes it (and
    /// clears what was searched).
    fn toggle_search(&mut self) {
        if self.search_open {
            self.close_search();
        } else {
            self.search_open = true;
            self.search_focus = true;
        }
    }

    fn close_search(&mut self) {
        self.search_open = false;
        if !self.search[self.tab as usize].is_empty() {
            self.search[self.tab as usize].clear();
            self.movies.scroll_top = true;
        }
    }

    /// The four tabs in a rounded group.
    fn tabs(&mut self, ui: &mut egui::Ui) {
        let font = text::semibold(14.0);
        let widths: Vec<f32> = Tab::ALL
            .iter()
            .map(|t| ui.painter().layout_no_wrap(t.label().into(), font.clone(), theme::TEXT).size().x + 50.0)
            .collect();
        let total = widths.iter().sum::<f32>() + 8.0 + 4.0 * 3.0;
        let (group, _) = ui.allocate_exact_size(Vec2::new(total, 48.0), Sense::hover());
        ui.painter().rect(group, 12, theme::SURFACE, Stroke::new(1.0_f32, theme::LINE_STRONG), StrokeKind::Inside);
        let mut x = group.left() + 4.0;
        for (tab, w) in Tab::ALL.into_iter().zip(widths) {
            let rect = Rect::from_min_size(pos2(x, group.top() + 4.0), Vec2::new(w, 40.0));
            x += w + 4.0;
            let resp = ui.interact(rect, ui.id().with(("tab", tab as u8)), Sense::click());
            let on = self.tab == tab && !self.player_view;
            let (fill, color) = match (on, resp.hovered()) {
                (true, _) => (theme::ACCENT_SOFT, theme::ACCENT),
                (false, true) => (theme::RAISED, theme::TEXT),
                (false, false) => (Color32::TRANSPARENT, theme::MUTED),
            };
            ui.painter().rect_filled(rect, 9, fill);
            let icon = if on && tab == Tab::Quick { Icon::StarFilled } else { tab.icon() };
            let galley = ui.painter().layout_no_wrap(tab.label().into(), font.clone(), color);
            let content = 16.0 + 8.0 + galley.size().x;
            let left = rect.center().x - content / 2.0;
            icons::paint(ui.painter(), Rect::from_center_size(pos2(left + 8.0, rect.center().y), Vec2::splat(16.0)), icon, color);
            ui.painter().galley(pos2(left + 24.0, rect.center().y - galley.size().y / 2.0), galley, color);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.set_tab(tab);
            }
        }
    }

    fn search_box(&mut self, ui: &mut egui::Ui, width: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::hover());
        let id = egui::Id::new(("search", self.tab as u8));
        let focused = ui.memory(|m| m.has_focus(id));
        let border = if focused { theme::ACCENT } else { theme::LINE_STRONG };
        ui.painter().rect(rect, 10, theme::SURFACE, Stroke::new(1.0_f32, border), StrokeKind::Inside);
        let icon = Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), Vec2::splat(16.0));
        icons::paint(ui.painter(), icon, Icon::Search, theme::MUTED);
        let hint = match (self.tab, &self.catalog) {
            (Tab::Quick, _) => "Search quick access".to_string(),
            (Tab::Live, Some(c)) => format!("Search {} channels", xtream::group(c.live.len())),
            (Tab::Movies, Some(c)) => format!("Search {} movies", xtream::group(c.movies.len())),
            (Tab::Series, Some(c)) => format!("Search {} series", xtream::group(c.series.len())),
            (Tab::Live, None) => "Search channels".into(),
            (Tab::Movies, None) => "Search movies".into(),
            (Tab::Series, None) => "Search series".into(),
            (Tab::Events, _) => "Search live events".into(),
            (Tab::Downloads, _) => "Search downloads".into(),
        };
        // A child Ui, so the field doesn't move the header's layout cursor.
        // ✕ at the right closes the bar.
        let close = Rect::from_center_size(pos2(rect.right() - 26.0, rect.center().y), Vec2::splat(34.0));
        let field = Rect::from_min_max(pos2(rect.left() + 44.0, rect.top()), pos2(close.left() - 8.0, rect.bottom()));
        let mut child = ui.new_child(UiBuilder::new().max_rect(field).layout(Layout::left_to_right(Align::Center)));
        let resp = child.add(
            egui::TextEdit::singleline(&mut self.search[self.tab as usize])
                .id(id)
                .frame(false)
                .hint_text(RichText::new(hint).color(theme::MUTED))
                .font(text::regular(14.0))
                .text_color(theme::TEXT)
                .desired_width(field.width()),
        );
        if std::mem::take(&mut self.search_focus) {
            resp.request_focus();
        }
        if resp.changed() {
            if self.player_view {
                self.player_view = false;
            }
            self.movies.scroll_top = true;
            self.series.scroll_top = true;
        }
        let close_resp = ui.interact(close, id.with("close"), Sense::click()).on_hover_text("Close search (Esc)");
        let color = if close_resp.hovered() { theme::TEXT } else { theme::MUTED };
        if close_resp.hovered() {
            ui.painter().rect_filled(close, 8, theme::RAISED);
        }
        icons::paint(ui.painter(), Rect::from_center_size(close.center(), Vec2::splat(14.0)), Icon::Close, color);
        let esc = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape));
        if close_resp.clicked() || esc || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
            self.close_search();
        }
    }

    /// "Playing <name>" (click to see it), or the connection status.
    fn header_status(&mut self, ui: &mut egui::Ui) {
        if self.player.as_ref().is_some_and(Player::stream_lost) {
            let secs = RECONNECT_DELAY.as_secs();
            let msg = format!("Disconnected. Trying again every {secs} seconds…");
            ui.add(egui::Label::new(RichText::new(msg).size(13.0).color(theme::LIVE)).truncate());
            return;
        }
        match &self.now {
            Some(now) if !now.preview => {
                let mut job = egui::text::LayoutJob::default();
                job.append("Playing ", 0.0, egui::TextFormat::simple(text::regular(13.0), theme::MUTED));
                job.append(&text::display(&now.title), 0.0, egui::TextFormat::simple(text::semibold(13.0), theme::TEXT));
                let resp = ui.add(egui::Label::new(job).truncate().sense(Sense::click()));
                let hidden = self.tab != Tab::Quick && !self.player_view;
                if hidden {
                    let resp = resp.on_hover_text("Show the player").on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.clicked() {
                        self.player_view = true;
                    }
                }
            }
            _ => {
                let status = text::display(&self.status).into_owned();
                ui.add(egui::Label::new(RichText::new(status).size(13.0).color(theme::MUTED)).truncate());
            }
        }
    }

    // ---------- Keyboard ----------

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) && !self.fullscreen && self.pip.is_none() {
            self.search_open = true;
            self.search_focus = true;
            return;
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        let k = |key| ctx.input(|i| i.key_pressed(key));
        let (space, left, right, up, down, end, enter) = (
            k(egui::Key::Space),
            k(egui::Key::ArrowLeft),
            k(egui::Key::ArrowRight),
            k(egui::Key::ArrowUp),
            k(egui::Key::ArrowDown),
            k(egui::Key::End),
            k(egui::Key::Enter),
        );
        let shift = ctx.input(|i| i.modifiers.shift);
        if k(egui::Key::M) {
            self.toggle_mute();
        }
        if k(egui::Key::C) {
            self.toggle_captions();
        }
        if k(egui::Key::N) || k(egui::Key::B) {
            self.switch_channel(if k(egui::Key::N) { 1 } else { -1 });
            return;
        }
        let watching = self.fullscreen || self.pip.is_some() || self.player_view;
        let browsing_quick = self.tab == Tab::Quick && !watching;
        if browsing_quick {
            let digit = ctx.input(|i| QUICK_KEYS.iter().position(|k| i.key_pressed(*k)));
            if let Some(i) = digit.filter(|&i| i < self.cfg.channels.len()) {
                self.play_channel(i);
                return;
            }
            if !shift && (left || right || up || down) {
                // The channel list: up / left = previous, down / right = next.
                self.move_quick_cursor(if left || up { -1 } else { 1 });
                return;
            }
        } else if self.tab == Tab::Live && !watching && !self.live.guide {
            if up || down {
                self.move_live_selection(if up { -1 } else { 1 });
                return;
            }
            if enter {
                if let Some(id) = self.live.selected.clone() {
                    self.watch_live(&id);
                }
                return;
            }
        } else if watching && (up || down) && self.now.as_ref().is_some_and(|n| !n.media.is_vod()) {
            self.switch_channel(if up { -1 } else { 1 });
            return;
        }
        let Some((tl, _)) = self.timeline() else { return };
        if space {
            if let Some(p) = &self.player {
                p.set_paused(!tl.paused);
            }
        }
        let seek_keys = watching || shift || self.tab != Tab::Quick;
        if seek_keys && left {
            self.seek_to(&tl, tl.pos - SKIP_SECS);
        }
        if seek_keys && right {
            self.seek_to(&tl, tl.pos + SKIP_SECS);
        }
        if end && !self.is_vod() {
            self.go_live(&tl);
        }
    }

    fn is_vod(&self) -> bool {
        self.player.as_ref().is_some_and(Player::is_vod)
    }

    /// Captions on / off (the CC button, or C).
    fn toggle_captions(&mut self) {
        self.cfg.captions = !self.cfg.captions;
        if let Some(p) = &self.player {
            p.set_captions(self.cfg.captions);
        }
        self.save_config();
    }

    fn toggle_mute(&mut self) {
        self.cfg.muted = !self.cfg.muted;
        if let Some(p) = &self.player {
            p.set_muted(self.cfg.muted);
        }
        self.save_config();
    }

    // ---------- Dialogs ----------

    fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(draft) = &mut self.settings else { return };
        let (mut save, mut cancel) = (false, false);
        egui::Window::new("Settings")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Grid::new("settings_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                    ui.label("Server");
                    ui.add(egui::TextEdit::singleline(&mut draft.server).hint_text("http://example.com:8080").desired_width(320.0));
                    ui.end_row();
                    ui.label("Username");
                    ui.add(egui::TextEdit::singleline(&mut draft.username).desired_width(320.0));
                    ui.end_row();
                    ui.label("Password");
                    ui.add(egui::TextEdit::singleline(&mut draft.password).password(true).desired_width(320.0));
                    ui.end_row();
                    ui.label("Live stream format");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut draft.stream_format, "ts".to_string(), "TS");
                        ui.radio_value(&mut draft.stream_format, "m3u8".to_string(), "M3U8 (HLS)");
                    });
                    ui.end_row();
                    ui.label("Timeshift buffer");
                    ui.horizontal(|ui| {
                        ui.add(egui::Slider::new(&mut draft.timeshift_minutes, 0..=MAX_TIMESHIFT_MINUTES).step_by(5.0).suffix(" min"));
                        if draft.timeshift_minutes == 0 {
                            ui.weak("off");
                        }
                    });
                    ui.end_row();
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save & Connect").clicked() {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if save {
            let d = self.settings.take().unwrap();
            let account_changed = d.server.trim() != self.cfg.server
                || d.username.trim() != self.cfg.username
                || d.password.trim() != self.cfg.password;
            self.cfg.server = d.server.trim().to_string();
            self.cfg.username = d.username.trim().to_string();
            self.cfg.password = d.password.trim().to_string();
            self.cfg.stream_format = d.stream_format;
            self.cfg.timeshift_minutes = d.timeshift_minutes;
            self.save_config();
            if account_changed || self.catalog.is_none() {
                if account_changed {
                    self.forget_account();
                }
                self.creds = self.cfg.creds();
                (self.vod_info, self.series_info) = info_loaders(ctx, &self.creds);
                self.catalog = None;
                self.guide = None;
                if self.cfg.has_credentials() {
                    self.start_fetch(ctx, account_changed);
                }
            }
        } else if cancel {
            self.settings = None;
        }
    }

    fn editor_window(&mut self, ctx: &egui::Context) {
        let Some(ed) = &mut self.editor else { return };
        let catalog = self.catalog.as_ref();
        let (mut save, mut cancel, mut delete) = (false, false, false);
        let title = match ed.index {
            Some(i) => format!("Quick Access {}", i + 1),
            None => "Add to Quick Access".to_string(),
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .min_width(480.0)
            .show(ctx, |ui| {
                egui::Grid::new("editor_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut ed.name).desired_width(360.0));
                    ui.end_row();
                    ui.label("Source");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut ed.use_custom, false, "From my IPTV list");
                        ui.radio_value(&mut ed.use_custom, true, "Custom URL");
                    });
                    ui.end_row();
                    if ed.use_custom {
                        ui.label("Stream URL");
                        ui.add(egui::TextEdit::singleline(&mut ed.custom_url).hint_text("http://…/stream.m3u8").desired_width(360.0));
                        ui.end_row();
                    }
                });
                if !ed.use_custom {
                    ui.add_space(6.0);
                    match catalog {
                        None => {
                            ui.weak("Connect in Settings to browse your channel list.");
                        }
                        Some(cat) => {
                            ui.add(egui::TextEdit::singleline(&mut ed.search).hint_text("Search channels").desired_width(300.0));
                            let needle = ed.search.to_lowercase();
                            let filtered: Vec<_> =
                                cat.live.iter().filter(|s| needle.is_empty() || s.name_lc.contains(&needle)).collect();
                            ui.weak(format!("{} channels — double-click to save", xtream::group(filtered.len())));
                            let row_h = ui.spacing().interact_size.y;
                            egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, false]).show_rows(
                                ui,
                                row_h,
                                filtered.len(),
                                |ui, range| {
                                    for s in &filtered[range] {
                                        let r = ui.selectable_label(ed.stream_id == s.id, text::display(&s.name));
                                        if r.clicked() || r.double_clicked() {
                                            ed.stream_id = s.id.clone();
                                            ed.name = s.name.clone();
                                        }
                                        if r.double_clicked() {
                                            save = true;
                                        }
                                    }
                                },
                            );
                        }
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if ed.index.is_some() && ui.button("Remove from Quick Access").clicked() {
                        delete = true;
                    }
                });
            });

        if save {
            let ed = self.editor.as_ref().unwrap();
            let valid = if ed.use_custom { !ed.custom_url.trim().is_empty() } else { !ed.stream_id.trim().is_empty() };
            if !valid {
                self.status = "Pick a channel (or enter a URL) before saving.".into();
                return;
            }
            let ed = self.editor.take().unwrap();
            let index = ed.index.unwrap_or(self.cfg.channels.len());
            let name = if ed.name.trim().is_empty() { format!("Channel {}", index + 1) } else { ed.name.trim().to_string() };
            let ch = Channel {
                name,
                stream_id: if ed.use_custom { String::new() } else { ed.stream_id.trim().into() },
                custom_url: if ed.use_custom { ed.custom_url.trim().into() } else { String::new() },
            };
            match self.cfg.channels.get_mut(index) {
                Some(slot) => *slot = ch,
                None => self.cfg.channels.push(ch),
            }
            self.save_config();
        } else if delete {
            if let Some(index) = self.editor.take().unwrap().index {
                self.remove_channel(index);
            }
        } else if cancel {
            self.editor = None;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.poll_fetch(ctx);
        self.images.begin_frame(ctx);
        if self.window_fit.is_none() {
            self.window_fit = window_fit::WindowFit::attach(frame);
        }
        if let Some(fit) = &mut self.window_fit {
            fit.update(ctx.input(|i| i.viewport().native_pixels_per_point), self.fullscreen);
        }
        if self.player.is_none() {
            match Player::attach(frame) {
                Ok(p) => self.player = Some(p),
                Err(e) => self.status = e,
            }
        }
        self.note_progress(false);
        if let Some(exit) = self.player.as_mut().and_then(|p| p.poll()) {
            self.on_player_exit(exit);
        }
        self.poll_reconnect();
        if self.pip.is_some() && !self.is_playing() && self.reconnect_at.is_none() {
            self.exit_pip(ctx);
        }
        if self.player_view && self.now.is_none() {
            self.player_view = false;
        }
        // Providers allow one connection: downloads wait while something plays online.
        let online = self.now.as_ref().is_some_and(|n| n.url.starts_with("http"));
        if online != self.downloads_held {
            self.downloads_held = online;
            self.downloads.hold(online);
        }
        if let Some(pip) = &mut self.pip {
            if pip.place_pending {
                pip.place_pending = false;
                if let Some(fit) = &self.window_fit {
                    let ppp = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0);
                    let size = PIP_SIZE * ppp;
                    fit.place_on_screen(self.cfg.pip_place.as_ref(), size.x as i32, size.y as i32, PIP_MARGIN_PX);
                }
            }
        }

        let dialog_open = self.settings.is_some() || self.editor.is_some() || self.confirm_delete.is_some();
        if !dialog_open {
            let (f11, esc) = ctx.input(|i| (i.key_pressed(egui::Key::F11), i.key_pressed(egui::Key::Escape)));
            if self.pip.is_some() {
                if esc {
                    self.exit_pip(ctx);
                }
            } else if f11 {
                self.unpreview();
                self.set_fullscreen(ctx, !self.fullscreen);
            } else if esc && self.fullscreen {
                self.set_fullscreen(ctx, false);
            } else if esc && self.player_view && !ctx.wants_keyboard_input() {
                self.player_view = false;
            }
            self.shortcuts(ctx);
        }

        // Hide the mouse cursor (and the controls) in fullscreen once it has
        // been still for a while, unless it rests on the controls.
        if self.fullscreen && !dialog_open && !self.fs_controls_hovered {
            let idle = ctx.input(|i| i.pointer.time_since_last_movement());
            if idle > ui::player::FS_CONTROLS_SHOWN {
                ctx.set_cursor_icon(egui::CursorIcon::None);
            } else {
                ctx.request_repaint_after(Duration::from_secs_f32(ui::player::FS_CONTROLS_SHOWN + 0.05 - idle));
            }
        }

        // AI upscaling goes up to the screen's height (at most 4K).
        let target = ctx.input(|i| {
            let v = i.viewport();
            v.monitor_size.map(|s| (s.y * v.native_pixels_per_point.unwrap_or(1.0)).round() as u32)
        });
        if let Some(target) = target.map(|t| t.clamp(720, 2160)) {
            if target != self.picture_target {
                self.picture_target = target;
                if let Some(p) = &self.player {
                    p.set_picture(None, &self.cfg.picture, target);
                }
            }
        }

        let spot = if self.pip.is_some() {
            Some(self.pip_view(ctx))
        } else if self.fullscreen {
            Some(self.fullscreen_view(ctx))
        } else {
            self.header(ctx);
            self.main_view(ctx)
        };

        self.settings_window(ctx);
        self.editor_window(ctx);
        self.confirm_delete_window(ctx);

        // The native video window can't be drawn under egui dialogs, so hide it while they're open.
        let dialog_open = self.settings.is_some() || self.editor.is_some() || self.confirm_delete.is_some();
        if let Some(p) = &mut self.player {
            match spot {
                Some(spot) if p.is_playing() && !dialog_open => {
                    if p.set_bounds(spot.rect, ctx.pixels_per_point()) {
                        ctx.request_repaint_after(player::RESIZE_GAP);
                    }
                    p.set_cutouts(spot.rect, &spot.holes, spot.radius, spot.round_bottom, ctx.pixels_per_point());
                }
                _ => p.hide(),
            }
        }

        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.remember_pip_place();
        self.note_progress(true);
        // Stops mpv and deletes the timeshift buffer from disk.
        self.player = None;
        let _ = self.cfg.save();
        let _ = self.library.save();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.cfg.save();
    }
}
